use super::source::ByteReader;
use super::*;
use crate::media::output::device::CHANNELS;
use crate::media::webaudio::decode::{TONE_HZ, TONE_PEAK, synth_wav};
use servo_media::player::SeekLock;
use servo_media::player::video::VideoFrame;
use std::io::{Read, Seek, SeekFrom};
use std::thread;
use std::time::{Duration, Instant};

const RATE: u32 = 44_100;
const CLIP_SECONDS: u32 = 2;
/// Frames in a clip whose duration is no whole number of nanoseconds.
const ODD_CLIP_FRAMES: u32 = 2618;

/// Player test clips from `fixtures/make.sh`: H.264 with an AAC track, and the same video alone.
const AV_CLIP: &[u8] = include_bytes!("fixtures/av.mp4");
const VIDEO_CLIP: &[u8] = include_bytes!("fixtures/v.mp4");
const VIDEO_FRAMES: usize = 30;
const VIDEO_SIZE: (i32, i32) = (64, 64);

/// How often the stand-in device drains.
const DRAIN_TICK: Duration = Duration::from_millis(2);
/// Drain speed that plays a tenth of a second per tick.
const FAST: f64 = 0.1 / DRAIN_TICK.as_secs_f64();
const REAL_TIME: f64 = 1.0;

type Events = Arc<Mutex<Vec<PlayerEvent>>>;

struct Collector(Events);

