use std::io::{self, Seek};
use std::ops::ControlFlow;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;

use servo_media::player::metadata::Metadata;
use servo_media::player::video::VideoFrameRenderer;
use servo_media::player::{PlaybackState, PlayerEvent, StreamType};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoder as SymphoniaDecoder;
use symphonia::core::codecs::audio::AudioDecoderOptions as SymphoniaOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase};

use super::shared::{
    POSITION_EVENT_SECONDS, Pcm, Shared, lock, packet_secs, track_duration_secs, wait,
};
use super::source::ByteReader;
use super::video::VideoPipeline;
use crate::media::device::CHANNELS;
use crate::media::mixer::{self, Attachment};
use crate::media::{DecodeFailure, triage_decode};

/// Decoded PCM buffered ahead of the device; rides out refetch latency.
const PCM_TARGET_SECONDS: f64 = 1.0;

pub(super) fn spawn_decoder(
    shared: Arc<Shared>,
    stream_type: StreamType,
    video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
) {
    let result = thread::Builder::new()
        .name("media-player".into())
        .spawn(move || decoder_thread(shared, stream_type, video_renderer));
    if let Err(e) = result {
        log::warn!("player: could not spawn the decoder thread: {e}");
    }
}

/// Everything slow: probe, decode, device, seeks, refetch handshakes.
fn decoder_thread(
    shared: Arc<Shared>,
    stream_type: StreamType,
    video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
) {
    // Unlock the element's initial fetch; nothing arrives before this.
    shared.events.send(PlayerEvent::NeedData);

    let seekable = stream_type == StreamType::Seekable;
    match run_pipeline(&shared, seekable, video_renderer) {
        Ok(()) => {}
        Err(message) => {
            // A quit mid-read surfaces as a decode error; it is not one.
            if !shared.quit.load(Ordering::SeqCst) {
                log::warn!("player: failed: {message}");
                shared.events.send(PlayerEvent::Error(message));
            }
        }
    }
}

/// Audio-track half of the pipeline.
struct AudioPipe {
    track_id: u32,
    time_base: Option<TimeBase>,
    decoder: Box<dyn SymphoniaDecoder>,
    rate: u32,
    channels: usize,
    target_samples: usize,
    duration_secs: Option<f64>,
    /// Accurate seeks land before the target; trim decoded output up to it.
    discard_until: Option<f64>,
}

/// An audio track with its decoder built, before the preroll pins its rate and channels.
struct AudioTrack {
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
    fn open(reader: &dyn FormatReader) -> Option<Self> {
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
    /// way; returns the pipe at the rate and channels that packet carried.
    fn preroll(
        mut self,
        reader: &mut dyn FormatReader,
        video: &mut Option<VideoPipeline>,
        shared: &Shared,
        interleaved: &mut Vec<f32>,
    ) -> Result<AudioPipe, String> {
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
                    buffer.copy_to_vec_interleaved::<f32>(interleaved);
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
        push_stereo(&mut pcm, interleaved, channels);
        pcm.decoded_secs =
            first_secs + interleaved.len() as f64 / channels as f64 / f64::from(rate);
        Ok(AudioPipe {
            track_id: self.track_id,
            time_base: self.time_base,
            decoder: self.decoder,
            rate,
            channels,
            target_samples: (PCM_TARGET_SECONDS * f64::from(rate)) as usize * CHANNELS as usize,
            duration_secs,
            discard_until: None,
        })
    }
}

/// Probes the resource from its first byte; returns the format reader over it.
fn open_reader(
    shared: &Arc<Shared>,
    seekable: bool,
) -> Result<Box<dyn FormatReader>, SymphoniaError> {
    let mut source = ByteReader {
        shared: shared.clone(),
        seekable,
    };
    source.seek(io::SeekFrom::Start(0))?;
    let stream = MediaSourceStream::new(Box::new(source), Default::default());
    symphonia::default::get_probe().probe(
        &Hint::new(),
        stream,
        FormatOptions::default(),
        MetadataOptions::default(),
    )
}

fn run_pipeline(
    shared: &Arc<Shared>,
    seekable: bool,
    video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
) -> Result<(), String> {
    let (mut pipeline, title) = Pipeline::open(shared, seekable, video_renderer)?;
    pipeline.announce(title);
    pipeline.run();
    Ok(())
}

/// One player's demuxer and decoders, driven by its decoder thread.
struct Pipeline {
    shared: Arc<Shared>,
    seekable: bool,
    reader: Box<dyn FormatReader>,
    audio: Option<AudioPipe>,
    video: Option<VideoPipeline>,
    /// One decoded audio packet, interleaved.
    interleaved: Vec<f32>,
    attachment: Option<Attachment>,
    open_failed: bool,
    /// The demuxer ran dry for good; cleared only by a seek (`loop` attribute).
    at_eof: bool,
    eos_sent: bool,
    eos_announced: bool,
}

impl Pipeline {
    /// Probes the resource, sets up its tracks and prerolls the audio; returns the pipeline
    /// and the resource's title.
    fn open(
        shared: &Arc<Shared>,
        seekable: bool,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
    ) -> Result<(Self, Option<String>), String> {
        let mut reader = open_reader(shared, seekable).map_err(|e| format!("probe failed: {e}"))?;

        let audio_track = AudioTrack::open(&*reader);

        // Video setup: only when the element renders pictures.
        let mut video = video_renderer
            .filter(|_| crate::media::settings().video)
            .and_then(|renderer| VideoPipeline::open(reader.tracks(), shared.clone(), renderer));
        if audio_track.is_none() && video.is_none() {
            return Err("no decodable track".into());
        }

        let title = reader.metadata().skip_to_latest().and_then(|revision| {
            revision.media.tags.iter().find_map(|tag| match &tag.std {
                Some(StandardTag::TrackTitle(title)) => Some(title.to_string()),
                _ => None,
            })
        });

        // Audio preroll: one decoded packet pins the true sample rate before
        // anything is announced. Video packets met on the way are routed onward.
        let mut interleaved = Vec::new();
        let audio = audio_track
            .map(|track| track.preroll(&mut *reader, &mut video, shared, &mut interleaved))
            .transpose()?;

        let pipeline = Self {
            shared: shared.clone(),
            seekable,
            reader,
            audio,
            video,
            interleaved,
            attachment: None,
            open_failed: false,
            at_eof: false,
            eos_sent: false,
            eos_announced: false,
        };
        Ok((pipeline, title))
    }

