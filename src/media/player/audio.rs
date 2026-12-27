//! The player's audio track: decodes packets into a stereo PCM queue.

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoder as SymphoniaDecoder;
use symphonia::core::codecs::audio::AudioDecoderOptions as SymphoniaOptions;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::packet::Packet;
use symphonia::core::units::TimeBase;

use super::shared::{Pcm, Shared, lock, packet_secs, track_duration_secs};
use super::video::VideoPipeline;
use crate::media::output::device::CHANNELS;
use crate::media::{DecodeFailure, triage_decode};

/// Decoded PCM buffered ahead of the device; rides out refetch latency.
const PCM_TARGET_SECONDS: f64 = 1.0;

/// Audio-track half of the pipeline.
pub(super) struct AudioPipeline {
    pub(super) track_id: u32,
    time_base: Option<TimeBase>,
    decoder: Box<dyn SymphoniaDecoder>,
    pub(super) rate: u32,
    pub(super) channels: usize,
    pub(super) target_samples: usize,
    pub(super) duration_secs: Option<f64>,
    /// Accurate seeks land before the target; trim decoded output up to it.
    pub(super) discard_until: Option<f64>,
    /// One decoded packet, interleaved.
    interleaved: Vec<f32>,
}

/// Whether the audio stream goes on after a packet.
#[derive(PartialEq, Eq)]
pub(super) enum Decoded {
    Continues,
    /// Its parameters changed mid-play; nothing after it can be queued.
    Ended,
}

impl AudioPipeline {
    /// Drops queued audio and resets the decoder for a seek to `target` seconds.
    pub(super) fn flush_to(&mut self, shared: &Shared, target: f64) {
        let mut pcm = lock(&shared.pcm);
        pcm.queue.clear();
        pcm.pushed_frames = 0;
        pcm.base_secs = target;
        pcm.decoded_secs = target;
        pcm.last_emitted_pos = target;
        drop(pcm);
        self.decoder.reset();
    }

    /// Decodes a packet of this track and queues its samples, trimmed to a pending seek target;
    /// returns whether the stream goes on, or the decode error.
    pub(super) fn decode(&mut self, packet: &Packet, shared: &Shared) -> Result<Decoded, String> {
        let buffer = match self.decoder.decode(packet) {
            Ok(buffer) => buffer,
            Err(e) => match triage_decode(e) {
                DecodeFailure::Skip => return Ok(Decoded::Continues),
                DecodeFailure::Stop => {
                    log::info!("audio: stream parameters changed mid-play; ending");
                    return Ok(Decoded::Ended);
                }
                DecodeFailure::Fatal(e) => return Err(format!("decode failed: {e}")),
            },
        };
        if buffer.frames() == 0 {
            return Ok(Decoded::Continues);
        }
        if buffer.spec().rate() != self.rate {
            log::info!("audio: sample rate changed mid-play; ending");
            return Ok(Decoded::Ended);
        }

        let pkt_start = packet_secs(&packet.pts, self.time_base, f64::from(self.rate));
        let frames = buffer.frames();
        buffer.copy_to_vec_interleaved::<f32>(&mut self.interleaved);
        let mut samples = self.interleaved.as_slice();

        // An accurate seek lands before the target; trim up to it.
        if let Some(target) = self.discard_until {
            let pkt_end = pkt_start + frames as f64 / f64::from(self.rate);
            if pkt_end <= target {
                return Ok(Decoded::Continues);
            }
            let skip =
                (((target - pkt_start) * f64::from(self.rate)).max(0.0) as usize).min(frames);
            samples = &samples[skip * self.channels..];
            self.discard_until = None;
        }

        let mut pcm = lock(&shared.pcm);
        push_stereo(&mut pcm, samples, self.channels);
        pcm.decoded_secs = pkt_start + frames as f64 / f64::from(self.rate);
        Ok(Decoded::Continues)
    }
}

