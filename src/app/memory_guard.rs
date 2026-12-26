//! The memory guard (`[performance] memory_guard`): when the [`MemoryGuard`]
//! trips, unload the hidden tabs holding a page, to load again when shown; with
//! none, unload the shown tab into a placeholder naming its page. Servo cannot
//! suspend or shrink a page, so closing its webview is the only lever.
//!
//! [`Guard`] judges a trip into a [`Verdict`]; [`App`] carries the verdict out.

use super::App;
use crate::browser::{HOME_URL, UnloadReason, Unloaded};
use crate::event::user::UserEventSender;
use crate::platform::memory_guard::{MemoryGuard, Trip};
use crate::ui::{NOTICE, Toast};

/// What the app does about memory on this pass.
#[derive(Debug, PartialEq)]
pub(super) enum Verdict {
    Idle,
    /// Unload every hidden tab holding a page.
    UnloadHidden,
    /// Unload the shown tab.
    UnloadShown(UnloadReason),
    Quit,
}

/// The app's state a pass is judged against.
pub(super) struct Context {
    /// `[performance] memory_guard`; off, a trip is only logged.
    pub enabled: bool,
    pub kiosk: bool,
}

/// The guard's thread.
pub(super) struct Guard {
    /// `None` where system memory cannot be read.
    worker: Option<MemoryGuard>,
}

impl Guard {
    /// Start watching under the given limits (see [`MemoryGuard::start`]).
    pub(super) fn start(waker: UserEventSender, floor_mb: u32, pressure_pct: u32) -> Self {
        Self {
            worker: MemoryGuard::start(waker, floor_mb, pressure_pct),
        }
    }

    /// Judge the trip since the last pass into a verdict. `hidden_loaded` tells
    /// whether a hidden tab holds a page; it is asked only on a trip.
    pub(super) fn poll(&self, cx: &Context, hidden_loaded: impl FnOnce() -> bool) -> Verdict {
        let trip = self.worker.as_ref().and_then(MemoryGuard::take_trip);
        decide(trip, cx, hidden_loaded)
    }
}

/// [`Guard::poll`] for a given trip.
fn decide(trip: Option<Trip>, cx: &Context, hidden_loaded: impl FnOnce() -> bool) -> Verdict {
    let Some(trip) = trip else {
        return Verdict::Idle;
    };
    if !cx.enabled {
        log::warn!("memory guard: {trip}; off, nothing closed");
        Verdict::Idle
    } else if cx.kiosk {
        // Closing the game would leave a kiosk with nothing to run.
        log::warn!("memory guard: {trip}; kiosk, quitting");
        Verdict::Quit
    } else if hidden_loaded() {
        log::warn!("memory guard: {trip}; unloading the hidden tabs");
        Verdict::UnloadHidden
    } else {
        log::warn!("memory guard: {trip}");
        Verdict::UnloadShown(reason(trip))
    }
}

/// What the placeholder says of `trip`.
fn reason(trip: Trip) -> UnloadReason {
    match trip {
        Trip::LowMemory { .. } => UnloadReason::LowMemory,
        Trip::Pressure { .. } => UnloadReason::Pressure,
    }
}

impl App {
    /// Carry out the guard's verdict for this pass.
    pub(super) fn poll_memory_guard(&mut self) {
        let cx = Context {
            enabled: self.config.performance.memory_guard,
            kiosk: self.kiosk,
        };
        let browser = &self.browser;
        match self.memory_guard.poll(&cx, || browser.hidden_loaded()) {
            Verdict::Idle => {}
            Verdict::UnloadHidden => self.unload_hidden_for_memory(),
            Verdict::UnloadShown(reason) => self.unload_shown_for_memory(reason),
            Verdict::Quit => self.shutdown(),
        }
    }

    /// Unload the hidden tabs holding a page; they load again when shown.
    fn unload_hidden_for_memory(&mut self) {
        let count = self.browser.unload_hidden_tabs();
        log::warn!("memory guard: unloaded {count} hidden tabs");
        self.heap_trim.schedule();
        self.save_session();
        let text = match count {
            1 => "A hidden tab unloaded to free memory".to_string(),
            count => format!("{count} hidden tabs unloaded to free memory"),
        };
        self.ui.toast_for(Toast::warn(text), NOTICE);
    }

    /// Unload the shown tab into a placeholder naming its page and `reason`.
    /// Home and a placeholder hold no page to unload.
    fn unload_shown_for_memory(&mut self, reason: UnloadReason) {
        let index = self.browser.active_tab();
        let Some(tab) = self.browser.tabs().into_iter().nth(index) else {
            return;
        };
        if tab.url == HOME_URL || tab.unloaded.is_some() {
            log::warn!("memory guard: tab {index} holds no page to unload; left open");
            return;
        }
        log::warn!("memory guard: unloading tab {index} ({})", tab.url);
        let page = Unloaded {
            url: tab.url,
            title: tab.title,
            reason,
        };
        if !self.browser.unload_tab(index, &page) {
            return;
        }
        self.heap_trim.schedule();
        // Now, so a freeze or a kill cannot restore the page.
        self.save_session();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::memory_guard::Headroom;

    const TRIP: Trip = Trip::Pressure {
        some_avg10: 50.0,
        free: Headroom {
            ram_kb: 0,
            swap_kb: 0,
        },
    };

    const CX: Context = Context {
        enabled: true,
        kiosk: false,
    };

    fn not_asked() -> bool {
        panic!("the tabs are read only on a trip")
    }

    #[test]
    fn idle_without_a_trip() {
        assert_eq!(decide(None, &CX, not_asked), Verdict::Idle);
    }

    #[test]
    fn off_only_logs_the_trip() {
        let cx = Context {
            enabled: false,
            ..CX
        };
        assert_eq!(decide(Some(TRIP), &cx, not_asked), Verdict::Idle);
    }

    #[test]
    fn a_kiosk_quits() {
        let cx = Context { kiosk: true, ..CX };
        assert_eq!(decide(Some(TRIP), &cx, not_asked), Verdict::Quit);
    }

    #[test]
    fn the_hidden_tabs_unload_first() {
        assert_eq!(decide(Some(TRIP), &CX, || true), Verdict::UnloadHidden);
    }

    #[test]
    fn the_shown_tab_unloads_once_no_hidden_one_holds_a_page() {
        assert_eq!(
            decide(Some(TRIP), &CX, || false),
            Verdict::UnloadShown(UnloadReason::Pressure)
        );
        let low = Trip::LowMemory {
            free: Headroom {
                ram_kb: 0,
                swap_kb: 0,
            },
            floor_kb: 0,
        };
        assert_eq!(
            decide(Some(low), &CX, || false),
            Verdict::UnloadShown(UnloadReason::LowMemory)
        );
    }
}
