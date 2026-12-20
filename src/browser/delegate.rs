//! Every reaction to Servo lives here: the [`servo::WebViewDelegate`] impl on
//! [`AppBrowserInner`] — frame/URL/load-status notifications, the
//! download-navigation interception (see [`crate::data::downloads`]), and the
//! ad-block hook over every resource load (see [`crate::browser::filter::adblock`]). New
//! delegate hooks (favicons, dialogs, notifications, …) belong in this file.

use super::{AppBrowserInner, BrowserState, Favicon, Tab, TabMode};
use crate::event::user::UserEvent;
use content_security_policy::Destination;
use servo::WebView;
use std::cell::{Cell, RefCell};
use url::Url;

impl AppBrowserInner {
    /// Whether navigating to `url` should download it instead: an `http(s)` URL
    /// whose path's last segment carries one of the configured file extensions.
    pub(super) fn is_download_url(&self, url: &Url) -> bool {
        if url.scheme() != "http" && url.scheme() != "https" {
            return false;
        }
        let Some(name) = url.path_segments().and_then(|mut s| s.next_back()) else {
            return false;
        };
        let Some((stem, ext)) = name.rsplit_once('.') else {
            return false;
        };
        !stem.is_empty()
            && self
                .download_exts
                .iter()
                .any(|e| e.eq_ignore_ascii_case(ext))
    }
}

impl AppBrowserInner {
    /// The cookies the browser holds for `url`, as a `Cookie` header value;
    /// `None` without any.
    pub(super) fn cookie_header(&self, url: &str) -> Option<String> {
        let url = Url::parse(url).ok()?;
        let cookies = self
            .servo
            .site_data_manager()
            .cookies_for_url(url, servo::CookieSource::HTTP);
        let header = cookies
            .iter()
            .map(|c| format!("{}={}", c.name(), c.value()))
            .collect::<Vec<_>>()
            .join("; ");
        (!header.is_empty()).then_some(header)
    }

    /// Whether this is a kiosk session (see [`super::AppBrowser::set_kiosk`]).
    fn kiosk(&self) -> bool {
        self.kiosk_hosts.borrow().is_some()
    }

    /// Whether a page may navigate to `url`: always outside a kiosk session; in
    /// one, only to a host that served a document, or to a scheme with no host.
    fn kiosk_allows(&self, url: &Url) -> bool {
        let hosts = self.kiosk_hosts.borrow();
        let Some(hosts) = hosts.as_ref() else {
            return true;
        };
        match url.scheme() {
            "http" | "https" => url.host_str().is_some_and(|host| hosts.contains(host)),
            _ => true,
        }
    }

    /// Let a kiosk session's pages navigate to `url`'s host.
    fn kiosk_admit(&self, url: &Url) {
        if let (Some(hosts), Some(host)) = (self.kiosk_hosts.borrow_mut().as_mut(), url.host_str())
        {
            hosts.insert(host.to_string());
        }
    }

    /// `url` as history records it: as it reads once cleaned, so a tracked
    /// address about to replace itself is never kept.
    fn visit_url(&self, url: &Url) -> String {
        let clean = match self.clean_links.get() {
            true => super::filter::link_cleaning::clean(url),
            false => None,
        };
        clean.as_ref().unwrap_or(url).to_string()
    }

    /// Queue `url` for our own fetch (see [`crate::data::downloads`]), sent with
    /// `referer` when a page linked to it.
    pub(super) fn queue_download(&self, url: &Url, referer: Option<String>) {
        log::info!("intercepting download navigation: {url}");
        self.download_requests.push(super::DownloadRequest {
            url: url.to_string(),
            referer,
            suggested_name: None,
            cookie: None,
        });
    }
}

