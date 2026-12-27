use super::*;
use crate::media::fixtures::{synth_wav, tone_sample};

const RATE: u32 = 44_100;
const CLIP_SECONDS: u32 = 2;
/// Frames in a clip whose duration is no whole number of nanoseconds.
const ODD_CLIP_FRAMES: u32 = 2618;

/// A seekable player prerolled on `wav`.
fn prerolled(wav: Vec<u8>) -> (SdlPlayer, Events) {
    let (player, events) = new_player(StreamType::Seekable, None);
    player.set_input_size(wav.len() as u64).unwrap();
    player.push_data(wav).unwrap();
    player.end_of_stream().unwrap();
    wait_for_preroll(&events);
    (player, events)
}

/// A seekable player prerolled on the stereo test tone.
fn prerolled_tone() -> (SdlPlayer, Events) {
    prerolled(synth_wav(RATE, 2, RATE * CLIP_SECONDS))
}

/// The whole startup choreography: NeedData first (it unlocks the element's
/// data source), then metadata, then the preroll Paused that makes the
/// element playable.
#[test]
fn announces_metadata_then_preroll() {
    let (player, events) = new_player(StreamType::Seekable, None);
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

    drain_until(&player, "end of stream", FAST, || ended(&events) == 1);

    let positions = positions(&events.lock().unwrap());
    assert!(positions.len() >= 2, "expected progress, got {positions:?}");
    assert!(positions.windows(2).all(|w| w[0] <= w[1]));
    assert!(*positions.last().unwrap() > 1.0);
}

/// The position right before `EndOfStream` is the clip end.
#[test]
fn end_of_stream_lands_on_the_clip_end() {
    let (player, events) = prerolled_tone();
    player.play().unwrap();
    drain_until(&player, "end of stream", FAST, || ended(&events) == 1);

    let events = events.lock().unwrap();
    let end = events
        .iter()
        .position(|e| matches!(e, PlayerEvent::EndOfStream))
        .unwrap();
    let last = positions(&events[..end])
        .pop()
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
    wait_for_seek_done(&events);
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
        let expected = tone_sample(RATE, TARGET_FRAME + i as u32);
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
    wait_for_seek_done(&events);
    drain_until(&player, "the second end", FAST, || ended(&events) == 2);

    let events = events.lock().unwrap();
    let replay = events
        .iter()
        .position(|e| matches!(e, PlayerEvent::SeekDone(_)))
        .unwrap();
    let positions = positions(&events[replay..]);
    assert!(positions.first().is_some_and(|p| *p < 1.0), "{positions:?}");
    assert!(
        positions
            .last()
            .is_some_and(|p| (p - f64::from(CLIP_SECONDS)).abs() < 1e-3)
    );
}

/// The element ends playback only at or past the duration it was given, so the
/// last position before EndOfStream may not fall short of it.
#[test]
fn ends_at_the_announced_duration() {
    let (player, events) = prerolled(synth_wav(RATE, 1, ODD_CLIP_FRAMES));
    player.play().unwrap();
    drain_until(&player, "end of stream", FAST, || ended(&events) == 1);

    let duration = metadata(&events)
        .duration
        .expect("wav length is known")
        .as_secs_f64();
    let events = events.lock().unwrap();
    let end = events
        .iter()
        .position(|e| matches!(e, PlayerEvent::EndOfStream))
        .unwrap();
    let last = positions(&events[..end])
        .pop()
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

    let (stream_player, _) = new_player(StreamType::Stream, None);
    assert_eq!(stream_player.seek(0.1), Err(PlayerError::NonSeekableStream));
}
