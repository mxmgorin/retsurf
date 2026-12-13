//! Downloads in the main loop: the ones the page denied navigation for, the
//! ones a page built in JS, and the page a site sends in a file's place.

use super::App;
use crate::ui::Toast;
use egui_phosphor::bold;
use std::time::{Duration, Instant};

/// How soon the same page coming back in a download's place counts as a loop.
const DOWNLOAD_PAGE_LOOP: Duration = Duration::from_secs(60);

impl App {
    /// Take in the download workers' progress and the downloads the page
    /// handed over since the last pass.
    /// Run before the UI is built, so the pass shows them.
    pub(super) fn drain_downloads(&mut self) {
        for finished in self.ui.hub.downloads.poll() {
            if let Some(page) = &finished.page {
                self.open_download_page(page);
            }
            self.ui.download_finished(&finished);
        }
        // Start the downloads the browser denied navigation for.
        for request in self.browser.take_download_requests() {
            match self.ui.hub.downloads.start(request, &self.event_sender) {
                Some(failed) => self.ui.download_finished(&failed),
                None => self
                    .ui
                    .toast(Toast::new(bold::DOWNLOAD_SIMPLE, "Download started")),
            }
        }
        // Files a page built in JS and handed us whole: ask the signalling
        // pages for them, then save whatever earlier reads returned.
        self.browser.poll_blob_downloads();
        for item in self.browser.take_blob_downloads() {
            let finished = self.ui.hub.downloads.save_captured(item);
            self.ui.download_finished(&finished);
        }
    }

    /// Open in the tab the page a site sent where a file was expected, such as a
    /// sign-in. Not the same page twice in a row: one leading straight back to
    /// the download would loop.
    fn open_download_page(&mut self, url: &str) {
        let looping = self
            .last_download_page
            .as_ref()
            .is_some_and(|(last, at)| last == url && at.elapsed() < DOWNLOAD_PAGE_LOOP);
        if looping {
            self.ui.toast(Toast::warn(
                "The site sent a page again instead of the file",
            ));
            return;
        }
        self.last_download_page = Some((url.to_string(), Instant::now()));
        self.browser.load_page(url);
        self.ui.toast(Toast::new(
            bold::GLOBE_SIMPLE,
            "The site sent a page instead of the file",
        ));
    }
}
