use super::*;
use crate::media::fixtures::{AV_CLIP, VIDEO_CLIP, VIDEO_FRAMES, VIDEO_SECONDS, VIDEO_SIZE};
use servo_media::player::video::VideoFrame;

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
    let frames = Arc::new(Mutex::new(Frames::default()));
    let (player, events) = new_player(StreamType::Seekable, Some(frames.clone()));
    player.set_input_size(clip.len() as u64).unwrap();
    player.push_data(clip.to_vec()).unwrap();
    player.end_of_stream().unwrap();
    wait_for_preroll(&events);
    (player, events, frames)
}

fn video_label() -> String {
    format!("video/h264/{}x{}", VIDEO_SIZE.0, VIDEO_SIZE.1)
}

/// Audio and video together: both tracks announced, frames rendered against the
/// audio clock, one `EndOfStream` once both are done.
#[test]
fn plays_audio_and_video_to_the_end() {
    let (player, events, frames) = prerolled_video(AV_CLIP);
    let metadata = metadata(&events);
    assert_eq!(metadata.video_tracks, [video_label()]);
    assert_eq!(metadata.audio_tracks.len(), 1);
    assert_eq!((metadata.width as i32, metadata.height as i32), VIDEO_SIZE);
    let duration = metadata.duration.expect("mp4 duration").as_secs_f64();
    assert!(
        (duration - VIDEO_SECONDS).abs() < 0.1,
        "duration {duration}"
    );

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
    assert_eq!(metadata.video_tracks, [video_label()]);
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
    const TARGET: f64 = VIDEO_SECONDS / 2.0;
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
    let remaining =
        ((VIDEO_SECONDS - TARGET) / VIDEO_SECONDS * VIDEO_FRAMES as f64).ceil() as usize;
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
