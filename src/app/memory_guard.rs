//! The memory guard (`[performance] memory_guard`): when the [`MemoryGuard`]
//! trips, unload the tab holding the most memory into a placeholder naming its
//! page. Servo cannot suspend or shrink a page, so closing its webview is the
//! only lever.
//!
//! [`Guard`] judges a trip and the report it waits on into a [`Verdict`];
//! [`App`] carries the verdict out.

use super::App;
use crate::browser::{HOME_URL, UnloadReason, Unloaded};
use crate::data::session::TabInfo;
use crate::event::user::UserEventSender;
use crate::platform::memory_guard::{MemoryGuard, Trip};
use crate::ui::{NOTICE, Toast, site_label};
use servo::profile_traits::mem::MemoryReportResult;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a trip waits for the memory report before unloading the active tab.
/// A debug build took 4.3 s on a heavy page.
const REPORT_WAIT: Duration = Duration::from_secs(5);

/// What the app does about memory on this pass.
#[derive(Debug, PartialEq)]
pub(super) enum Verdict {
    Idle,
    /// Drop any report already in and ask for a fresh one.
    AskReport,
    /// Unload the tab at this index.
    Unload(usize, UnloadReason),
    Quit,
}

/// The app's state a pass is judged against.
pub(super) struct Context {
    /// `[performance] memory_guard`; off, a trip is only logged.
    pub enabled: bool,
    pub kiosk: bool,
    pub tab_count: usize,
    pub active_tab: usize,
    pub now: Instant,
}

/// The guard's thread and the report a trip waits on.
pub(super) struct Guard {
    /// `None` where system memory cannot be read.
    worker: Option<MemoryGuard>,
    /// When a trip requested the report naming the tab to unload, and why.
    asked: Option<(Instant, UnloadReason)>,
}

impl Guard {
    /// Start watching under the given limits (see [`MemoryGuard::start`]).
    pub(super) fn start(waker: UserEventSender, floor_mb: u32, pressure_pct: u32) -> Self {
        Self {
            worker: MemoryGuard::start(waker, floor_mb, pressure_pct),
            asked: None,
        }
    }

    /// Judge the trip since the last pass and the report a trip waits on into a
    /// verdict. `take_report` hands over the report in, with the tabs to read it
    /// against; it is called only while a report is awaited.
    pub(super) fn poll(
        &mut self,
        cx: &Context,
        take_report: impl FnOnce() -> Option<(MemoryReportResult, Vec<TabInfo>)>,
    ) -> Verdict {
        let trip = self.worker.as_ref().and_then(MemoryGuard::take_trip);
        self.decide(trip, cx, take_report)
    }

