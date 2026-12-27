//! The player's decoder thread: probes and demuxes the resource, routes packets to the audio
//! and video tracks, opens the output and carries out seeks.

use std::io::{self, Seek};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;

use servo_media::player::metadata::Metadata;
use servo_media::player::video::VideoFrameRenderer;
use servo_media::player::{PlaybackState, PlayerEvent, StreamType};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::packet::Packet;
use symphonia::core::units::Time;

use super::audio::{AudioPipeline, AudioTrack, Decoded};
use super::shared::{POSITION_EVENT_SECONDS, Pcm, Shared, lock, wait};
use super::source::ByteReader;
use super::video::VideoPipeline;
use crate::media::output::{self, Attachment};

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
    pipeline.run()
}

/// The playback device, opened once audio should first play.
enum Output {
    Unopened,
    Open(Attachment),
    /// Opening failed; decoding goes on without a device.
    Failed,
}

/// Where playback stands against the end of the stream; only a seek (`loop` attribute) moves
/// it back to `Reading`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Reading,
    /// The demuxer ran dry for good; the video thread has not heard yet.
    Dry,
    /// Playing out what is queued.
    Draining,
    /// `EndOfStream` sent.
    Ended,
}

/// One player's demuxer and decoders, driven by its decoder thread.
struct Pipeline {
    shared: Arc<Shared>,
    seekable: bool,
    reader: Box<dyn FormatReader>,
    audio: Option<AudioPipeline>,
    video: Option<VideoPipeline>,
    output: Output,
    stage: Stage,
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
        let audio = audio_track
            .map(|track| track.preroll(&mut *reader, &mut video, shared))
            .transpose()?;

        let pipeline = Self {
            shared: shared.clone(),
            seekable,
            reader,
            audio,
            video,
            output: Output::Unopened,
            stage: Stage::Reading,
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
        if self.stage != Stage::Reading {
            // A reader that has hit the end cannot always read after a seek; reopen it.
            match open_reader(&self.shared, self.seekable) {
                Ok(fresh) => self.reader = fresh,
                Err(e) => log::warn!("player: reopen for seek failed: {e}"),
            }
        }
        if let Some(a) = &mut self.audio {
            a.flush_to(&self.shared, target);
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
        self.stage = Stage::Reading;
        self.shared.events.send(PlayerEvent::SeekDone(target));
    }

    /// Whether audio should be playing, given whether its queue is empty.
    fn audio_should_play(&self, queue_empty: bool) -> bool {
        // Mixing follows the flags, and nothing left to play stops it too: an ended
        // element would keep the hardware ticking silence.
        !(self.shared.paused.load(Ordering::SeqCst)
            || (self.stage != Stage::Reading && queue_empty))
    }

    /// Opens the playback device once audio should play, and keeps it running only while it
    /// should.
    fn drive_output(&mut self) {
        if let Some(a) = &self.audio {
            let queue_empty = lock(&self.shared.pcm).queue.is_empty();
            let want_play = self.audio_should_play(queue_empty);
            if want_play && matches!(self.output, Output::Unopened) {
                self.output = match output::attach(a.rate as f32, self.shared.clone()) {
                    Ok(attachment) => Output::Open(attachment),
                    Err(e) => {
                        // Decoding continues; the queue fills and everything parks.
                        log::warn!("audio: could not open playback device: {e}");
                        Output::Failed
                    }
                };
            }
            if let Output::Open(attachment) = &self.output {
                attachment.set_active(want_play);
            }
        }
    }

    /// Plays out what is left once the demuxer ran dry and announces the end when audio and
    /// video are both done; waits for the next wake otherwise.
    fn finish(&mut self) {
        if self.stage == Stage::Dry {
            self.stage = Stage::Draining;
            if let Some(v) = &self.video {
                v.send_eos();
            }
        }
        let duration = lock(&self.shared.meta).duration_secs;
        let mut pcm = lock(&self.shared.pcm);
        let audio_drained = pcm.queue.is_empty();
        if let Some(a) = &self.audio {
            let playing = self.audio_should_play(audio_drained);
            emit_position(&self.shared, &mut pcm, a.rate, playing);
        }
        let video_done = self.video.as_ref().is_none_or(VideoPipeline::is_done);
        if audio_drained && video_done && self.stage == Stage::Draining {
            self.stage = Stage::Ended;
            if self.audio.is_some() {
                // Land currentTime on the end, at least the announced duration, before
                // the element hears `ended`.
                let end = duration.map_or(pcm.decoded_secs, |d| pcm.decoded_secs.max(d));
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

    /// Reads the next packet; returns `None` when none is ready, possibly because the state
    /// changed, or the demux error.
    fn read_packet(&mut self) -> Result<Option<Packet>, String> {
        match self.reader.next_packet() {
            Ok(Some(packet)) => Ok(Some(packet)),
            Ok(None) => {
                self.stage = Stage::Dry;
                Ok(None)
            }
            Err(SymphoniaError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => {
                // Also how a read aborted by quit or a pending seek surfaces;
                // the loop top sorts the three cases apart.
                if !self.shared.quit.load(Ordering::SeqCst) && !self.shared.seek_pending() {
                    self.stage = Stage::Dry;
                }
                Ok(None)
            }
            Err(e) => Err(format!("demux failed: {e}")),
        }
    }

    /// Plays until quit: seeks, output, end of stream, demux and audio decode; returns the error
    /// that ends playback early.
    fn run(&mut self) -> Result<(), String> {
        loop {
            if self.shared.quit.load(Ordering::SeqCst) {
                break;
            }

            if let Some(target) = self.shared.take_pending_seek() {
                self.seek(target);
            }

            self.drive_output();

            if self.stage != Stage::Reading {
                self.finish();
                continue;
            }

            if self.pace_audio() {
                continue;
            }

            let Some(packet) = self.read_packet()? else {
                continue;
            };

            if let Some(v) = self
                .video
                .as_mut()
                .filter(|v| v.track_id == packet.track_id)
            {
                v.route(&packet, self.audio.is_some());
                continue;
            }
            if let Some(a) = self
                .audio
                .as_mut()
                .filter(|a| a.track_id == packet.track_id)
                && a.decode(&packet, &self.shared)? == Decoded::Ended
            {
                self.stage = Stage::Dry;
            }
        }
        Ok(())
    }
}

/// Seek to `target`. Video must restart at an IDR, but symphonia's mp4 seek is
/// sample-accurate, so this scans backward until the first video packet after
/// the seek point is a keyframe. The audio trim covers what the scan consumed.
fn seek_to(
    reader: &mut dyn FormatReader,
    target: f64,
    audio: &Option<AudioPipeline>,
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