    /// Announces the metadata, then the preroll that makes the element playable.
    fn announce(&self, title: Option<String>) {
        let (shared, audio, video) = (&self.shared, &self.audio, &self.video);
        let audio_duration = audio.as_ref().and_then(|a| a.duration_secs);
        let video_duration = video.as_ref().and_then(|v| v.duration_secs);
        let duration_secs = match (audio_duration, video_duration) {
            (Some(a), Some(v)) => Some(a.max(v)),
            (a, v) => a.or(v),
        };
        {
            let mut meta = lock(&shared.meta);
            meta.duration_secs = duration_secs;
            meta.sample_rate = audio.as_ref().map(|a| a.rate);
        }
        let (response_seekable, is_live) = {
            let stream = lock(&shared.stream);
            (stream.response_seekable, stream.total_len.is_none())
        };
        let (width, height) = video.as_ref().map_or((0, 0), |v| (v.width, v.height));
        shared.events.send(PlayerEvent::MetadataUpdated(Metadata {
            duration: duration_secs.map(std::time::Duration::from_secs_f64),
            width: u32::from(width),
            height: u32::from(height),
            format: if video.is_some() { "video" } else { "audio" }.into(),
            is_seekable: self.seekable && response_seekable,
            video_tracks: video.iter().map(VideoPipeline::label).collect(),
            audio_tracks: audio
                .iter()
                .map(|a| format!("audio/{}ch/{}Hz", a.channels, a.rate))
                .collect(),
            is_live,
            title,
        }));
        // Prerolled: this is what moves the element to HaveEnoughData -> canplay.
        shared
            .events
            .send(PlayerEvent::StateChanged(PlaybackState::Paused));
        shared.probed.store(true, Ordering::SeqCst);
    }

    /// Restarts playback at `target` seconds: drops queued audio and video, repositions the
    /// demuxer and reports the seek done.
    fn seek(&mut self, target: f64) {
        if self.at_eof {
            // A reader that has hit the end cannot always read after a seek; reopen it.
            match open_reader(&self.shared, self.seekable) {
                Ok(fresh) => self.reader = fresh,
                Err(e) => log::warn!("player: reopen for seek failed: {e}"),
            }
        }
        if let Some(a) = &mut self.audio {
            let mut pcm = lock(&self.shared.pcm);
            pcm.queue.clear();
            pcm.pushed_frames = 0;
            pcm.base_secs = target;
            pcm.decoded_secs = target;
            pcm.last_emitted_pos = target;
            drop(pcm);
            a.decoder.reset();
        }
        self.shared.clock_jump(target);
        if let Some(v) = &mut self.video {
            v.flush_to(target);
        }
        match seek_to(&mut *self.reader, target, &self.audio, &mut self.video) {
            Ok(()) => {
                if let Some(a) = &mut self.audio {
                    a.discard_until = Some(target);
                }
            }
            // Report done anyway: silence beats an element stuck `seeking`.
            Err(e) => log::warn!("player: seek to {target:.2}s failed: {e}"),
        }
        self.at_eof = false;
        self.eos_sent = false;
        self.eos_announced = false;
        self.shared.events.send(PlayerEvent::SeekDone(target));
    }