impl EventSink for Collector {
    fn send(&self, event: PlayerEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn new_player(stream_type: StreamType) -> (SdlPlayer, Events) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let player = SdlPlayer::with_sink(0, stream_type, Box::new(Collector(events.clone())), None);
    (player, events)
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn has(events: &Mutex<Vec<PlayerEvent>>, pred: impl Fn(&PlayerEvent) -> bool) -> bool {
    events.lock().unwrap().iter().any(pred)
}

fn wait_for_preroll(events: &Mutex<Vec<PlayerEvent>>) {
    wait_for("preroll", || {
        has(events, |e| {
            matches!(e, PlayerEvent::StateChanged(PlaybackState::Paused))
        })
    });
}

/// A seekable player prerolled on the test tone.
fn prerolled_tone() -> (SdlPlayer, Events) {
    let (player, events) = new_player(StreamType::Seekable);
    let wav = synth_wav(RATE, 2, RATE * CLIP_SECONDS);
    player.set_input_size(wav.len() as u64).unwrap();
    player.push_data(wav).unwrap();
    player.end_of_stream().unwrap();
    wait_for_preroll(&events);
    (player, events)
}

/// Stands in for the device: drains PCM at `speed` times real time until `done`.
fn drain_until(player: &SdlPlayer, what: &str, speed: f64, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let rate = lock(&player.shared.clock)
        .audio_rate
        .expect("drained players carry an audio track");
    let per_tick =
        (f64::from(rate) * DRAIN_TICK.as_secs_f64() * speed) as usize * CHANNELS as usize;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        {
            let mut pcm = lock(&player.shared.pcm);
            let n = pcm.queue.len().min(per_tick);
            pcm.queue.drain(..n);
        }
        player.shared.work_cv.notify_all();
        thread::sleep(DRAIN_TICK);
    }
}

fn count(events: &Mutex<Vec<PlayerEvent>>, pred: impl Fn(&PlayerEvent) -> bool) -> usize {
    events.lock().unwrap().iter().filter(|e| pred(e)).count()
}

/// The tone's sample at `frame` as the decoder hands it over.
fn tone_sample(frame: u32) -> f32 {
    let phase = std::f32::consts::TAU * TONE_HZ * frame as f32 / RATE as f32;
    let sample = (phase.sin() * TONE_PEAK * f32::from(i16::MAX)) as i16;
    f32::from(sample) / -f32::from(i16::MIN)
}

/// The sizes of the frames a player rendered, in order.
#[derive(Default)]
struct Frames(Vec<(i32, i32)>);

impl MallocSizeOf for Frames {
    fn size_of(&self, _: &mut MallocSizeOfOps) -> usize {
        0
    }
}

impl VideoFrameRenderer for Frames {
    fn render(&mut self, frame: VideoFrame) {
        self.0.push((frame.get_width(), frame.get_height()));
    }
}

/// A seekable player rendering into [`Frames`], prerolled on `clip`.
fn prerolled_video(clip: &[u8]) -> (SdlPlayer, Events, Arc<Mutex<Frames>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let frames = Arc::new(Mutex::new(Frames::default()));
    let renderer: Arc<Mutex<dyn VideoFrameRenderer>> = frames.clone();
    let player = SdlPlayer::with_sink(
        0,
        StreamType::Seekable,
        Box::new(Collector(events.clone())),
        Some(renderer),
    );
    player.set_input_size(clip.len() as u64).unwrap();
    player.push_data(clip.to_vec()).unwrap();
    player.end_of_stream().unwrap();
    wait_for_preroll(&events);
    (player, events, frames)
}

fn metadata(events: &Mutex<Vec<PlayerEvent>>) -> servo_media::player::metadata::Metadata {
    events
        .lock()
        .unwrap()
        .iter()
        .find_map(|e| match e {
            PlayerEvent::MetadataUpdated(m) => Some(m.clone()),
            _ => None,
        })
        .expect("metadata was announced")
}

fn ended(events: &Mutex<Vec<PlayerEvent>>) -> usize {
    count(events, |e| matches!(e, PlayerEvent::EndOfStream))
}

/// A player whose decoder thread has already failed out on junk input, so
/// nothing consumes the byte buffer while a test inspects it.
fn dead_player(stream_type: StreamType) -> SdlPlayer {
    let (player, events) = new_player(stream_type);
    player.push_data(b"not audio at all".to_vec()).unwrap();
    player.end_of_stream().unwrap();
    wait_for("probe failure", || {
        has(&events, |e| matches!(e, PlayerEvent::Error(_)))
    });
    lock(&player.shared.stream).eos = false;
    player
}

#[test]
fn can_play_type_maps_decoder_coverage() {
    let cases = [
        ("audio/mpeg", SupportsMediaType::Probably),
        ("audio/wav", SupportsMediaType::Probably),
        ("audio/flac", SupportsMediaType::Probably),
        ("audio/aac", SupportsMediaType::Probably),
        ("audio/ogg", SupportsMediaType::Maybe),
        ("audio/ogg; codecs=vorbis", SupportsMediaType::Probably),
        ("audio/ogg; codecs=opus", SupportsMediaType::No),
        ("audio/mp4", SupportsMediaType::Maybe),
        (
            "audio/mp4; codecs=\"mp4a.40.2\"",
            SupportsMediaType::Probably,
        ),
        ("audio/mp4; codecs=alac", SupportsMediaType::No),
        ("AUDIO/MPEG", SupportsMediaType::Probably),
        ("video/mp4", SupportsMediaType::Maybe),
        (
            "video/mp4; codecs=\"avc1.42E01E, mp4a.40.2\"",
            SupportsMediaType::Probably,
        ),
        ("video/mp4; codecs=\"hvc1.1.6\"", SupportsMediaType::No),
        ("video/webm", SupportsMediaType::No),
        ("audio/webm", SupportsMediaType::No),
        ("", SupportsMediaType::No),
    ];
    for (mime, expected) in cases {
        assert_eq!(can_play_type(mime, true), expected, "for {mime:?}");
    }
    // The [video] switch takes video/* back to No; audio is unaffected.
    assert_eq!(can_play_type("video/mp4", false), SupportsMediaType::No);
    assert_eq!(
        can_play_type("audio/mpeg", false),
        SupportsMediaType::Probably
    );
}

/// The whole startup choreography: NeedData first (it unlocks the element's
/// data source), then metadata, then the preroll Paused that makes the
/// element playable.
#[test]
fn announces_metadata_then_preroll() {
    let (player, events) = new_player(StreamType::Seekable);
    player.set_seekable(true).unwrap();
    let wav = synth_wav(RATE, 2, RATE * CLIP_SECONDS);
    player.set_input_size(wav.len() as u64).unwrap();
    for chunk in wav.chunks(64 * 1024) {
        player.push_data(chunk.to_vec()).unwrap();
    }
    player.end_of_stream().unwrap();

    wait_for_preroll(&events);
    assert!(
        matches!(events.lock().unwrap().first(), Some(PlayerEvent::NeedData)),
        "NeedData must come before anything else"
    );
    let metadata = metadata(&events);
    let duration = metadata
        .duration
        .expect("wav length is known")
        .as_secs_f64();
    assert!(
        (duration - f64::from(CLIP_SECONDS)).abs() < 0.05,
        "duration {duration}"
    );
    assert!(metadata.is_seekable);
    assert_eq!(metadata.audio_tracks.len(), 1);
    assert!(metadata.video_tracks.is_empty());

    let buffered = player.buffered();
    assert_eq!(buffered.len(), 1);
    assert!(buffered[0].start.abs() < 0.01);
    assert!((buffered[0].end - f64::from(CLIP_SECONDS)).abs() < 0.05);
    assert_eq!(player.seekable(), buffered);
}

/// Playing decodes the clip into the queue; draining it (as the device
/// would) advances the reported position and ends with one EndOfStream.
#[test]
fn plays_to_the_end() {
    let (player, events) = prerolled_tone();

    assert!(player.paused());
    player.play().unwrap();
    assert!(!player.paused());

    // No SDL in tests: stand in for the device by draining the queue.
    drain_until(&player, "end of stream", FAST, || {
        has(&events, |e| matches!(e, PlayerEvent::EndOfStream))
    });

    assert_eq!(ended(&events), 1);
    let events = events.lock().unwrap();
    let positions: Vec<f64> = events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::PositionChanged(p) => Some(*p),
            _ => None,
        })
        .collect();
    assert!(positions.len() >= 2, "expected progress, got {positions:?}");
    assert!(positions.windows(2).all(|w| w[0] <= w[1]));
    assert!(*positions.last().unwrap() > 1.0);
}