impl servo::WebViewDelegate for AppBrowserInner {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.repaint_pending.set(true);
        self.event_sender.send(UserEvent::BrowserFrameReady);
    }

    fn notify_url_changed(&self, webview: WebView, url: Url) {
        // A redirect may commit a host the first load did not name.
        self.kiosk_admit(&url);
        // Update whichever tab navigated (so its address bar is right once shown);
        // only log to history when it's the tab the user is actually viewing.
        if let Some(i) = self.tab_index(webview.id()) {
            let visit = self.visit_url(&url);
            let unloaded = super::pages::unloaded::Unloaded::from_url(&url);
            let url = url.to_string();
            let now = self.in_force();
            let mut tabs = self.tabs.borrow_mut();
            let host = crate::data::page_icons::host_key;
            let new_host = host(&tabs[i].state.page_url) != host(&url);
            let state = &mut tabs[i].state;
            match &mut state.loaded {
                None => state.loaded = Some(now),
                Some(loaded) => {
                    // A loading tab commits a new document, which took what is in force.
                    if state.loading {
                        loaded.reload(&now);
                    }
                    // A new host gets a new runtime, which starts with the preset of now.
                    if new_host {
                        loaded.js_preset = now.js_preset;
                    }
                }
            }
            tabs[i].state.page_url = url.clone();
            tabs[i].state.heading = None;
            // A placeholder is no visit.
            let visited = unloaded.is_none();
            tabs[i].state.unloaded = unloaded;
            drop(tabs);
            if i == self.active.get() && visited {
                self.visited.push(visit);
            }
        }
    }

    fn notify_page_title_changed(&self, webview: WebView, title: Option<String>) {
        let Some(title) = title.filter(|title| !title.is_empty()) else {
            return;
        };
        if let Some(i) = self.tab_index(webview.id()) {
            let url = self.tabs.borrow()[i].state.page_url.clone();
            let url = Url::parse(&url).map_or(url, |parsed| self.visit_url(&parsed));
            self.titled.push((url, title));
        }
    }

    /// `HeadParsed` is dropped: Servo sends it from `HTMLBodyElement::bind_to_tree`,
    /// so a late `<body>` emits one with no `Complete` to follow. `Started` covers
    /// only page-initiated navigations; ours arm the flag themselves.
    fn notify_load_status_changed(&self, webview: WebView, status: servo::LoadStatus) {
        let loading = match status {
            servo::LoadStatus::Started => true,
            servo::LoadStatus::Complete | servo::LoadStatus::Stopped => false,
            servo::LoadStatus::HeadParsed => return,
        };
        let was_loading = match self.tab_index(webview.id()) {
            Some(i) => {
                let state = &mut self.tabs.borrow_mut()[i].state;
                if !loading {
                    state.heading = None;
                }
                std::mem::replace(&mut state.loading, loading)
            }
            None => true,
        };
        // A `Connected` reaches only the document loaded when it was sent, and each
        // one adds a pad, so it is repeated only for a `Complete` or `Stopped` that ends a load.
        if was_loading && !loading {
            // A hard kill skips the write at shutdown.
            self.servo.site_data_manager().persist();
            for (slot, name) in self.pads.borrow().live() {
                webview.notify_input_event(servo::InputEvent::Gamepad(
                    crate::event::gamepad_api::connected(slot, name, self.haptics.get()),
                ));
            }
        }
    }

    fn notify_favicon_changed(&self, webview: WebView) {
        if !self.page_icons.get() {
            return;
        }
        let Some(i) = self.tab_index(webview.id()) else {
            return;
        };
        let favicon = webview
            .favicon()
            .and_then(|image| Favicon::from_image(&image));
        let mut tabs = self.tabs.borrow_mut();
        if let Some(icon) = &favicon {
            self.new_icons
                .push((tabs[i].state.page_url.clone(), icon.clone()));
        }
        tabs[i].favicon = favicon;
        drop(tabs);
        self.event_sender.send(UserEvent::BrowserFrameReady);
    }

    /// Without this Servo answers `screen.width`, `availWidth` and `outerWidth`
    /// with zeroes, and a page that branches on them takes its narrowest layout.
    fn screen_geometry(&self, _webview: WebView) -> Option<servo::ScreenGeometry> {
        Some(self.screen.get())
    }

    /// The page enters and leaves fullscreen internally whatever we do, so this
    /// is where the chrome follows it, not a gate on the request.
    fn notify_fullscreen_state_changed(&self, webview: WebView, fullscreen: bool) {
        if let Some(i) = self.tab_index(webview.id()) {
            self.tabs.borrow_mut()[i].state.fullscreen = fullscreen;
        }
        // The chrome is rebuilt after the wait in the same pass, so without an
        // event of its own the bar would hide only on whatever came next.
        self.event_sender.send(UserEvent::BrowserFrameReady);
    }

    /// The chrome is rebuilt after the wait, so without an event of its own the
    /// active page's new cursor would show only on whatever came next.
    fn notify_cursor_changed(&self, webview: WebView, _cursor: servo::Cursor) {
        if self.tab_index(webview.id()) == Some(self.active.get()) {
            self.event_sender.send(UserEvent::BrowserFrameReady);
        }
    }

    /// Servo can't download: navigating to a file URL would just fail to render.
    /// Deny those navigations and queue the URL for our own fetch instead (see
    /// [`crate::data::downloads`]). Everything else proceeds normally.
    fn request_navigation(&self, webview: WebView, request: servo::NavigationRequest) {
        if !self.kiosk_allows(&request.url) {
            log::info!("kiosk: refused a navigation to {}", request.url);
            request.deny();
            return;
        }
        if !self.is_download_url(&request.url) {
            request.allow();
            return;
        }
        let url = request.url.clone();
        request.deny();
        if self.kiosk() {
            log::info!("kiosk: refused a download of {url}");
            return;
        }
        let referer = self
            .tab_index(webview.id())
            .and_then(|i| referer_for(&self.tabs.borrow()[i].state.page_url));
        self.queue_download(&url, referer);
    }

    /// An IME request marks "the user is typing", which mutes plain-key
    /// shortcuts; we show no keyboard for it. Select pickers and JS dialogs are
    /// queued for the prompt overlay, and the rest dismissed with their defaults.
    fn show_embedder_control(&self, _webview: WebView, control: servo::EmbedderControl) {
        match control {
            servo::EmbedderControl::InputMethod(ime) => {
                self.ime_control.set(Some(ime.id()));
                self.ime_allows_keyboard.set(ime.allow_virtual_keyboard());
            }
            servo::EmbedderControl::SelectElement(_) | servo::EmbedderControl::SimpleDialog(_) => {
                self.embedder_controls.push(control);
            }
            _ => log::info!("unhandled embedder control: dismissed with its default"),
        }
    }

    fn hide_embedder_control(&self, _webview: WebView, id: servo::EmbedderControlId) {
        if self.ime_control.get() == Some(id) {
            self.ime_control.set(None);
            return;
        }
        // A queued select/dialog Servo retracted (navigation, element removal,
        // …) — ids we never queued are harmless to push, the drain ignores them.
        self.dismissed_controls.push(id);
    }

    /// A page asked to open a new webview (`target="_blank"`, `window.open`).
    /// Servo destroys it immediately unless we keep a live handle, so it must go
    /// into `tabs`; it drives its own navigation, so no URL is set.
    fn request_create_new(&self, parent_webview: WebView, request: servo::CreateNewWebViewRequest) {
        if self.kiosk() {
            log::info!("kiosk: refused a page-opened tab");
            return;
        }
        // A page must not evict a tab of the user's, so the popup is declined
        // at the cap — except at one, where declining is a dead link.
        let replaces = self.max_tabs.get() == 1;
        if !replaces && !self.has_tab_room() {
            log::warn!("tab cap reached: declined a page-opened tab");
            self.toasts.push(super::BrowserToast::PopupRefused {
                cap: self.max_tabs.get(),
            });
            return;
        }
        let webview = self.build_webview(
            request.builder(self.rendering_ctx.clone()),
            parent_webview.delegate(),
            parent_webview.gamepad_delegate(),
        );

        // A game's popup stays in the game, and a launched bookmark's in the
        // bookmark; a reader view is the opener's own.
        let (mode, launched, space) = match self.tab_index(parent_webview.id()) {
            Some(i) => {
                let parent = &self.tabs.borrow()[i];
                let mode = match parent.state.mode {
                    TabMode::Game => TabMode::Game,
                    TabMode::Page | TabMode::Reader => TabMode::Page,
                };
                (mode, parent.state.launched.clone(), parent.space)
            }
            None => (TabMode::Page, None, self.current_space()),
        };
        // Dropping a `WebView` closes it in Servo, so the tab it replaces goes
        // with it rather than lingering behind the cap.
        if replaces {
            self.tabs.borrow_mut().clear();
        }
        self.adopt_tab(Tab {
            webview,
            state: BrowserState {
                mode,
                launched,
                ..BrowserState::default()
            },
            space,
            page_images: RefCell::default(),
            favicon: None,
            shown: Cell::default(),
            thumbnail: None,
            painted: Cell::default(),
            opened_home: false,
            cleaned: RefCell::default(),
        });
        self.event_sender.send(UserEvent::BrowserFrameReady);
    }

    /// Intercept resource loads: Home is answered with local
    /// HTML, and a load the ad blocker refuses gets an empty 200 so it fails soft.
    /// Dropping the load means "do not intercept".
    fn load_web_resource(&self, webview: WebView, load: servo::WebResourceLoad) {
        let req = load.request();
        let url = req.url.as_url().clone();

        if req.is_for_main_frame {
            self.kiosk_admit(&url);
        }

        // Ahead of adblock and the image cap.
        if let Some(site) = self.local_site.as_ref().filter(|site| site.owns(&url)) {
            site.serve(load);
            return;
        }

        // The injected capture script signals a waiting file by loading this URL,
        // which names no real host; the bytes come back over `evaluate_javascript`.
        if url.as_str().starts_with(super::blob_download::PING_URL) {
            if !self.kiosk() {
                self.blob_pings.push(webview);
            }
            finish_intercepted(load, servo::WebResourceResponse::new(url), Vec::new());
            return;
        }

        // A GET only: replaying a form's POST as a plain load would lose its body.
        if req.is_for_main_frame
            && req.method == http::Method::GET
            && self.clean_links.get()
            && let Some(clean) = super::filter::link_cleaning::clean(&url)
        {
            let tab = self.tab_index(webview.id());
            let bounced = req.is_redirect
                && tab.is_some_and(|i| {
                    self.tabs.borrow()[i].cleaned.borrow().as_ref() == Some(&clean)
                });
            if !bounced {
                log::debug!("clean links: {url} -> {clean}");
                let (response, body) = super::filter::link_cleaning::replacement(url, &clean);
                if let Some(i) = tab {
                    *self.tabs.borrow()[i].cleaned.borrow_mut() = Some(clean);
                }
                finish_intercepted(load, response, body);
                return;
            }
        }

        // Built-in pages, answered here and never fetched.
        let builtin = match req.is_for_main_frame {
            true if super::pages::home::is_home(&url) => Some(super::pages::home::render()),
            true if super::pages::junk_surfer::is_junk_surfer(&url) => {
                Some(super::pages::junk_surfer::render())
            }
            true if super::pages::about::is_about(&url) => Some(super::pages::about::render()),
            true if super::pages::unloaded::is_unloaded(&url) => {
                Some(super::pages::unloaded::render(&url))
            }
            _ => None,
        };

        let filter = self.content_filter.get();
        let is_subresource = builtin.is_none() && !req.is_for_main_frame;
        // Block ads and any lightweight-mode content categories (images / media
        // / fonts). Never the main document itself — only its subresources.
        let mut block =
            is_subresource && (self.adblock.should_block(req) || filter.blocks(req.destination));

        // Per-page image cap: Servo loads every image eagerly, and a huge grid
        // freezes the device. Counted per distinct image, not per element.
        if let Some(i) = self.tab_index(webview.id()) {
            if req.is_for_main_frame {
                let tab = &mut self.tabs.borrow_mut()[i];
                tab.page_images.get_mut().clear();
                tab.favicon = None;
                if tab.state.mode == TabMode::Reader {
                    tab.state.mode = TabMode::Page;
                }
            } else if is_subresource
                && !block
                && req.destination == Destination::Image
                && let Some(cap) = filter.image_cap()
                && !self.tabs.borrow()[i].page_images.borrow_mut().allow(
                    &url,
                    req.referrer_url.as_ref().map(servo::ServoUrl::as_url),
                    cap,
                )
            {
                log::debug!("image cap: blocked {url}");
                block = true;
            }
        }

        if let Some(html) = builtin {
            let html = html.into_bytes();
            let mut headers = http::HeaderMap::new();
            headers.insert(
                http::header::CONTENT_TYPE,
                http::HeaderValue::from_static("text/html; charset=utf-8"),
            );
            let response = servo::WebResourceResponse::new(url).headers(headers);
            finish_intercepted(load, response, html);
        } else if block {
            log::debug!("adblock: blocked {url}");
            let response = servo::WebResourceResponse::new(url);
            finish_intercepted(load, response, Vec::new());
        }
    }
}

