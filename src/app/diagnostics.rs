//! The `[debug]` instruments the main loop drives: paint timing, per-thread
//! cost, and the memory overlay's reports.

use super::frame_timer::FrameTimer;
use crate::browser::AppBrowser;
use crate::config::DebugConfig;
use crate::platform::thread_cpu::ThreadCpu;
use crate::platform::window::AppWindow;
use crate::ui::AppUi;
use std::time::{Duration, Instant};

/// How often the debug memory overlay (`[debug] memory_overlay`) refreshes its
/// figures by asking Servo for a new report.
const MEMORY_REPORT_INTERVAL: Duration = Duration::from_secs(1);

/// How often those figures also reach the log — the only way to read them on a
/// device whose screen is not where the answer is wanted.
const MEMORY_LOG_INTERVAL: Duration = Duration::from_secs(10);

/// The instruments, each inert unless its `[debug]` key is on.
pub(super) struct Diagnostics {
    /// Paint timing for `[debug] frame_timing`.
    pub frames: FrameTimer,
    /// Per-thread cost for `[debug] thread_cpu`.
    pub threads: ThreadCpu,
    /// Last time a memory report was requested (debug overlay only). Throttles
    /// the requests to [`MEMORY_REPORT_INTERVAL`] since each one walks every reporter.
    memory_report_at: Instant,
    /// Last time the report was written to the log (see [`MEMORY_LOG_INTERVAL`]).
    memory_log_at: Instant,
}

impl Diagnostics {
    pub(super) fn new(debug: &DebugConfig) -> Self {
        Self {
            frames: FrameTimer::new(debug.frame_timing),
            threads: ThreadCpu::new(debug.thread_cpu),
            memory_report_at: Instant::now(),
            memory_log_at: Instant::now(),
        }
    }

    /// Ask Servo for a report on a throttle, and adopt the latest one to
    /// have arrived — it comes back async, a frame or two later.
    pub(super) fn poll_memory(&mut self, ui: &mut AppUi, browser: &AppBrowser, window: &AppWindow) {
        if !ui.memory_reports_wanted() {
            return;
        }
        if self.memory_report_at.elapsed() >= MEMORY_REPORT_INTERVAL {
            browser.request_memory_report();
            self.memory_report_at = Instant::now();
        }
        if let Some(report) = browser.take_memory_report() {
            ui.set_memory_summary(report);
            // Slower than the overlay's refresh: the card should not
            // be written to every second.
            if self.memory_log_at.elapsed() >= MEMORY_LOG_INTERVAL {
                ui.log_memory_summary(window.egui_ctx(), window.compose_bytes());
                self.memory_log_at = Instant::now();
            }
        }
    }

    /// Close the pass for the instruments that report on a clock.
    pub(super) fn tick(&mut self) {
        self.frames.tick();
        self.threads.tick();
    }
}
