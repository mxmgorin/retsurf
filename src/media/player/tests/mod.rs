mod audio;
mod fetch;
mod mime;
mod video;

use super::*;
use crate::media::fixtures::wait_for;
use crate::media::output::device::CHANNELS;
use std::thread;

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

fn wait_for_end(events: &Mutex<Vec<PlayerEvent>>, nth: usize) {
    wait_for("end of stream", || ended(events) == nth);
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