impl servo::GamepadDelegate for AppBrowserInner {
    /// Queued for the main loop, which owns the SDL controllers this must play
    /// on (see [`crate::event::handler::AppEventHandler::haptic`]).
    fn handle_haptic_effect_request(&self, request: servo::GamepadHapticEffectRequest) {
        if !self.haptics.get() {
            // Only a document told rumble was supported before the toggle flipped
            // gets here; "complete" — reporting failure strands its promise.
            request.succeeded();
            return;
        }
        log::debug!("haptics: queued for pad slot {}", request.gamepad_index());
        self.haptic_requests.push(request);
    }
}

/// The linking page as a Referer: http(s) only, fragment and credentials stripped.
pub(super) fn referer_for(location: &str) -> Option<String> {
    let mut url = Url::parse(location).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    url.set_fragment(None);
    let _ = url.set_username("");
    let _ = url.set_password(None);
    Some(url.to_string())
}

/// Answer an intercepted load with `body`, always sending a chunk — even an
/// empty one. Servo marks a body `Done` only once a chunk arrived, and net's
/// subresource-integrity check panics on a body that isn't.
pub(super) fn finish_intercepted(
    load: servo::WebResourceLoad,
    response: servo::WebResourceResponse,
    body: Vec<u8>,
) {
    let mut intercepted = load.intercept(response);
    intercepted.send_body_data(body);
    intercepted.finish();
}
