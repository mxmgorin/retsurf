//! Frame presentation: triages packets by lateness and shows each decoded frame when it falls
//! due on the player's clock.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use servo_media::player::PlayerEvent;
use servo_media::player::video::VideoFrameRenderer;

use super::FlushPoint;
use super::frame::Frame;
use crate::media::player::Shared;
use crate::media::player::shared::POSITION_EVENT_SECONDS;

/// Decoded frames held for B-frame reordering and pacing.
const MAX_AHEAD_FRAMES: usize = 8;

/// A frame this far behind the clock is not decoded unless later pictures depend on it.
const LATE_SECONDS: f64 = 0.1;

/// A reference frame this far behind the clock is dropped with the rest of its GOP.
const RESYNC_SECONDS: f64 = 0.5;

/// Pace-loop sleep bounds; the long one is the paused-clock poll.
pub(super) const PACE_MIN: Duration = Duration::from_millis(2);
const PACE_MAX: Duration = Duration::from_millis(50);
const PACE_PAUSED: Duration = Duration::from_millis(100);

/// Paces decoded frames against the player's clock and renders each one that falls due.
pub(super) struct Presenter {
    shared: Arc<Shared>,
    renderer: Arc<Mutex<dyn VideoFrameRenderer>>,
    heap: BinaryHeap<Reverse<Frame>>,
    /// Post-seek: drop frames before this time.
    discard_until: Option<f64>,
    /// The first frame after start/seek shows immediately, clock regardless.
    presented_any: bool,
    last_position: f64,
}

/// What the video thread does with a packet, given how late its frame is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Triage {
    Decode,
    /// Late, and no later picture depends on it.
    Skip,
    /// Too late to catch up: drop the decoder and resume at the next keyframe in time.
    Resync,
}

/// Triages a packet whose frame is `lateness` seconds behind the clock.
pub(super) fn triage(lateness: f64, reference: bool) -> Triage {
    if lateness <= LATE_SECONDS {
        Triage::Decode
    } else if !reference {
        Triage::Skip
    } else if lateness > RESYNC_SECONDS {
        Triage::Resync
    } else {
        Triage::Decode
    }
}

pub(super) enum Pace {
    /// Nothing due yet (or interrupted); go back to the channel.
    Yield,
    Drained,
}

impl Presenter {
    pub(super) fn new(shared: Arc<Shared>, renderer: Arc<Mutex<dyn VideoFrameRenderer>>) -> Self {
        Self {
            shared,
            renderer,
            heap: BinaryHeap::new(),
            discard_until: None,
            presented_any: false,
            last_position: f64::NEG_INFINITY,
        }
    }

    pub(super) fn queue(&mut self, frame: Frame) {
        self.heap.push(Reverse(frame));
    }

    /// How far `pts` lies behind the clock; `None` until a frame is shown after start or seek.
    pub(super) fn lateness(&self, pts: f64) -> Option<f64> {
        self.presented_any.then(|| self.shared.clock_secs() - pts)
    }

    pub(super) fn reset(&mut self, target: f64) {
        self.heap.clear();
        self.discard_until = Some(target);
        self.presented_any = false;
        self.last_position = f64::NEG_INFINITY;
    }

    /// Presents every frame that is due, sleeping only while over the
    /// reorder/pacing depth (or when draining at EOS).
    pub(super) fn present_due(&mut self, epoch: u64, flush: &FlushPoint, drain: bool) -> Pace {
        loop {
            let Some(Reverse(frame)) = self.heap.peek() else {
                return Pace::Drained;
            };
            let pts = frame.pts();
            let must_flush = drain || self.heap.len() > MAX_AHEAD_FRAMES || !self.presented_any;
            loop {
                if self.shared.is_quit() || flush.epoch() != epoch || self.shared.seek_pending() {
                    return Pace::Yield;
                }
                let clock = self.shared.clock_secs();
                if pts <= clock || (!self.presented_any && !drain) {
                    break;
                }
                if !must_flush {
                    return Pace::Yield;
                }
                let wait = if self.shared.is_paused() {
                    PACE_PAUSED
                } else {
                    Duration::from_secs_f64(pts - clock).clamp(PACE_MIN, PACE_MAX)
                };
                thread::sleep(wait);
            }
            let Some(Reverse(frame)) = self.heap.pop() else {
                return Pace::Drained;
            };
            let clock = self.shared.clock_secs();
            let superseded = self
                .heap
                .peek()
                .is_some_and(|Reverse(next)| next.pts() <= clock);
            self.show(frame, superseded);
        }
    }

    /// Renders `frame` unless it is `superseded` by a newer frame already due.
    fn show(&mut self, frame: Frame, superseded: bool) {
        let pts = frame.pts();
        if let Some(target) = self.discard_until {
            if pts < target - 1e-3 {
                return;
            }
            self.discard_until = None;
        }
        // Only a newer due frame replaces a late one; dropping it alone would freeze the picture.
        if self.presented_any && superseded {
            log::debug!("video: late frame {pts:.3}s skipped");
            return;
        }
        if !self.shared.video_track_enabled() {
            return;
        }
        log::trace!("video: present {pts:.3}s");
        if let Some(video_frame) = frame.to_video_frame() {
            self.renderer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .render(video_frame);
            self.presented_any = true;
            self.shared.send_event(PlayerEvent::VideoFrameUpdated);
            // Position events come from audio when there is any.
            if !self.shared.has_audio() && pts - self.last_position >= POSITION_EVENT_SECONDS {
                self.last_position = pts;
                self.shared.send_event(PlayerEvent::PositionChanged(pts));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triages_by_lateness_and_reference() {
        let in_time = LATE_SECONDS / 2.0;
        let late = (LATE_SECONDS + RESYNC_SECONDS) / 2.0;
        let hopeless = RESYNC_SECONDS * 2.0;
        assert_eq!(triage(in_time, false), Triage::Decode);
        assert_eq!(triage(in_time, true), Triage::Decode);
        assert_eq!(triage(late, false), Triage::Skip);
        assert_eq!(triage(late, true), Triage::Decode);
        assert_eq!(triage(hopeless, false), Triage::Skip);
        assert_eq!(triage(hopeless, true), Triage::Resync);
    }
}
