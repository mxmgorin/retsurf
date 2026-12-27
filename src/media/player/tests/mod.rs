mod audio;
mod fetch;
mod mime;
mod video;

use super::*;
use crate::media::output::device::CHANNELS;
use std::thread;
use std::time::{Duration, Instant};

/// How long a wait may take before the test fails.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often waits poll and the stand-in device drains.
const POLL: Duration = Duration::from_millis(2);
/// Drain speed that plays a tenth of a second per poll.
const FAST: f64 = 0.1 / POLL.as_secs_f64();
const REAL_TIME: f64 = 1.0;

type Events = Arc<Mutex<Vec<PlayerEvent>>>;

struct Collector(Events);

impl EventSink for Collector {
    fn send(&self, event: PlayerEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn collector() -> (Box<Collector>, Events) {
    let events = Arc::new(Mutex::new(Vec::new()));
    (Box::new(Collector(events.clone())), events)
}

fn new_player(
    stream_type: StreamType,
    renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
) -> (SdlPlayer, Events) {
    let (sink, events) = collector();
    let player = SdlPlayer::with_sink(0, stream_type, sink, renderer);
    (player, events)
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(POLL);
    }
}

fn has(events: &Mutex<Vec<PlayerEvent>>, pred: impl Fn(&PlayerEvent) -> bool) -> bool {
    events.lock().unwrap().iter().any(pred)
}

fn count(events: &Mutex<Vec<PlayerEvent>>, pred: impl Fn(&PlayerEvent) -> bool) -> usize {
    events.lock().unwrap().iter().filter(|e| pred(e)).count()
}

fn wait_for_preroll(events: &Mutex<Vec<PlayerEvent>>) {
    wait_for("preroll", || {
        has(events, |e| {
            matches!(e, PlayerEvent::StateChanged(PlaybackState::Paused))
        })
    });
}

fn wait_for_seek_done(events: &Mutex<Vec<PlayerEvent>>) {
    wait_for("seek done", || {
        has(events, |e| matches!(e, PlayerEvent::SeekDone(_)))
    });
}

/// Stands in for the device: drains PCM at `speed` times real time until `done`.
fn drain_until(player: &SdlPlayer, what: &str, speed: f64, mut done: impl FnMut() -> bool) {
    let rate = lock(&player.shared.clock)
        .audio_rate
        .expect("drained players carry an audio track");
    let per_poll = (f64::from(rate) * POLL.as_secs_f64() * speed) as usize * CHANNELS as usize;
    wait_for(what, || {
        if done() {
            return true;
        }
        {
            let mut pcm = lock(&player.shared.pcm);
            let n = pcm.queue.len().min(per_poll);
            pcm.queue.drain(..n);
        }
        player.shared.work_cv.notify_all();
        false
    });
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

/// The positions reported in `events`, in order.
fn positions(events: &[PlayerEvent]) -> Vec<f64> {
    events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::PositionChanged(p) => Some(*p),
            _ => None,
        })
        .collect()
}