/// The position right before `EndOfStream` is the clip end.
#[test]
fn end_of_stream_lands_on_the_clip_end() {
    let (player, events) = prerolled_tone();
    player.play().unwrap();
    drain_until(&player, "end of stream", FAST, || {
        has(&events, |e| matches!(e, PlayerEvent::EndOfStream))
    });

    let events = events.lock().unwrap();
    let end = events
        .iter()
        .position(|e| matches!(e, PlayerEvent::EndOfStream))
        .unwrap();
    let last = events[..end]
        .iter()
        .rev()
        .find_map(|e| match e {
            PlayerEvent::PositionChanged(p) => Some(*p),
            _ => None,
        })
        .expect("a position before the end");
    assert!(
        (last - f64::from(CLIP_SECONDS)).abs() < 1e-3,
        "last position {last}"
    );
}

/// A seek trims decoded audio to the target frame and moves the clock there.
#[test]
fn seek_trims_audio_to_the_target() {
    const TARGET_FRAME: u32 = RATE * 3 / 4;
    const CHECKED_FRAMES: u32 = 64;
    let target = f64::from(TARGET_FRAME) / f64::from(RATE);
    let (player, events) = prerolled_tone();

    player.seek(target).unwrap();
    wait_for("seek done", || {
        has(&events, |e| matches!(e, PlayerEvent::SeekDone(_)))
    });
    wait_for("audio after the seek", || {
        lock(&player.shared.pcm).queue.len() >= (CHECKED_FRAMES * u32::from(CHANNELS)) as usize
    });

    assert_eq!(player.shared.clock_secs(), target);
    let pcm = lock(&player.shared.pcm);
    for (i, left) in pcm
        .queue
        .iter()
        .step_by(CHANNELS as usize)
        .take(CHECKED_FRAMES as usize)
        .enumerate()
    {
        let expected = tone_sample(TARGET_FRAME + i as u32);
        assert!(
            (left - expected).abs() < 1e-3,
            "frame {i} after the seek: {left} != {expected}"
        );
    }
}

