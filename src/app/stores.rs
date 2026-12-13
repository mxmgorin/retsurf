//! retsurf's own stores on disk: the tab session, history, the config and the
//! page icons. Written on a throttle and at exit, read back at startup.

use super::App;
use crate::browser::Favicon;
use crate::data::page_icons;
use crate::ui::{Toast, NOTICE};
use std::time::{Duration, Instant};

/// How often the main loop flushes the deferred stores — history and the tab
/// session — to disk, on frames it is awake for anyway. Coalesces the writes
/// that used to rewrite `history.toml` on every page load.
const FLUSH_INTERVAL: Duration = Duration::from_secs(5);

impl App {
    /// Write the deferred stores once the interval since the last write is up.
    pub(super) fn flush_due(&mut self) {
        // Recording only marks history dirty; the throttled flush collapses a
        // browsing burst to one write, and never schedules an idle wake.
        if self.last_flush.elapsed() >= FLUSH_INTERVAL {
            self.flush_user_data();
            self.last_flush = Instant::now();
            self.session.settle_restore(self.last_flush);
        }
    }

    /// Reopen at the size the window was left at. [`AppWindow::remembered_size`](crate::platform::window::AppWindow::remembered_size)
    /// offers only a size the user chose, so a handheld never rewrites its config.
    pub(super) fn save_window_size(&mut self) {
        let Some((width, height)) = self.window.remembered_size() else {
            return;
        };
        let before = (self.config.display.width, self.config.display.height);
        (self.config.display.width, self.config.display.height) = (width, height);
        // Clamped like a hand-edited size, so an oversized window settles rather
        // than rewriting the file on every exit.
        self.config.sanitize();
        if (self.config.display.width, self.config.display.height) != before {
            self.save_config();
        }
    }

    /// Fill the empty tab list at startup: `first` when given, else the saved
    /// session, or the home page when there is none. `restore_tabs` off drops
    /// the stored session instead, and a session the last launch died
    /// restoring is skipped with a toast.
    pub(super) fn open_first_tabs(&mut self, first: Option<&str>) {
        if let Some(url) = first {
            self.browser.open_tab(url);
            return;
        }
        let failed = self.session.take_failed_restore();
        if !self.config.browser.restore_tabs {
            self.session.discard();
        } else if failed && !self.session.urls().is_empty() {
            log::warn!("session: the last launch died restoring its tabs; not reopening them");
            self.ui.toast_for(
                Toast::warn("Tabs not reopened: the browser closed while loading them"),
                NOTICE,
            );
        } else {
            self.session.begin_restore();
            if self
                .browser
                .restore_tabs(self.session.urls(), self.session.active())
            {
                return;
            }
            self.session.end_restore();
        }
        self.browser.open_tab(&self.config.home.page);
    }

    /// Cache `url`'s site icon for the saved lists. With history off only the
    /// bookmarked sites are kept, or the cache would be a history.
    pub(super) fn store_page_icon(&self, url: &str, icon: &Favicon) {
        let Some(host) = page_icons::host_key(url) else {
            return;
        };
        if self.config.history.enabled || self.ui.hub.icon_hosts(false).contains(&host) {
            page_icons::save(&host, icon);
        }
    }

    /// Drop the icons of hosts nothing references any more: the Hub's stores trim
    /// themselves, the cache does not.
    pub(super) fn prune_page_icons(&self) {
        let mut keep = self.ui.hub.icon_hosts(true);
        keep.extend(
            self.session
                .urls()
                .iter()
                .filter_map(|u| page_icons::host_key(u)),
        );
        page_icons::prune(&keep);
    }

    /// Write retsurf's own buffered state (history, tab session, config) to disk.
    pub(super) fn flush_user_data(&mut self) {
        self.ui.hub.flush_history();
        self.save_session();
        self.flush_config();
    }

    /// Write everything kept across restarts to disk, site data included.
    pub(super) fn persist(&mut self) {
        self.flush_user_data();
        // The OS may kill the app from here on; that is not a failed restore.
        self.session.end_restore();
        self.browser.persist_site_data();
        self.browser.store_http_cache();
    }

    /// Write the config when a press changed it since the last write.
    fn flush_config(&mut self) {
        if self.config_dirty {
            self.save_config();
        }
    }

    /// Snapshot the open tabs for the next launch. A no-op with `restore_tabs`
    /// off, and a tab list unchanged since the last snapshot writes nothing.
    pub(super) fn save_session(&mut self) {
        if self.config.browser.restore_tabs && self.launch_url.is_none() && !self.kiosk {
            self.session.record(&self.browser.tabs());
        }
    }
}