/// An audio track with its decoder built, before the preroll pins its rate and channels.
pub(super) struct AudioTrack {
    track_id: u32,
    time_base: Option<TimeBase>,
    decoder: Box<dyn SymphoniaDecoder>,
    params_rate: Option<u32>,
    num_frames: Option<u64>,
    duration_secs: Option<f64>,
}

impl AudioTrack {
    /// Builds a decoder for the first audio track of a known codec; returns `None` if there is
    /// no such track or the decoder cannot start.
    pub(super) fn open(reader: &dyn FormatReader) -> Option<Self> {
        let track = reader.first_track_known_codec(TrackType::Audio)?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &SymphoniaOptions::default())
            .map_err(|e| log::warn!("audio: decoder init failed: {e}"))
            .ok()?;
        Some(Self {
            track_id: track.id,
            time_base: track.time_base,
            decoder,
            params_rate: params.sample_rate,
            num_frames: track.num_frames,
            duration_secs: track_duration_secs(track),
        })
    }

    /// Decodes up to the first audible packet and queues it, routing video packets met on the
    /// way; returns the pipeline at the rate and channels that packet carried.
    pub(super) fn preroll(
        mut self,
        reader: &mut dyn FormatReader,
        video: &mut Option<VideoPipeline>,
        shared: &Shared,
    ) -> Result<AudioPipeline, String> {
        let mut interleaved = Vec::new();
        let (rate, channels, first_secs) = loop {
            let packet = match reader.next_packet() {
                Ok(Some(packet)) if packet.track_id == self.track_id => packet,
                Ok(Some(packet)) => {
                    if let Some(v) = video {
                        v.route(&packet, true);
                    }
                    continue;
                }
                Ok(None) => return Err("stream ended before any audio decoded".into()),
                Err(e) => return Err(format!("demux failed: {e}")),
            };
            match self.decoder.decode(&packet) {
                Ok(buffer) if buffer.frames() > 0 => {
                    let rate = buffer.spec().rate();
                    let channels = buffer.num_planes();
                    buffer.copy_to_vec_interleaved::<f32>(&mut interleaved);
                    let secs = packet_secs(&packet.pts, self.time_base, f64::from(rate));
                    break (rate, channels, secs);
                }
                Ok(_) => continue,
                Err(e) => match triage_decode(e) {
                    DecodeFailure::Skip => continue,
                    DecodeFailure::Stop => {
                        return Err("stream parameters changed before any audio decoded".into());
                    }
                    DecodeFailure::Fatal(e) => return Err(format!("decode failed: {e}")),
                },
            }
        };
        let duration_secs = self
            .num_frames
            .map(|frames| frames as f64 / f64::from(self.params_rate.unwrap_or(rate)))
            .or(self.duration_secs);
        lock(&shared.clock).audio_rate = Some(rate);
        let mut pcm = lock(&shared.pcm);
        push_stereo(&mut pcm, &interleaved, channels);
        pcm.decoded_secs =
            first_secs + interleaved.len() as f64 / channels as f64 / f64::from(rate);
        Ok(AudioPipeline {
            track_id: self.track_id,
            time_base: self.time_base,
            decoder: self.decoder,
            rate,
            channels,
            target_samples: (PCM_TARGET_SECONDS * f64::from(rate)) as usize * CHANNELS as usize,
            duration_secs,
            discard_until: None,
            interleaved,
        })
    }
}

/// Interleaved anything -> interleaved stereo: mono duplicates, wider keeps the
/// front pair.
fn push_stereo(pcm: &mut Pcm, samples: &[f32], channels: usize) {
    match channels {
        1 => {
            for &sample in samples {
                pcm.queue.push_back(sample);
                pcm.queue.push_back(sample);
            }
        }
        2 => pcm.queue.extend(samples.iter().copied()),
        n => {
            for frame in samples.chunks_exact(n) {
                pcm.queue.push_back(frame[0]);
                pcm.queue.push_back(frame[1]);
            }
        }
    }
    pcm.pushed_frames += samples.len() as u64 / channels.max(1) as u64;
}