/// A seek after the end plays the clip again, up to a second `EndOfStream`.
#[test]
fn seek_after_the_end_plays_again() {
    let (player, events) = prerolled_tone();
    player.play().unwrap();
    drain_until(&player, "the first end", FAST, || ended(&events) == 1);

    player.seek(0.0).unwrap();
    wait_for("seek done", || {
        has(&events, |e| matches!(e, PlayerEvent::SeekDone(_)))
    });
    drain_until(&player, "the second end", FAST, || ended(&events) == 2);

    let events = events.lock().unwrap();
    let replay = events
        .iter()
        .position(|e| matches!(e, PlayerEvent::SeekDone(_)))
        .unwrap();
    let positions: Vec<f64> = events[replay..]
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::PositionChanged(p) => Some(*p),
            _ => None,
        })
        .collect();
    assert!(positions.first().is_some_and(|p| *p < 1.0), "{positions:?}");
    assert!(
        positions
            .last()
            .is_some_and(|p| (p - f64::from(CLIP_SECONDS)).abs() < 1e-3)
    );
}

/// Audio and video together: both tracks announced, frames rendered against the
/// audio clock, one `EndOfStream` once both are done.
#[test]
fn plays_audio_and_video_to_the_end() {
    let (player, events, frames) = prerolled_video(AV_CLIP);
    let metadata = metadata(&events);
    assert_eq!(metadata.video_tracks, ["video/h264/64x64"]);
    assert_eq!(metadata.audio_tracks.len(), 1);
    assert_eq!((metadata.width, metadata.height), (64, 64));
    let duration = metadata.duration.expect("mp4 duration").as_secs_f64();
    assert!((duration - 1.0).abs() < 0.1, "duration {duration}");

    player.play().unwrap();
    drain_until(&player, "end of stream", REAL_TIME, || ended(&events) == 1);

    let frames = frames.lock().unwrap();
    assert!(
        frames.0.len() >= VIDEO_FRAMES / 2,
        "{} frames",
        frames.0.len()
    );
    assert!(frames.0.iter().all(|size| *size == VIDEO_SIZE));
    let updates = count(&events, |e| matches!(e, PlayerEvent::VideoFrameUpdated));
    assert_eq!(updates, frames.0.len());
}

/// Video alone runs on the wall clock to one `EndOfStream`.
#[test]
fn plays_video_alone_to_the_end() {
    let (player, events, frames) = prerolled_video(VIDEO_CLIP);
    let metadata = metadata(&events);
    assert_eq!(metadata.video_tracks, ["video/h264/64x64"]);
    assert!(metadata.audio_tracks.is_empty());

    player.play().unwrap();
    wait_for("end of stream", || ended(&events) == 1);

    let rendered = frames.lock().unwrap().0.len();
    assert!(rendered >= VIDEO_FRAMES / 2, "{rendered} frames");
}