    /// Opens the playback device once audio should play, and keeps it running only while it
    /// should.
    fn drive_output(&mut self) {
        // Mixing follows the flags, and nothing left to play stops it too: an ended
        // element would keep the hardware ticking silence.
        if let Some(a) = &self.audio {
            let queue_empty = lock(&self.shared.pcm).queue.is_empty();
            let want_play =
                !(self.shared.paused.load(Ordering::SeqCst) || (self.at_eof && queue_empty));
            if want_play && self.attachment.is_none() && !self.open_failed {
                match mixer::attach(a.rate as f32, self.shared.clone()) {
                    Ok(attached) => self.attachment = Some(attached),
                    Err(e) => {
                        // Decoding continues; the queue fills and everything parks.
                        log::warn!("audio: could not open playback device: {e}");
                        self.open_failed = true;
                    }
                }
            }
            if let Some(attachment) = &self.attachment {
                attachment.set_active(want_play);
            }
        }
    }

    /// Plays out what is left once the demuxer ran dry and announces the end when audio and
    /// video are both done; waits for the next wake otherwise.
    fn finish(&mut self) {
        if !self.eos_sent {
            self.eos_sent = true;
            if let Some(v) = &self.video {
                v.send_eos();
            }
        }
        let mut pcm = lock(&self.shared.pcm);
        let audio_drained = pcm.queue.is_empty();
        if let Some(a) = &self.audio {
            let playing =
                !(self.shared.paused.load(Ordering::SeqCst) || (self.at_eof && audio_drained));
            emit_position(&self.shared, &mut pcm, a.rate, playing);
        }
        let video_done = self.video.as_ref().is_none_or(VideoPipeline::is_done);
        if audio_drained && video_done && !self.eos_announced {
            self.eos_announced = true;
            if self.audio.is_some() {
                // Land currentTime on the clip's end, not the last 250 ms
                // tick, before the element hears `ended`.
                let end = pcm.decoded_secs;
                if end > pcm.last_emitted_pos {
                    pcm.last_emitted_pos = end;
                    self.shared.events.send(PlayerEvent::PositionChanged(end));
                }
            }
            drop(pcm);
            self.shared.events.send(PlayerEvent::EndOfStream);
            return;
        }
        // Draining (the callback wakes us) or fully idle (a trait call does).
        let _woken = wait(&self.shared.work_cv, pcm);
    }

    /// Reports the audio position, then waits while the audio queue is full; returns whether it
    /// waited.
    fn pace_audio(&self) -> bool {
        let Some(a) = &self.audio else {
            return false;
        };
        let mut pcm = lock(&self.shared.pcm);
        let playing = !self.shared.paused.load(Ordering::SeqCst);
        emit_position(&self.shared, &mut pcm, a.rate, playing);
        if pcm.queue.len() >= a.target_samples {
            // Full: wait for the SDL callback (or a state change), then
            // re-evaluate everything.
            let _woken = wait(&self.shared.work_cv, pcm);
            return true;
        }
        false
    }

    /// Reads the next packet; returns `Continue(None)` when none is ready, possibly because the
    /// state changed, and `Break` when playback must stop.
    fn read_packet(&mut self) -> ControlFlow<(), Option<Packet>> {
        match self.reader.next_packet() {
            Ok(Some(packet)) => ControlFlow::Continue(Some(packet)),
            Ok(None) => {
                self.at_eof = true;
                ControlFlow::Continue(None)
            }
            Err(SymphoniaError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                // Also how a read aborted by quit or a pending seek surfaces;
                // the loop top sorts the three cases apart.
                if !self.shared.quit.load(Ordering::SeqCst) && !self.shared.seek_pending() {
                    self.at_eof = true;
                }
                ControlFlow::Continue(None)
            }
            Err(e) => {
                if self.shared.quit.load(Ordering::SeqCst) {
                    return ControlFlow::Break(());
                }
                self.shared
                    .events
                    .send(PlayerEvent::Error(format!("demux failed: {e}")));
                ControlFlow::Break(())
            }
        }
    }