    /// [`Self::poll`] for a given trip.
    fn decide(
        &mut self,
        trip: Option<Trip>,
        cx: &Context,
        take_report: impl FnOnce() -> Option<(MemoryReportResult, Vec<TabInfo>)>,
    ) -> Verdict {
        if let Some(trip) = trip {
            if !cx.enabled {
                log::warn!("memory guard: {trip}; off, nothing closed");
            } else if cx.kiosk {
                // Closing the game would leave a kiosk with nothing to run.
                log::warn!("memory guard: {trip}; kiosk, quitting");
                return Verdict::Quit;
            } else if cx.tab_count > 1 {
                log::warn!("memory guard: {trip}; finding the heaviest tab");
                self.asked = Some((cx.now, reason(trip)));
                return Verdict::AskReport;
            } else {
                log::warn!("memory guard: {trip}");
                return Verdict::Unload(cx.active_tab, reason(trip));
            }
        }

        let Some((asked, why)) = self.asked else {
            return Verdict::Idle;
        };
        let waited = cx.now.saturating_duration_since(asked);
        let index = match take_report() {
            Some((report, tabs)) => {
                log::info!("memory guard: report in {} ms", waited.as_millis());
                heaviest_tab(&report, &tabs)
            }
            None if waited >= REPORT_WAIT => {
                log::warn!("memory guard: no report in time, unloading the active tab");
                None
            }
            None => return Verdict::Idle,
        };
        self.asked = None;
        Verdict::Unload(index.unwrap_or(cx.active_tab), why)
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
    /// Carry out the guard's verdict for this pass. Must run before the debug
    /// overlay takes the report a trip asked for.
    pub(super) fn poll_memory_guard(&mut self) {
        let cx = Context {
            enabled: self.config.performance.memory_guard,
            kiosk: self.kiosk,
            tab_count: self.browser.tab_count(),
            active_tab: self.browser.active_tab(),
            now: Instant::now(),
        };
        let browser = &self.browser;
        let verdict = self.memory_guard.poll(&cx, || {
            browser
                .take_memory_report()
                .map(|report| (report, browser.tabs()))
        });
        match verdict {
            Verdict::Idle => {}
            Verdict::AskReport => {
                // A stale report may name the wrong tab.
                let _ = self.browser.take_memory_report();
                self.browser.request_memory_report();
            }
            Verdict::Unload(index, reason) => self.unload_for_memory(index, reason),
            Verdict::Quit => self.shutdown(),
        }
    }

    /// Unload the tab at `index` into a placeholder naming its page and
    /// `reason`. Home and a placeholder hold no page to unload.
    fn unload_for_memory(&mut self, index: usize, reason: UnloadReason) {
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
        // The shown tab's placeholder explains itself.
        if index != self.browser.active_tab() {
            let text = format!("{} unloaded to free memory", site_label(&page.url));
            self.ui.toast_for(Toast::warn(text), NOTICE);
        }
    }
}

/// The tab charged the most bytes. Report paths open with `url(<urls>)`, where
/// a script thread lists its documents joined by ", "; its total is split evenly.
fn heaviest_tab(report: &MemoryReportResult, tabs: &[TabInfo]) -> Option<usize> {
    let mut by_url: HashMap<&str, usize> = HashMap::new();
    for process in &report.results {
        for r in &process.reports {
            let Some(urls) = r
                .path
                .first()
                .and_then(|p| p.strip_prefix("url("))
                .and_then(|p| p.strip_suffix(')'))
            else {
                continue;
            };
            let urls: Vec<&str> = urls.split(", ").collect();
            for url in &urls {
                *by_url.entry(url).or_default() += r.size / urls.len();
            }
        }
    }
    tabs.iter()
        .enumerate()
        .filter_map(|(i, tab)| by_url.get(tab.url.as_str()).map(|&size| (i, size)))
        .max_by_key(|&(_, size)| size)
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::memory_guard::Headroom;
    use servo::profile_traits::mem::{MemoryReport, Report, ReportKind};

    fn report(entries: &[(&str, usize)]) -> MemoryReportResult {
        let reports = entries
            .iter()
            .map(|&(prefix, size)| Report {
                path: vec![prefix.to_string(), "js".to_string()],
                kind: ReportKind::ExplicitJemallocHeapSize,
                size,
            })
            .collect();
        MemoryReportResult {
            results: vec![MemoryReport {
                pid: 0,
                is_main_process: true,
                reports,
            }],
        }
    }

    fn tabs(urls: &[&str]) -> Vec<TabInfo> {
        urls.iter()
            .map(|url| TabInfo {
                title: String::new(),
                url: url.to_string(),
                unloaded: None,
                active: false,
                launched: false,
                space: 0,
                current: false,
                favicon: None,
                thumbnail: None,
            })
            .collect()
    }

    #[test]
    fn picks_the_tab_with_the_most_bytes() {
        let report = report(&[
            ("url(https://a.test/)", 10),
            ("url(https://b.test/)", 300),
            ("url(https://b.test/)", 50),
            ("image-cache", 1000),
        ]);
        let tabs = tabs(&["https://a.test/", "https://b.test/"]);
        assert_eq!(heaviest_tab(&report, &tabs), Some(1));
    }

    /// A script thread's total is shared by the documents it serves.
    #[test]
    fn splits_a_shared_script_thread() {
        let report = report(&[
            ("url(https://a.test/, https://a.test/x)", 400),
            ("url(https://b.test/)", 250),
        ]);
        let tabs = tabs(&["https://a.test/", "https://b.test/"]);
        assert_eq!(heaviest_tab(&report, &tabs), Some(1));
    }

    #[test]
    fn none_when_no_tab_is_named() {
        let report = report(&[("image-cache", 1000)]);
        assert_eq!(heaviest_tab(&report, &tabs(&["https://a.test/"])), None);
    }

    const TRIP: Trip = Trip::Pressure {
        some_avg10: 50.0,
        free: Headroom {
            ram_kb: 0,
            swap_kb: 0,
        },
    };

    fn guard() -> Guard {
        Guard {
            worker: None,
            asked: None,
        }
    }

    fn cx(tab_count: usize, now: Instant) -> Context {
        Context {
            enabled: true,
            kiosk: false,
            tab_count,
            active_tab: 0,
            now,
        }
    }

    fn no_report() -> Option<(MemoryReportResult, Vec<TabInfo>)> {
        None
    }

    fn never_asked() -> Option<(MemoryReportResult, Vec<TabInfo>)> {
        panic!("report taken while none was awaited")
    }

    #[test]
    fn idle_without_a_trip() {
        let mut guard = guard();
        assert_eq!(
            guard.decide(None, &cx(2, Instant::now()), never_asked),
            Verdict::Idle
        );
    }

    #[test]
    fn off_only_logs_the_trip() {
        let mut guard = guard();
        let cx = Context {
            enabled: false,
            ..cx(2, Instant::now())
        };
        assert_eq!(guard.decide(Some(TRIP), &cx, never_asked), Verdict::Idle);
        assert_eq!(guard.asked, None);
    }

    #[test]
    fn a_kiosk_quits() {
        let mut guard = guard();
        let cx = Context {
            kiosk: true,
            ..cx(2, Instant::now())
        };
        assert_eq!(guard.decide(Some(TRIP), &cx, never_asked), Verdict::Quit);
    }

    #[test]
    fn a_lone_tab_unloads_at_once() {
        let mut guard = guard();
        let cx = Context {
            active_tab: 3,
            ..cx(1, Instant::now())
        };
        assert_eq!(
            guard.decide(Some(TRIP), &cx, never_asked),
            Verdict::Unload(3, UnloadReason::Pressure)
        );
    }

    #[test]
    fn several_tabs_unload_the_one_the_report_names() {
        let mut guard = guard();
        let now = Instant::now();
        assert_eq!(
            guard.decide(Some(TRIP), &cx(2, now), never_asked),
            Verdict::AskReport
        );
        assert_eq!(guard.decide(None, &cx(2, now), no_report), Verdict::Idle);
        let take = || {
            let report = report(&[("url(https://a.test/)", 10), ("url(https://b.test/)", 300)]);
            Some((report, tabs(&["https://a.test/", "https://b.test/"])))
        };
        assert_eq!(
            guard.decide(None, &cx(2, now), take),
            Verdict::Unload(1, UnloadReason::Pressure)
        );
        assert_eq!(guard.decide(None, &cx(2, now), never_asked), Verdict::Idle);
    }

    /// The reason a trip gives survives the wait for the report.
    #[test]
    fn the_unload_carries_the_trips_reason() {
        let mut guard = guard();
        let now = Instant::now();
        let low = Trip::LowMemory {
            free: Headroom {
                ram_kb: 0,
                swap_kb: 0,
            },
            floor_kb: 0,
        };
        guard.decide(Some(low), &cx(2, now), never_asked);
        let take = || {
            Some((
                report(&[("url(https://a.test/)", 10)]),
                tabs(&["https://a.test/"]),
            ))
        };
        assert_eq!(
            guard.decide(None, &cx(2, now), take),
            Verdict::Unload(0, UnloadReason::LowMemory)
        );
    }

    #[test]
    fn a_report_naming_no_tab_unloads_the_active_one() {
        let mut guard = guard();
        let now = Instant::now();
        guard.decide(Some(TRIP), &cx(2, now), never_asked);
        let take = || Some((report(&[("image-cache", 1000)]), tabs(&["https://a.test/"])));
        assert_eq!(
            guard.decide(None, &cx(2, now), take),
            Verdict::Unload(0, UnloadReason::Pressure)
        );
    }

    #[test]
    fn no_report_in_time_unloads_the_active_tab() {
        let mut guard = guard();
        let now = Instant::now();
        guard.decide(Some(TRIP), &cx(2, now), never_asked);
        let short = now + REPORT_WAIT - Duration::from_millis(1);
        assert_eq!(guard.decide(None, &cx(2, short), no_report), Verdict::Idle);
        assert_eq!(
            guard.decide(None, &cx(2, now + REPORT_WAIT), no_report),
            Verdict::Unload(0, UnloadReason::Pressure)
        );
        assert_eq!(guard.asked, None);
    }
}