/// A video seek shows the target's frame while paused, then only the frames
/// from the target on.
#[test]
fn seek_shows_video_from_the_target() {
    const TARGET: f64 = 0.5;
    let (player, events, frames) = prerolled_video(VIDEO_CLIP);
    wait_for("the first frame", || !frames.lock().unwrap().0.is_empty());

    // The target is no keyframe, so its frames need packets sent after `SeekDone`.
    let frames_after_seek = || {
        events
            .lock()
            .unwrap()
            .iter()
            .skip_while(|e| !matches!(e, PlayerEvent::SeekDone(_)))
            .filter(|e| matches!(e, PlayerEvent::VideoFrameUpdated))
            .count()
    };
    player.seek(TARGET).unwrap();
    wait_for("the target's frame", || frames_after_seek() > 0);

    player.play().unwrap();
    wait_for("end of stream", || ended(&events) == 1);
    let after = frames_after_seek();
    let remaining = ((1.0 - TARGET) * VIDEO_FRAMES as f64).ceil() as usize;
    assert!(after <= remaining, "{after} frames after the seek");
}

/// An MP4 seek after the end plays the clip again, up to a second `EndOfStream`.
#[test]
fn seek_after_the_end_replays_mp4() {
    let (player, events, frames) = prerolled_video(VIDEO_CLIP);
    player.play().unwrap();
    wait_for("the first end", || ended(&events) == 1);
    let first = frames.lock().unwrap().0.len();

    player.seek(0.0).unwrap();
    wait_for("the second end", || ended(&events) == 2);
    let second = frames.lock().unwrap().0.len() - first;
    assert!(second >= VIDEO_FRAMES / 2, "{second} frames on the replay");
}

/// The element ends playback only at or past the duration it was given, so the
/// last position before EndOfStream may not fall short of it.
#[test]
fn ends_at_the_announced_duration() {
    let (player, events) = new_player(StreamType::Seekable);
    let wav = synth_wav(RATE, 1, ODD_CLIP_FRAMES);
    player.set_input_size(wav.len() as u64).unwrap();
    player.push_data(wav).unwrap();
    player.end_of_stream().unwrap();
    wait_for("preroll", || {
        has(&events, |e| {
            matches!(e, PlayerEvent::StateChanged(PlaybackState::Paused))
        })
    });
    player.play().unwrap();

    // No SDL in tests: stand in for the device by draining the queue.
    wait_for("end of stream", || {
        lock(&player.shared.pcm).queue.clear();
        player.shared.work_cv.notify_all();
        has(&events, |e| matches!(e, PlayerEvent::EndOfStream))
    });

    let events = events.lock().unwrap();
    let duration = events
        .iter()
        .find_map(|e| match e {
            PlayerEvent::MetadataUpdated(m) => m.duration,
            _ => None,
        })
        .expect("wav length is known")
        .as_secs_f64();
    let last = events
        .iter()
        .take_while(|e| !matches!(e, PlayerEvent::EndOfStream))
        .filter_map(|e| match e {
            PlayerEvent::PositionChanged(p) => Some(*p),
            _ => None,
        })
        .last()
        .expect("a position before the end");
    assert!(last >= duration, "ended at {last}, duration {duration}");
}

#[test]
fn seek_reports_done_and_validates() {
    let (player, events) = prerolled_tone();

    assert_eq!(player.seek(10.0), Err(PlayerError::SeekOutOfRange));
    player.seek(0.5).unwrap();
    wait_for("seek done", || {
        has(
            &events,
            |e| matches!(e, PlayerEvent::SeekDone(p) if (p - 0.5).abs() < 1e-9),
        )
    });

    let (stream_player, _) = new_player(StreamType::Stream);
    assert_eq!(stream_player.seek(0.1), Err(PlayerError::NonSeekableStream));
}

/// Seekable input applies backpressure past the cap — the element cancels
/// the fetch on this error and the refetch protocol takes over.
#[test]
fn push_backpressure_on_seekable_input() {
    let player = dead_player(StreamType::Seekable);
    let already = lock(&player.shared.stream).data.len();
    player
        .push_data(vec![0; BYTE_HIGH_WATER - already])
        .unwrap();
    assert_eq!(player.push_data(vec![0]), Err(PlayerError::EnoughData));
    assert!(lock(&player.shared.stream).stalled);
}

