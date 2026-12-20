//! Toolbar/router commands on [`AppBrowser`], and the page-zoom ladder.

use super::{AppBrowser, try_into_url};
use crate::config::AppConfig;

#[derive(Clone)]
pub enum BrowserCommand {
    Back,
    Forward,
    Reload,
    Load,
    /// Navigate the active tab to the configured home page (`[home] page`).
    Home,
    /// Toggle reader mode on the active page (see [`super::reader`]).
    Reader,
    /// Step the active tab's page zoom along [`ZOOM_LADDER`] (+1 in, -1 out);
    /// `0` resets to the config default.
    Zoom(i32),
    /// Hand fullscreen back to the chrome. The page keeps its own state per
    /// spec, so Servo has to be told to leave — redrawing the bar is not enough.
    ExitFullscreen,
}

/// The page-zoom steps (Firefox's ladder), walked by [`BrowserCommand::Zoom`].
const ZOOM_LADDER: &[f32] = &[
    0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

impl AppBrowser {
    pub fn execute_command(&mut self, command: &BrowserCommand, config: &AppConfig) {
        let kiosk = self.inner.kiosk_hosts.borrow().is_some();
        if kiosk && !matches!(command, BrowserCommand::ExitFullscreen) {
            return;
        }
        match command {
            BrowserCommand::Back => _ = self.inner.active_webview().map(|x| x.go_back(1)),
            BrowserCommand::Forward => _ = self.inner.active_webview().map(|x| x.go_forward(1)),
            // A placeholder reloads the page it stands for.
            BrowserCommand::Reload if self.retry_unloaded(config) => {}
            BrowserCommand::Reload => {
                if let Some(webview) = self.inner.active_webview() {
                    self.mark_loading();
                    webview.reload();
                }
            }
            BrowserCommand::Reader => self.toggle_reader(),
            BrowserCommand::ExitFullscreen => {
                if let Some(webview) = self.inner.active_webview() {
                    webview.exit_fullscreen();
                }
            }
            BrowserCommand::Zoom(delta) => self.zoom(*delta),
            BrowserCommand::Load | BrowserCommand::Home => {
                let Some(url) = self.load_target(command, config) else {
                    log::warn!("failed to parse the address to load");
                    return;
                };
                self.get_state_mut().draft = None;
                // The embedder's own loads skip the navigation check a page's go through.
                if self.inner.is_download_url(&url) {
                    self.inner.queue_download(&url, None);
                    return;
                }
                let Some(webview) = self.inner.active_webview() else {
                    return;
                };
                self.get_state_mut().heading = Some(url.to_string());
                self.mark_loading();
                webview.load(url);
            }
        }
    }

    /// Load `url` in the active tab as a page, past the download check its name
    /// would trip.
    pub fn load_page(&self, url: &str) {
        let Ok(url) = ::url::Url::parse(url) else {
            return;
        };
        let Some(webview) = self.inner.active_webview() else {
            return;
        };
        self.get_state_mut().heading = Some(url.to_string());
        self.mark_loading();
        webview.load(url);
    }

    /// Arm the active tab's loading flag; `Complete` clears it. Servo sends
    /// `LoadStatus::Started` only for page-initiated navigations, and back /
    /// forward reuse the session-history document with no load at all.
    pub(super) fn mark_loading(&self) {
        let now = self.inner.in_force();
        let active = self.inner.active.get();
        if let Some(tab) = self.inner.tabs.borrow_mut().get_mut(active) {
            tab.state.loading = true;
            if let Some(loaded) = &mut tab.state.loaded {
                loaded.reload(&now);
            }
            // Not left to Servo's notify: a page that never sends it would hide
            // the chrome for the rest of the session.
            tab.state.fullscreen = false;
            // Ours, a reload of the same URL included, is looked at afresh.
            tab.state.reader_checked.clear();
        }
    }

    /// The URL `command` loads in the active tab, for a command that loads one.
    pub fn load_target(&self, command: &BrowserCommand, config: &AppConfig) -> Option<::url::Url> {
        let search = config.browser.search_url();
        match command {
            BrowserCommand::Load => try_into_url(self.state().address(), search),
            BrowserCommand::Home => try_into_url(&config.home.page, search),
            _ => None,
        }
    }

    /// Step the active tab's page zoom to the next [`ZOOM_LADDER`] entry in the
    /// given direction (so an off-ladder config default still steps sensibly);
    /// `0` resets to the default. Page zoom reflows and is per-WebView.
    fn zoom(&self, delta: i32) {
        let Some(webview) = self.inner.active_webview() else {
            return;
        };
        let current = webview.page_zoom();
        let target = match delta {
            0 => self.inner.default_zoom,
            d if d > 0 => *ZOOM_LADDER
                .iter()
                .find(|z| **z > current + 0.005)
                .unwrap_or(ZOOM_LADDER.last().expect("ZOOM_LADDER is non-empty")),
            _ => *ZOOM_LADDER
                .iter()
                .rev()
                .find(|z| **z < current - 0.005)
                .unwrap_or(&ZOOM_LADDER[0]),
        };
        webview.set_page_zoom(target);
    }

    /// The active tab's page zoom as a percentage, when it differs from the
    /// config default — feeds the toolbar's zoom chip (hidden at the default).
    pub fn zoom_chip(&self) -> Option<u16> {
        let zoom = self.inner.active_webview().map(|w| w.page_zoom())?;
        ((zoom - self.inner.default_zoom).abs() > 0.005).then(|| (zoom * 100.0).round() as u16)
    }
}
