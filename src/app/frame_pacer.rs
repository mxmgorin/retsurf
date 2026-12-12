//! Frame pacing for passes nothing else paces.

use std::time::{Duration, Instant};

/// How long a pass that neither presented nor waited on the queue sleeps, where
/// the backend has no frame cap of its own — nothing else is left to pace it.
const SKIPPED_PASS_INTERVAL: Duration = Duration::from_millis(16);

/// Holds the loop to a frame interval when nothing else paces it: the software
/// renderer has no vsync to block on, and a pass that neither presented nor
/// waited on the queue reached neither.
pub(super) struct FramePacer {
    /// When the last frame reached the panel: a present must not outrun it.
    last_present: Instant,
    /// When the last pass ended: a pass that presented nothing must not free-run.
    last_pass: Instant,
}

impl FramePacer {
    pub(super) fn new() -> Self {
        Self {
            last_present: Instant::now(),
            last_pass: Instant::now(),
        }
    }

    /// Sleep out what is left of the pass's interval; `frame_interval` is the
    /// backend's own cap, `None` where it has one it blocks on itself.
    pub(super) fn pace(&mut self, drew: bool, waited: bool, frame_interval: Option<Duration>) {
        let (interval, since) = if drew {
            (frame_interval, self.last_present.elapsed())
        } else {
            (
                (!waited).then_some(SKIPPED_PASS_INTERVAL),
                self.last_pass.elapsed(),
            )
        };
        if let Some(interval) = interval {
            if since < interval {
                std::thread::sleep(interval - since);
            }
        }
        let now = Instant::now();
        if drew {
            self.last_present = now;
        }
        self.last_pass = now;
    }
}