    /// Plays until quit or a fatal error: seeks, output, end of stream, demux and audio decode.
    fn run(&mut self) {
        loop {
            if self.shared.quit.load(Ordering::SeqCst) {
                break;
            }

            if let Some(target) = self.shared.take_pending_seek() {
                self.seek(target);
            }

            self.drive_output();

            if self.at_eof {
                self.finish();
                continue;
            }

            if self.pace_audio() {
                continue;
            }

            let packet = match self.read_packet() {
                ControlFlow::Continue(Some(packet)) => packet,
                ControlFlow::Continue(None) => continue,
                ControlFlow::Break(()) => break,
            };

            if let Some(v) = self
                .video
                .as_mut()
                .filter(|v| v.track_id == packet.track_id)
            {
                v.route(&packet, self.audio.is_some());
                continue;
            }
            if self.decode_audio(&packet).is_break() {
                break;
            }
        }
    }

    /// Decodes an audio packet and queues its samples, trimmed to a pending seek target; returns
    /// `Break` when playback must stop.
    fn decode_audio(&mut self, packet: &Packet) -> ControlFlow<()> {
        let Some(a) = &mut self.audio else {
            return ControlFlow::Continue(());
        };
        if packet.track_id != a.track_id {
            return ControlFlow::Continue(());
        }

        let buffer = match a.decoder.decode(packet) {
            Ok(buffer) => buffer,
            Err(e) => match triage_decode(e) {
                DecodeFailure::Skip => return ControlFlow::Continue(()),
                DecodeFailure::Stop => {
                    log::info!("audio: stream parameters changed mid-play; ending");
                    self.at_eof = true;
                    return ControlFlow::Continue(());
                }
                DecodeFailure::Fatal(e) => {
                    self.shared
                        .events
                        .send(PlayerEvent::Error(format!("decode failed: {e}")));
                    return ControlFlow::Break(());
                }
            },
        };
        if buffer.frames() == 0 {
            return ControlFlow::Continue(());
        }
        if buffer.spec().rate() != a.rate {
            log::info!("audio: sample rate changed mid-play; ending");
            self.at_eof = true;
            return ControlFlow::Continue(());
        }

        let pkt_start = packet_secs(&packet.pts, a.time_base, f64::from(a.rate));
        let frames = buffer.frames();
        buffer.copy_to_vec_interleaved::<f32>(&mut self.interleaved);
        let mut samples = self.interleaved.as_slice();

        // An accurate seek lands before the target; trim up to it.
        if let Some(target) = a.discard_until {
            let pkt_end = pkt_start + frames as f64 / f64::from(a.rate);
            if pkt_end <= target {
                return ControlFlow::Continue(());
            }
            let skip = (((target - pkt_start) * f64::from(a.rate)).max(0.0) as usize).min(frames);
            samples = &samples[skip * a.channels..];
            a.discard_until = None;
        }

        let mut pcm = lock(&self.shared.pcm);
        push_stereo(&mut pcm, samples, a.channels);
        pcm.decoded_secs = pkt_start + frames as f64 / f64::from(a.rate);
        ControlFlow::Continue(())
    }
}

/// Seek to `target`. Video must restart at an IDR, but symphonia's mp4 seek is
/// sample-accurate, so this scans backward until the first video packet after
/// the seek point is a keyframe. The audio trim covers what the scan consumed.
fn seek_to(
    reader: &mut dyn FormatReader,
    target: f64,
    audio: &Option<AudioPipe>,
    video: &mut Option<VideoPipeline>,
) -> Result<(), SymphoniaError> {
    const KEYFRAME_SCAN_STEP: f64 = 2.0;

    let seek_track = video
        .as_ref()
        .map(|v| v.track_id)
        .or(audio.as_ref().map(|a| a.track_id));
    let mut attempt = target;
    loop {
        let time = Time::try_from_secs_f64(attempt.max(0.0)).unwrap_or(Time::ZERO);
        reader.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: seek_track,
            },
        )?;
        if video.is_none() {
            return Ok(());
        }
        loop {
            let packet = match reader.next_packet()? {
                Some(packet) => packet,
                None => return Ok(()),
            };
            let Some(v) = video.as_mut() else {
                return Ok(());
            };
            if packet.track_id != v.track_id {
                continue;
            }
            if attempt <= 0.0 || v.is_keyframe(&packet.data) {
                v.route(&packet, audio.is_some());
                return Ok(());
            }
            attempt -= KEYFRAME_SCAN_STEP;
            break;
        }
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

fn emit_position(shared: &Shared, pcm: &mut Pcm, rate: u32, playing: bool) {
    if !playing {
        return;
    }
    let position = pcm.position(rate);
    if position - pcm.last_emitted_pos >= POSITION_EVENT_SECONDS {
        pcm.last_emitted_pos = position;
        shared.events.send(PlayerEvent::PositionChanged(position));
    }
}