/// A live stream has no refetch, so the oldest bytes are shed instead.
#[test]
fn push_evicts_on_live_input() {
    let player = dead_player(StreamType::Stream);
    let already = lock(&player.shared.stream).data.len();
    player
        .push_data(vec![0; BYTE_HIGH_WATER - already])
        .unwrap();
    player.push_data(vec![0; 1024]).unwrap();
    let stream = lock(&player.shared.stream);
    assert_eq!(stream.data.len(), BYTE_HIGH_WATER);
    assert_eq!(stream.base, 1024);
    assert!(!stream.stalled);
}

fn seek_lock(events: &Mutex<Vec<PlayerEvent>>) -> SeekLock {
    events
        .lock()
        .unwrap()
        .iter()
        .find_map(|e| match e {
            PlayerEvent::SeekData(_, lock) => Some(lock.clone()),
            _ => None,
        })
        .expect("callers wait for SeekData first")
}

/// The refetch handshake end to end: a read outside the buffered region
/// emits SeekData, waits for the unlock, re-emits NeedData for the new
/// fetch context, and serves the bytes that then arrive.
#[test]
fn jump_read_runs_the_seek_data_handshake() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::new(Shared::new(Box::new(Collector(events.clone()))));
    lock(&shared.stream).total_len = Some(1000);

    let reader_shared = shared.clone();
    let reader = thread::spawn(move || {
        let mut reader = ByteReader {
            shared: reader_shared,
            seekable: true,
        };
        reader.seek(SeekFrom::Start(500)).unwrap();
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf).unwrap();
        buf
    });

    wait_for("SeekData", || {
        has(&events, |e| matches!(e, PlayerEvent::SeekData(500, _)))
    });
    // Blocks until the reader acks, exactly like the element's fetch_request.
    seek_lock(&events).unlock(true);
    wait_for("NeedData after the handshake", || {
        let events = events.lock().unwrap();
        matches!(events.last(), Some(PlayerEvent::NeedData))
    });

    {
        let mut stream = lock(&shared.stream);
        assert_eq!(stream.base, 500, "the region reset to the jump target");
        stream.data.extend_from_slice(&[1, 2, 3, 4]);
    }
    shared.bytes_cv.notify_all();
    assert_eq!(reader.join().unwrap(), [1, 2, 3, 4]);
}

/// Bytes and the end the old fetch delivers before the unlock belong to the
/// abandoned offset; none of them may land in the jump target's region.
#[test]
fn refetch_drops_what_the_old_fetch_pushes_before_the_unlock() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::new(Shared::new(Box::new(Collector(events.clone()))));
    lock(&shared.stream).total_len = Some(1000);

    let reader_shared = shared.clone();
    let reader = thread::spawn(move || {
        let mut reader = ByteReader {
            shared: reader_shared,
            seekable: true,
        };
        reader.seek(SeekFrom::Start(500)).unwrap();
        let mut buf = [0u8; 4];
        reader.read_exact(&mut buf).unwrap();
        buf
    });

    wait_for("SeekData", || {
        has(&events, |e| matches!(e, PlayerEvent::SeekData(500, _)))
    });
    {
        let mut stream = lock(&shared.stream);
        stream.data.extend_from_slice(&[9; 16]);
        stream.eos = true;
    }
    seek_lock(&events).unlock(true);
    wait_for("NeedData after the handshake", || {
        let events = events.lock().unwrap();
        matches!(events.last(), Some(PlayerEvent::NeedData))
    });

    {
        let mut stream = lock(&shared.stream);
        assert_eq!((stream.base, stream.data.len()), (500, 0));
        assert!(!stream.eos, "the old fetch's end does not end the new one");
        stream.data.extend_from_slice(&[1, 2, 3, 4]);
    }
    shared.bytes_cv.notify_all();
    assert_eq!(reader.join().unwrap(), [1, 2, 3, 4]);
}
