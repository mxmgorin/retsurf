//! The embedded Servo browser. The data model and shared state live here; tab
//! lifecycle in [`tabs`], page input and evaluated scripts in [`input`],
//! toolbar/router commands in [`command`]. All reactions to Servo (the
//! `WebViewDelegate` impl, download interception, ad blocking) live in
//! [`delegate`]; address-bar text interpretation in [`url`]. Around those:
//! [`engine`] (Servo construction and prefs), [`memory`] (reports and heap
//! profile), [`pads`] (what the page knows of the gamepads), [`pages::home`] /
//! [`reader`] (the built-in pages), [`game::scaling`] (a game sized to the screen),
//! [`game::textures`] (a game's textures shrunk to a limit),
//! [`blob_download`] and [`page_theme`] (user-content scripts), [`filter::adblock`] and
//! [`filter::content_filter`] (load filtering).

mod blob_download;

mod command;
mod compositing;
mod delegate;
mod engine;
mod favicon;
pub mod filter;
mod game;
mod input;
mod local_site;
pub mod memory;
mod page_theme;
mod page_values;
mod pages;
mod reader;
mod tab_order;
mod tabs;
mod thumbnail;
mod url;

pub use command::BrowserCommand;
pub use engine::effective_user_agent;
pub use favicon::Favicon;
pub use game::scaling::GameGeometry;
use local_site::LocalServer;
pub use local_site::LocalSite;
pub use page_values::{PageValue, PageValues};
pub use pages::about::ABOUT_URL;
pub use pages::home::HOME_URL;
pub use pages::junk_surfer::inline_game;
pub use pages::unloaded::{Reason as UnloadReason, Unloaded};
pub use thumbnail::Thumbnail;
pub use url::try_into_url;

mod pads;
pub use pads::PadSlots;

use crate::data::downloads::{BlobDownload, DownloadRequest};
use crate::platform::clipboard::Clipboard;
use crate::{
    browser::filter::{adblock::Adblock, content_filter::ContentFilter},
    config::{
        AppConfig, BrowserConfig, ExperimentalConfig, PageTheme, TabLayout,
        js_preset::{self, JsPreset},
    },
    event::user::{FrameQueue, UserEvent, UserEventSender},
};
use servo::profile_traits::mem::MemoryReportResult;
use servo::{DeviceIntRect, EventLoopWaker, RenderingContext, WebView};
use servo_base::generic_channel::GenericCallback;
use std::{
    cell::{Cell, Ref, RefCell, RefMut},
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex},
};

/// WebAudio factory methods Servo lacks (`createScriptProcessor` and etc.);
/// games die at init without them, so every document gets a facade first.
const WEBAUDIO_COMPAT_JS: &str = include_str!("assets/webaudio_compat.js");
/// IDBIndex cursors over a store snapshot; Emscripten's IDBFS stalls without them.
const IDB_INDEX_COMPAT_JS: &str = include_str!("assets/idb_index_compat.js");
/// WebAssembly streaming over a buffered body; a script-made stream never settles.
const WASM_STREAMING_COMPAT_JS: &str = include_str!("assets/wasm_streaming_compat.js");
/// `gamepadconnected` for late listeners; Servo fires it only at the first gesture.
const GAMEPAD_COMPAT_JS: &str = include_str!("assets/gamepad_compat.js");
/// The focused field scrolled back into view when the viewport shrinks under it.
const FOCUS_IN_VIEW_JS: &str = include_str!("assets/focus_in_view.js");
/// Caps WebGL's texture units; `WEBGL_TEXTURE_UNITS` is the cap.
const WEBGL_TEXTURE_UNITS_JS: &str = include_str!("assets/webgl_texture_units.js");

pub struct AppBrowser {
    inner: Rc<AppBrowserInner>,
    /// The memory profile's JS engine values, under every preset.
    js_base: engine::JsBase,
}

pub struct BrowserState {
    /// What is being typed into the address bar; `None` while it shows the site.
    pub draft: Option<String>,
    /// The tab's loaded URL, written by [`delegate`] on real navigations and
    /// by an unload ahead of its placeholder's.
    page_url: String,
    /// Where a load of ours is taking the tab, until its URL commits or the
    /// load ends.
    heading: Option<String>,
    /// What its page loaded with; `None` before its first page.
    loaded: Option<PageValues>,
    /// Set when a load starts, cleared on ready state complete. Not Servo's
    /// [`servo::LoadStatus`] verbatim — see [`delegate`] for why.
    loading: bool,
    /// Whether the page holds the Fullscreen API. Per tab, so switching tabs and
    /// closing one need no reset of their own.
    fullscreen: bool,
    /// What the tab shows over its page.
    mode: TabMode,
    /// The bookmark the tab runs as an app or a game, by id. Outlives
    /// navigation, and a tab the page opens inherits it.
    launched: Option<String>,
    /// The page URL reader view last acted on or looked at.
    reader_checked: String,
    /// The page the tab's placeholder stands for, while it shows one.
    unloaded: Option<Unloaded>,
}

/// What a tab shows over its page. One field, so the views exclude each other.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum TabMode {
    #[default]
    Page,
    /// The article swapped in for the page. Any main-frame load ends it, which
    /// is also how it is left.
    Reader,
    /// Game Mode: the page owns the input and the chrome hides. Outlives
    /// navigation, and a tab the page opens inherits it.
    Game,
}

impl BrowserState {
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// What the tab has loaded, as opposed to the `location` edit buffer.
    pub fn page_url(&self) -> &str {
        &self.page_url
    }

    /// The page the tab is on: the one its placeholder stands for, else what
    /// it has loaded.
    pub fn shown_url(&self) -> &str {
        self.unloaded
            .as_ref()
            .map_or(&self.page_url, |page| &page.url)
    }

    /// The site the tab is on: where a load of ours is taking it, else
    /// [`Self::shown_url`].
    pub fn site_url(&self) -> &str {
        self.heading.as_deref().unwrap_or_else(|| self.shown_url())
    }

    /// The page the tab's placeholder stands for, while it shows one.
    pub fn unloaded(&self) -> Option<&Unloaded> {
        self.unloaded.as_ref()
    }

    /// What the address bar shows: the draft being typed, else the site.
    pub fn address(&self) -> &str {
        self.draft.as_deref().unwrap_or_else(|| self.site_url())
    }

    /// The draft to type into, begun from the site when none is open.
    pub fn draft_mut(&mut self) -> &mut String {
        if self.draft.is_none() {
            self.draft = Some(self.site_url().to_string());
        }
        self.draft.get_or_insert_default()
    }

    /// For a tab whose webview was built already fetching a URL.
    fn loading() -> Self {
        Self {
            loading: true,
            ..Default::default()
        }
    }
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            draft: None,
            page_url: "".into(),
            heading: None,
            loaded: None,
            loading: false,
            fullscreen: false,
            mode: TabMode::Page,
            launched: None,
            reader_checked: String::new(),
            unloaded: None,
        }
    }
}

/// A space's stable id: its tabs keep it while spaces before them come and go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpaceId(u32);

/// The most spaces open at once.
pub const MAX_SPACES: usize = 9;

#[cfg(test)]
impl SpaceId {
    /// A space by a made-up id.
    pub fn of(id: u32) -> Self {
        Self(id)
    }
}

/// One open tab: its WebView plus the toolbar state (URL text, load status) for
/// that tab. All tabs share the single rendering context; only the active one is
/// shown (see [`AppBrowser::switch_to`]).
struct Tab {
    /// `None` while unloaded out of view (see [`Unloaded`]); the shown tab
    /// always has one.
    webview: Option<WebView>,
    state: BrowserState,
    /// The space it is in; a space's tabs sit side by side.
    space: SpaceId,
    /// Images allowed on this tab under the per-page cap. Cleared on top-level
    /// navigations; per tab so a background load can't spend the visible
    /// page's budget.
    page_images: RefCell<filter::content_filter::PageImages>,
    /// The page's icon, row-sized; dropped on top-level navigations, since
    /// Servo keeps the previous page's until the new one names its own.
    favicon: Option<Favicon>,
    /// When it was last shown or opened, as a count of both; `0` for neither.
    shown: Cell<u64>,
    /// Its page as last painted, for the tab grid.
    thumbnail: Option<Thumbnail>,
    /// Whether the rendering context holds a frame of it: painted since it was
    /// last shown.
    painted: Cell<bool>,
    /// Whether its webview was built fetching Home.
    opened_home: bool,
    /// The clean address last served in place of a tracked one; a server that
    /// redirects it back to a tracked address gets its way.
    cleaned: RefCell<Option<::url::Url>>,
}

impl Tab {
    /// A tab in `space` around `webview` in `state`, never shown yet.
    fn new(webview: Option<WebView>, state: BrowserState, space: SpaceId) -> Self {
        Self {
            webview,
            state,
            space,
            page_images: RefCell::default(),
            favicon: None,
            shown: Cell::new(0),
            thumbnail: None,
            painted: Cell::new(false),
            opened_home: false,
            cleaned: RefCell::default(),
        }
    }

    /// A tab in `space` around a webview that was built already fetching `url`.
    fn loading(webview: WebView, url: &str, space: SpaceId) -> Self {
        Self {
            opened_home: url == pages::home::HOME_URL,
            ..Self::new(Some(webview), BrowserState::loading(), space)
        }
    }

    /// A tab in `space` holding no page, which loads `page` when shown.
    fn unloaded(page: Unloaded, space: SpaceId) -> Self {
        let state = BrowserState {
            page_url: page.link(),
            unloaded: Some(page),
            ..BrowserState::default()
        };
        Self::new(None, state, space)
    }

    /// Its title: the page's, else its address, else "New tab".
    fn title(&self) -> String {
        if self.state.shown_url() == pages::home::HOME_URL {
            return pages::home::HOME_TITLE.to_string();
        }
        (self.webview.as_ref())
            .and_then(|webview| webview.page_title())
            .or_else(|| self.state.unloaded().map(|page| page.title.clone()))
            .filter(|t| !t.is_empty())
            .or_else(|| Some(self.state.shown_url().to_string()).filter(|l| !l.is_empty()))
            .unwrap_or_else(|| "New tab".to_string())
    }

    /// Whether it shows Home: loaded there, or opened at it with no
    /// URL committed yet.
    fn on_home(&self) -> bool {
        match self.state.page_url.as_str() {
            "" => self.opened_home,
            url => url == pages::home::HOME_URL,
        }
    }
}

/// Shared state behind the [`AppBrowser`] handle. Servo calls back into it as
/// the webviews' delegate — see [`delegate`] for that side.
struct AppBrowserInner {
    tabs: RefCell<Vec<Tab>>,
    /// Index of the shown tab in `tabs`.
    active: Cell<usize>,
    /// How many times a tab was shown or opened, which stamps the latest.
    shows: Cell<u64>,
    /// How many spaces were made, which numbers the next.
    spaces_made: Cell<u32>,
    event_sender: UserEventSender,
    servo: servo::Servo,
    rendering_ctx: Rc<dyn RenderingContext>,
    repaint_pending: Cell<bool>,
    /// URLs the active webview has actually navigated to since the last drain, for
    /// the history log. Sourced from `notify_url_changed` (a real navigation), *not*
    /// the address-bar text — so typing a URL doesn't pollute history.
    visited: FrameQueue<String>,
    /// Titles pages gave themselves since the last drain, with their URL.
    titled: FrameQueue<(String, String)>,
    /// Page icons that arrived since the last drain, with the URL of the page
    /// that named them.
    new_icons: FrameQueue<(String, Favicon)>,
    /// Download navigations denied by [`delegate`], drained once per frame.
    download_requests: FrameQueue<DownloadRequest>,
    /// Webviews whose page signalled a captured blob download (see
    /// [`blob_download`]), drained once per frame into `blob_downloads`.
    blob_pings: FrameQueue<WebView>,
    /// Files captured from pages, waiting for the main loop to save them.
    blob_downloads: FrameQueue<BlobDownload>,
    /// Lowercased URL path extensions treated as downloads (from `[downloads]`).
    download_exts: Vec<String>,
    /// Network-level ad blocking, consulted for every resource load.
    adblock: Adblock,
    /// `[privacy] clean_links`: whether documents load without their tracking
    /// parameters (see [`filter::link_cleaning`]).
    clean_links: Cell<bool>,
    /// Lightweight-mode content filter (block images/media/fonts), consulted for
    /// every resource load. A `Cell` so a settings save can swap in new flags live.
    content_filter: Cell<ContentFilter>,
    /// Clickable-element rects reported by the page for hint mode (see
    /// [`AppBrowser::collect_hints`]), drained once by the main loop.
    hint_rects: RefCell<Option<Vec<crate::overlay::hints::Hint>>>,
    /// The [`game::scaling`] mode in force, so each change is applied once.
    game_scaling: Cell<crate::config::Scaling>,
    /// Its user script while a mode is on, kept so it can be detached again.
    game_scaling_script: RefCell<Option<Rc<servo::UserScript>>>,
    /// The scaled game's last reported geometry (see [`AppBrowser::game_geometry`]).
    game_geometry: Cell<Option<game::scaling::GameGeometry>>,
    /// When the page was last asked for it.
    game_geometry_asked: Cell<Option<std::time::Instant>>,
    /// The [`game::textures`] user script while a limit is on.
    game_textures_script: RefCell<Option<Rc<servo::UserScript>>>,
    /// The [`game::patches`] user scripts while they are on.
    game_patch_scripts: RefCell<Vec<Rc<servo::UserScript>>>,
    /// The live IME request, present while an editable element on the page
    /// holds focus (see [`delegate`]). Plain-key keyboard shortcuts are
    /// suppressed while it's set so they can't hijack typing.
    ime_control: Cell<Option<servo::EmbedderControlId>>,
    /// Whether that request may raise a keyboard: false for a field focused
    /// before the user interacted with the page (autofocus).
    ime_allows_keyboard: Cell<bool>,
    /// Select pickers and JS dialogs the page opened (see [`delegate`]),
    /// drained once per frame by the main loop into the prompt overlay.
    embedder_controls: FrameQueue<servo::EmbedderControl>,
    /// Controls Servo retracted before they were answered, drained alongside
    /// `embedder_controls` so the overlay drops them.
    dismissed_controls: FrameQueue<servo::EmbedderControlId>,
    /// Injects the download-capture shim (see [`blob_download`]) into every
    /// document before its own scripts run; attached to each webview at build.
    user_content: Rc<servo::UserContentManager>,
    /// `[browser] page_zoom`: applied to every new tab and the `zoom_reset`
    /// target (also hides the toolbar zoom chip when a tab is back at it).
    default_zoom: f32,
    /// Device pixel ratio in force — the UI scale, so a CSS pixel and a chrome
    /// point are the same size. A `Cell`: the scale follows the window.
    hidpi: Cell<f32>,
    /// `[performance] loaded_tabs` (`0` unlimited); a `Cell` so a settings save
    /// can change it live.
    loaded_tabs: Cell<usize>,
    /// `[browser] page_theme`. Behind a `Cell` so a settings save can retheme
    /// the open tabs and still be inherited by tabs opened later.
    page_theme: Cell<PageTheme>,
    /// The User-Agent in force, to skip a save that leaves it unchanged.
    user_agent: RefCell<String>,
    /// The `[browser] page_font_size` set in the engine prefs.
    font_size: Cell<u32>,
    /// The JS preset set in the engine prefs, by id and as resolved.
    js_applied: RefCell<Option<(String, JsPreset)>>,
    /// `[interface] page_icons`: whether tabs keep their page's icon.
    page_icons: Cell<bool>,
    /// Whether tabs keep a picture of their page, which the tab grid shows.
    thumbnails: Cell<bool>,
    /// The page theme's stylesheets, attached to `user_content` while the theme
    /// asks for them. Kept so they can be detached again.
    theme_sheets: page_theme::ThemeSheets,
    /// Pads the page has been told about, by the slot it sees them under. Held
    /// here rather than in the event handler because every fresh document has to
    /// be told again: a `Connected` only reaches the document that is loaded.
    pads: RefCell<PadSlots>,
    /// `[controls] haptics`: whether a page may rumble the pad. Gates the requests
    /// and what a `Connected` advertises.
    haptics: Cell<bool>,
    /// Rumble requests from pages, queued by the delegate for the main loop to
    /// play on the SDL controllers it does not own. Drained every pass.
    haptic_requests: FrameQueue<servo::GamepadHapticEffectRequest>,
    /// The panel and the window on it, for the page's `screen` and `outerWidth`.
    /// Servo answers those with zeroes unless the delegate supplies them.
    screen: Cell<servo::ScreenGeometry>,
    /// Latest memory report from Servo (see [`AppBrowser::request_memory_report`]).
    /// `Arc<Mutex>` because the report arrives on an IPC router thread, not the
    /// main loop. Drained by [`AppBrowser::take_memory_report`].
    mem_report: Arc<Mutex<Option<MemoryReportResult>>>,
    /// Shared with every webview, so page fields and the chrome copy to one place.
    clipboard: Rc<Clipboard>,
    /// A folder served under its own origin.
    local_site: Option<LocalServer>,
    /// In a kiosk session, the hosts that served a document, frames included:
    /// the only ones a page may navigate to.
    kiosk_hosts: RefCell<Option<HashSet<String>>>,
}

impl AppBrowserInner {
    pub fn new(
        servo: servo::Servo,
        rendering_ctx: Rc<dyn RenderingContext>,
        event_sender: UserEventSender,
        adblock: Adblock,
        clipboard: Clipboard,
        local_site: Option<LocalSite>,
        config: &AppConfig,
    ) -> Self {
        let browser = &config.browser;
        let download_exts = config.downloads.extensions.clone();
        let content_filter = ContentFilter::from_config(&config.data_saving);
        let haptics = config.controls.haptics;
        // Sanitize the configured zoom: Servo clamps it to [0.1, 10.0] anyway,
        // and a zero/negative/NaN default would make every tab unusable.
        let zoom = browser.page_zoom;
        let default_zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom.clamp(0.1, 10.0)
        } else {
            1.0
        };
        // The download-capture shim must wrap URL.createObjectURL before any page
        // script runs, so it is a user script and not an evaluate after load.
        let user_content = Rc::new(servo::UserContentManager::new(&servo));
        user_content.add_script(Rc::new(servo::UserScript::new(
            blob_download::capture_js().to_string(),
            None,
        )));
        user_content.add_script(Rc::new(servo::UserScript::new(
            WEBAUDIO_COMPAT_JS.to_string(),
            None,
        )));
        user_content.add_script(Rc::new(servo::UserScript::new(
            IDB_INDEX_COMPAT_JS.to_string(),
            None,
        )));
        user_content.add_script(Rc::new(servo::UserScript::new(
            WASM_STREAMING_COMPAT_JS.to_string(),
            None,
        )));
        user_content.add_script(Rc::new(servo::UserScript::new(
            GAMEPAD_COMPAT_JS.to_string(),
            None,
        )));
        user_content.add_script(Rc::new(servo::UserScript::new(
            FOCUS_IN_VIEW_JS.to_string(),
            None,
        )));
        let patch_scripts = match config.game_mode.patches {
            true => game::patches::scripts(),
            false => vec![],
        };
        for script in &patch_scripts {
            user_content.add_script(script.clone());
        }
        let theme_sheets = page_theme::ThemeSheets::new();
        theme_sheets.attach(&user_content, browser.page_theme);
        Self {
            tabs: RefCell::new(vec![]),
            active: Cell::new(0),
            shows: Cell::new(0),
            spaces_made: Cell::new(0),
            servo,
            rendering_ctx,
            repaint_pending: Cell::new(false),
            // History entries only matter once a pass happens anyway.
            visited: FrameQueue::silent(event_sender.clone()),
            titled: FrameQueue::silent(event_sender.clone()),
            new_icons: FrameQueue::silent(event_sender.clone()),
            download_requests: FrameQueue::new(UserEvent::DownloadUpdate, event_sender.clone()),
            blob_pings: FrameQueue::new(UserEvent::DownloadUpdate, event_sender.clone()),
            blob_downloads: FrameQueue::new(UserEvent::DownloadUpdate, event_sender.clone()),
            download_exts: download_exts
                .into_iter()
                .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                .collect(),
            adblock,
            clean_links: Cell::new(config.privacy.clean_links),
            content_filter: Cell::new(content_filter),
            hint_rects: RefCell::new(None),
            game_scaling: Cell::new(crate::config::Scaling::None),
            game_scaling_script: RefCell::new(None),
            game_geometry: Cell::new(None),
            game_geometry_asked: Cell::new(None),
            game_textures_script: RefCell::new(None),
            game_patch_scripts: RefCell::new(patch_scripts),
            ime_control: Cell::new(None),
            ime_allows_keyboard: Cell::new(false),
            embedder_controls: FrameQueue::new(UserEvent::ControlPending, event_sender.clone()),
            dismissed_controls: FrameQueue::new(UserEvent::ControlPending, event_sender.clone()),
            user_content,
            default_zoom,
            hidpi: Cell::new(crate::config::device_scale().unwrap_or(1.0)),
            loaded_tabs: Cell::new(memory::tab_cap(config) as usize),
            page_theme: Cell::new(browser.page_theme),
            user_agent: RefCell::new(effective_user_agent(browser)),
            font_size: Cell::new(browser.page_font_size),
            js_applied: RefCell::new(None),
            page_icons: Cell::new(config.interface.page_icons.shown()),
            thumbnails: Cell::new(config.interface.tab_layout == TabLayout::Grid),
            theme_sheets,
            pads: RefCell::new(PadSlots::default()),
            haptics: Cell::new(haptics),
            haptic_requests: FrameQueue::new(UserEvent::HapticPending, event_sender.clone()),
            screen: Cell::new(servo::ScreenGeometry::default()),
            mem_report: Arc::new(Mutex::new(None)),
            clipboard: Rc::new(clipboard),
            local_site: local_site.map(|site| LocalServer::new(site, event_sender.clone())),
            kiosk_hosts: RefCell::new(None),
            event_sender,
        }
    }

    /// Move the engine from page theme `old` to `new`: its stylesheets and the
    /// color shown before a page paints. Returns whether the stylesheets changed.
    fn retheme(&self, old: PageTheme, new: PageTheme) -> bool {
        self.servo.set_preference(
            "shell_background_color_rgba",
            engine::shell_background(new).into(),
        );
        self.theme_sheets.swap(&self.user_content, old, new)
    }

    /// Finish `builder` with the setup every webview gets, however it is
    /// created — the popup path once drifted and lost the shim and the theme.
    fn build_webview(
        &self,
        builder: servo::WebViewBuilder,
        delegate: Rc<dyn servo::WebViewDelegate>,
        gamepad: Rc<dyn servo::GamepadDelegate>,
    ) -> WebView {
        let webview = builder
            .hidpi_scale_factor(euclid::Scale::new(self.hidpi.get()))
            .delegate(delegate)
            .gamepad_delegate(gamepad)
            .clipboard_delegate(self.clipboard.clone())
            .user_content_manager(self.user_content.clone())
            .build();
        if self.default_zoom != 1.0 {
            webview.set_page_zoom(self.default_zoom);
        }
        webview.notify_theme_change(engine::theme(self.page_theme.get()));
        // Servo builds a webview shown and focused, and every shown webview on the shared
        // context is composited, in map order: a tab stays hidden and unfocused until shown.
        webview.hide();
        webview.set_focused(false);
        webview
    }

    /// Adopt `tab` as the new shown tab: hide the current one first (all tabs
    /// share one rendering context, so only one may be shown at a time).
    /// The id of the JS preset set in the engine prefs.
    fn js_preset_id(&self) -> String {
        self.js_applied
            .borrow()
            .as_ref()
            .map_or_else(String::new, |(id, _)| id.clone())
    }

    /// The values a page loaded now would take.
    fn in_force(&self) -> PageValues {
        PageValues {
            js_preset: self.js_preset_id(),
            font_size: self.font_size.get(),
            theme: self.page_theme.get(),
            user_agent: self.user_agent.borrow().clone(),
            adblock: self.adblock.enabled(),
        }
    }

    /// Show `tab`, put at the end of its space.
    fn adopt_tab(&self, tab: Tab) {
        self.capture_active();
        self.hide_active();
        let webview = tab.webview.as_ref().expect("a tab is adopted built");
        webview.show();
        webview.set_focused(true);
        let mut tabs = self.tabs.borrow_mut();
        let spaces: Vec<SpaceId> = tabs.iter().map(|tab| tab.space).collect();
        let at = tab_order::insert_at(&spaces, &tab.space);
        tabs.insert(at, tab);
        self.activate(&tabs, at);
        drop(tabs);
        self.repaint_pending.set(true);
    }

    /// Make the tab at `index` of `tabs` the shown one, and the latest shown.
    fn activate(&self, tabs: &[Tab], index: usize) {
        let changed = self.active.replace(index) != index;
        let Some(tab) = tabs.get(index) else {
            return;
        };
        self.stamp(tab);
        if changed {
            tab.painted.set(false);
        }
    }

    /// A space of its own, for tabs to join.
    fn new_space(&self) -> SpaceId {
        let made = self.spaces_made.get();
        self.spaces_made.set(made + 1);
        SpaceId(made)
    }

    /// A new space past the last of `spaces`, or the last once [`MAX_SPACES`]
    /// are open.
    fn space_past_last(&self, spaces: &[SpaceId]) -> SpaceId {
        match (tab_order::space_count(spaces) < MAX_SPACES, spaces.last()) {
            (false, Some(&last)) => last,
            _ => self.new_space(),
        }
    }

    /// The shown tab's space, or a new one with no tab open.
    fn current_space(&self) -> SpaceId {
        let tabs = self.tabs.borrow();
        match tabs.get(self.active.get()) {
            Some(tab) => tab.space,
            None => {
                drop(tabs);
                self.new_space()
            }
        }
    }

    /// The space of each tab, in their order.
    fn spaces(&self) -> Vec<SpaceId> {
        self.tabs.borrow().iter().map(|tab| tab.space).collect()
    }

    /// Mark `tab` as the latest shown or opened.
    fn stamp(&self, tab: &Tab) {
        let stamp = self.shows.get() + 1;
        self.shows.set(stamp);
        tab.shown.set(stamp);
    }

    /// Keep the shown tab's frame as its thumbnail, while thumbnails are on and
    /// the rendering context holds its frame; Home keeps none, and a placeholder
    /// keeps its page's.
    fn capture_active(&self) {
        if !self.thumbnails.get() {
            return;
        }
        let index = self.active.get();
        let (painted, home) = match self.tabs.borrow().get(index) {
            Some(tab) if tab.state.unloaded.is_some() => return,
            Some(tab) => (
                tab.painted.get(),
                tab.state.page_url == pages::home::HOME_URL,
            ),
            None => return,
        };
        let thumbnail = match (painted, home) {
            (_, true) => None,
            (false, false) => return,
            (true, false) => {
                let size = self.rendering_ctx.size();
                let full = euclid::Size2D::new(size.width as i32, size.height as i32);
                let frame = self
                    .rendering_ctx
                    .read_to_image(DeviceIntRect::from_size(full));
                let Some(thumbnail) = frame.as_ref().and_then(Thumbnail::from_frame) else {
                    return;
                };
                Some(thumbnail)
            }
        };
        if let Some(tab) = self.tabs.borrow_mut().get_mut(index) {
            tab.thumbnail = thumbnail;
        }
    }

    /// The currently shown tab's webview, if any.
    fn active_webview(&self) -> Option<WebView> {
        self.tabs
            .borrow()
            .get(self.active.get())
            .and_then(|t| t.webview.clone())
    }

    /// Index of the tab owning `id`, if any.
    fn tab_index(&self, id: servo::WebViewId) -> Option<usize> {
        let owns = |t: &Tab| t.webview.as_ref().is_some_and(|w| w.id() == id);
        self.tabs.borrow().iter().position(owns)
    }
}

impl AppBrowser {
    pub fn new(
        rendering_ctx: Rc<dyn RenderingContext>,
        event_sender: UserEventSender,
        clipboard: Clipboard,
        local_site: Option<LocalSite>,
        webgl_texture_units: Option<u32>,
        config: &AppConfig,
    ) -> Result<Self, String> {
        // Servo renders into an FBO in SDL2's shared GL context
        // (see `SdlRenderingContext`); egui composites that FBO's texture.
        let prefs = engine::build_preferences(&config.browser, &config.performance);
        let js_base = engine::JsBase::of(&prefs);
        let servo = servo::ServoBuilder::default()
            .opts(engine::build_opts(&config.browser))
            .preferences(prefs)
            .event_loop_waker(event_sender.clone_box())
            .build();
        engine::set_experimental_prefs(&servo, &config.experimental);
        let inner = AppBrowserInner::new(
            servo,
            rendering_ctx,
            event_sender.clone(),
            Adblock::new(&config.adblock),
            clipboard,
            local_site,
            config,
        );
        if let Some(units) = webgl_texture_units {
            let js = WEBGL_TEXTURE_UNITS_JS.replace("WEBGL_TEXTURE_UNITS", &units.to_string());
            inner
                .user_content
                .add_script(Rc::new(servo::UserScript::new(js, None)));
        }

        let browser = Self {
            inner: Rc::new(inner),
            js_base,
        };
        browser.set_js_preset(config);
        Ok(browser)
    }

    #[inline]
    pub fn is_animating(&self) -> bool {
        self.inner
            .active_webview()
            .map(|tab| tab.animating())
            .unwrap_or(false)
    }

    /// Whether the active page asks for the pointing hand where it was last
    /// pointed at, as over a link.
    pub fn points_at_link(&self) -> bool {
        self.inner.active_webview().is_some_and(|tab| {
            matches!(
                tab.cursor(),
                servo::Cursor::Named(servo::NamedCursor::Pointer)
            )
        })
    }

    /// The clipboard the pages share, for the chrome's own fields.
    pub fn clipboard(&self) -> &Clipboard {
        &self.inner.clipboard
    }

    /// What the active tab shows over its page.
    /// The active tab's mode; a page's before the first tab opens.
    pub fn mode(&self) -> TabMode {
        let tabs = self.inner.tabs.borrow();
        tabs.get(self.inner.active.get())
            .map_or(TabMode::Page, |tab| tab.state.mode)
    }

    pub fn set_mode(&self, mode: TabMode) {
        let active = self.inner.active.get();
        if let Some(tab) = self.inner.tabs.borrow_mut().get_mut(active) {
            tab.state.mode = mode;
        }
    }

    /// The bookmark the active tab runs, by id.
    pub fn launched(&self) -> Option<String> {
        self.state().launched.clone()
    }

    /// Hold the session to its first page: no new tabs or downloads, no
    /// navigation off the hosts that page loaded, no browser commands but
    /// leaving fullscreen. Call before the first tab opens.
    pub fn set_kiosk(&self) {
        *self.inner.kiosk_hosts.borrow_mut() = Some(HashSet::new());
    }

    pub fn set_launched(&self, id: Option<String>) {
        let active = self.inner.active.get();
        if let Some(tab) = self.inner.tabs.borrow_mut().get_mut(active) {
            tab.state.launched = id;
        }
    }

    /// Whether the active tab's page is due a look for reader view: loaded,
    /// shown as the page, and not looked at yet.
    pub fn reader_due(&self) -> bool {
        let state = self.state();
        !state.loading && state.mode == TabMode::Page && state.reader_checked != state.page_url
    }

    #[inline]
    pub fn in_game_mode(&self) -> bool {
        self.mode() == TabMode::Game
    }

    /// Whether the active tab's page holds fullscreen, which hides the chrome.
    #[inline]
    pub fn is_fullscreen(&self) -> bool {
        let tabs = self.inner.tabs.borrow();
        tabs.get(self.inner.active.get())
            .is_some_and(|t| t.state.fullscreen)
    }

    /// Whether the active tab is showing Home (see [`pages::home`]).
    /// The router uses this to steer the D-pad as focus navigation on that page.
    #[inline]
    pub fn on_home_page(&self) -> bool {
        let tabs = self.inner.tabs.borrow();
        tabs.get(self.inner.active.get()).is_some_and(Tab::on_home)
    }

    /// Whether the shown tab has pages to go back to and forward to.
    pub fn history_steps(&self) -> (bool, bool) {
        self.inner
            .active_webview()
            .map_or((false, false), |w| (w.can_go_back(), w.can_go_forward()))
    }

    /// The page the shown tab's placeholder stands for, while it shows one.
    pub fn unloaded(&self) -> Option<Unloaded> {
        self.state().unloaded().cloned()
    }

    /// The active tab's toolbar state (address bar text + load status). Panics if
    /// there are no tabs — there is always at least one once the app is running.
    #[inline]
    pub fn get_state_mut(&self) -> RefMut<'_, BrowserState> {
        let active = self.inner.active.get();
        RefMut::map(self.inner.tabs.borrow_mut(), move |tabs| {
            &mut tabs[active].state
        })
    }

    /// The same, read-only — so a read site cannot pass for a write.
    pub fn state(&self) -> Ref<'_, BrowserState> {
        let active = self.inner.active.get();
        Ref::map(self.inner.tabs.borrow(), move |tabs| &tabs[active].state)
    }

    /// Adopt an edited config's live-tunable knobs, mirroring what [`Self::new`]
    /// read at construction — one list, so a new knob cannot land in only one.
    pub fn apply_config(&self, config: &AppConfig) {
        self.set_haptics(config.controls.haptics);
        self.inner.adblock.set_config(&config.adblock);
        self.inner.clean_links.set(config.privacy.clean_links);
        // Lightweight-mode block flags take effect on the next subresource
        // load, no restart needed (unlike the engine-thread counts).
        self.set_content_filter(ContentFilter::from_config(&config.data_saving));
        // Experimental features apply live too — effective on the next page load.
        self.set_experimental_prefs(&config.experimental);
        self.set_page_theme(config.browser.page_theme);
        self.take_user_agent(&config.browser);
        self.set_page_font_size(config.browser.page_font_size);
        self.set_js_preset(config);
        self.set_loaded_tabs(memory::tab_cap(config));
        self.set_page_icons(config.interface.page_icons.shown());
        self.set_thumbnails(config.interface.tab_layout == TabLayout::Grid);
    }

    /// Whether any tab is fetching, not just the shown one — a background tab's
    /// load competes for the same cores.
    pub fn any_loading(&self) -> bool {
        self.inner
            .tabs
            .borrow()
            .iter()
            .any(|t| t.state.is_loading())
    }

    /// Take and clear the URLs navigated to since the last call, for the history
    /// log. Drained once per frame by the main loop.
    #[inline]
    pub fn take_visited(&self) -> Vec<String> {
        self.inner.visited.take()
    }

    /// Take and clear the `(url, title)` pairs of pages that named themselves
    /// since the last call, for the history log.
    pub fn take_titles(&self) -> Vec<(String, String)> {
        self.inner.titled.take()
    }

    /// Take and clear the page icons that arrived since the last call, each
    /// with the URL of its page.
    #[inline]
    pub fn take_new_icons(&self) -> Vec<(String, Favicon)> {
        self.inner.new_icons.take()
    }

    /// Fetch `url` as a download, as a navigation to a file is; `false` when
    /// it won't parse.
    pub fn download(&self, url: &str) -> bool {
        let Ok(url) = ::url::Url::parse(url) else {
            return false;
        };
        self.inner.queue_download(&url, None);
        true
    }

    /// Take and clear the download navigations denied since the last call, each
    /// with the browser's cookies for its URL.
    pub fn take_download_requests(&self) -> Vec<DownloadRequest> {
        let mut requests = self.inner.download_requests.take();
        for request in &mut requests {
            request.cookie = self.inner.cookie_header(&request.url);
        }
        requests
    }

    /// Ask Servo for a memory report, delivered asynchronously on an IPC router
    /// thread: the callback stashes it and wakes the loop. It walks every
    /// reporter, so the loop throttles the requests.
    pub fn request_memory_report(&self) {
        let slot = self.inner.mem_report.clone();
        let waker = self.inner.event_sender.clone();
        let callback = GenericCallback::new(move |result| {
            if let Ok(report) = result {
                if let Ok(mut guard) = slot.lock() {
                    *guard = Some(report);
                }
                // Wake the (possibly idle-blocked) loop so it renders the report.
                waker.send(UserEvent::BrowserWakeup);
            }
        })
        .expect("create memory-report callback");
        self.inner.servo.create_memory_report(callback);
    }

    /// Take the most recent memory report, if one has arrived since the last call.
    #[inline]
    pub fn take_memory_report(&self) -> Option<MemoryReportResult> {
        self.inner.mem_report.lock().ok().and_then(|mut g| g.take())
    }

    /// Replace the lightweight-mode content filter (a settings save), so new
    /// `block_*` flags apply without a restart. Only subsequent loads see it.
    #[inline]
    pub fn set_content_filter(&self, filter: ContentFilter) {
        self.inner.content_filter.set(filter);
    }

    /// Re-apply the experimental prefs live (settings overlay). Like
    /// [`Self::set_content_filter`], effective on the next page load.
    #[inline]
    pub fn set_experimental_prefs(&self, exp: &ExperimentalConfig) {
        engine::set_experimental_prefs(&self.inner.servo, exp);
    }

    /// Theme the pages loaded from now on; a loaded page keeps its theme until
    /// it reloads.
    pub fn set_page_theme(&self, theme: PageTheme) {
        let old = self.inner.page_theme.replace(theme);
        if old != theme {
            self.inner.retheme(old, theme);
        }
    }

    /// Take a site's user agent, page theme and font size for later loads,
    /// reloading nothing but, when `reload`, the shown tab if its page would now
    /// differ.
    pub fn adopt_site(&self, config: &AppConfig, reload: bool) {
        let theme = config.browser.page_theme;
        let old_theme = self.inner.page_theme.replace(theme);
        let mut stale = false;
        if old_theme != theme {
            stale |= self.inner.retheme(old_theme, theme);
            if let Some(webview) = self.inner.active_webview() {
                webview.notify_theme_change(engine::theme(theme));
            }
        }
        stale |= self.take_user_agent(&config.browser);
        self.set_page_font_size(config.browser.page_font_size);
        stale |= self.stale_page_values().contains(&PageValue::FontSize);
        if reload
            && stale
            && let Some(webview) = self.inner.active_webview()
        {
            self.mark_loading();
            webview.reload();
        }
    }

    /// Run `config`'s JS preset in the pages opened from now on.
    fn set_js_preset(&self, config: &AppConfig) {
        let id = &config.performance.js_preset;
        let next = (id.clone(), js_preset::get(&config.js_presets, id));
        if self.inner.js_applied.borrow().as_ref() == Some(&next) {
            return;
        }
        for (name, value) in engine::js_pref_values(self.js_base, &next.1) {
            self.inner.servo.set_preference(name, value);
        }
        log::info!("js preset: {id}");
        self.inner.js_applied.replace(Some(next));
    }

    /// Set the text size pages loaded from now on take.
    fn set_page_font_size(&self, size: u32) {
        if self.inner.font_size.replace(size) == size {
            return;
        }
        for (pref, px) in engine::font_size_pref_values(size) {
            self.inner
                .servo
                .set_preference(pref, servo::PrefValue::UInt(px));
        }
    }

    /// What the shown tab's page loaded with; `None` before its first page.
    pub fn page_values(&self) -> Option<PageValues> {
        self.state().loaded.clone()
    }

    /// The settings the shown tab's page loaded with another value of than the
    /// one in force.
    /// None before the first tab: a site's settings are adopted ahead of it.
    pub fn stale_page_values(&self) -> Vec<PageValue> {
        let tabs = self.inner.tabs.borrow();
        tabs.get(self.inner.active.get())
            .and_then(|tab| tab.state.loaded.as_ref())
            .map_or_else(Vec::new, |page| page.stale(&self.inner.in_force()))
    }

    /// Set the shown tab's page zoom.
    pub fn set_active_zoom(&self, zoom: f32) {
        if let Some(webview) = self.inner.active_webview() {
            webview.set_page_zoom(zoom);
        }
    }

    /// Make `config`'s User-Agent the one later requests send; returns whether
    /// it changed.
    fn take_user_agent(&self, config: &BrowserConfig) -> bool {
        let ua = effective_user_agent(config);
        if *self.inner.user_agent.borrow() == ua {
            return false;
        }
        self.inner
            .servo
            .set_preference("user_agent", servo::PrefValue::Str(ua.clone()));
        self.inner.user_agent.replace(ua);
        // A reload would otherwise get back the page served to the old one.
        self.inner.servo.network_manager().clear_cache();
        true
    }

    /// Take the select pickers / JS dialogs the pages opened since the last
    /// call, for the modal prompt overlay. Drained once per frame.
    #[inline]
    pub fn take_embedder_controls(&self) -> Vec<servo::EmbedderControl> {
        self.inner.embedder_controls.take()
    }

    /// Take the ids of controls Servo retracted since the last call, so the
    /// prompt overlay drops them. Drained once per frame.
    #[inline]
    pub fn take_dismissed_controls(&self) -> Vec<servo::EmbedderControlId> {
        self.inner.dismissed_controls.take()
    }

    /// Whether an editable element on the page currently holds focus (guards
    /// plain-key keyboard shortcuts against hijacking typed input).
    #[inline]
    pub fn text_input_focused(&self) -> bool {
        self.inner.ime_control.get().is_some()
    }

    /// Whether the focused editable element may raise an on-screen keyboard.
    #[inline]
    pub fn text_input_wants_keyboard(&self) -> bool {
        self.text_input_focused() && self.inner.ime_allows_keyboard.get()
    }

    /// Clear every site's cookies and web storage, and the HTTP cache. The
    /// on-disk copies follow at exit, when Servo writes the emptied jars.
    pub fn clear_site_data(&self) {
        let manager = self.inner.servo.site_data_manager();
        let storage = servo::StorageType::Local | servo::StorageType::Session;
        // No wholesale web-storage clear exists, so list the sites and name them.
        let sites: Vec<String> = manager
            .site_data(storage)
            .iter()
            .map(servo::SiteData::name)
            .collect();
        let names: Vec<&str> = sites.iter().map(String::as_str).collect();
        manager.clear_site_data(&names, storage);
        manager.clear_cookies(None);
        self.inner.servo.network_manager().clear_cache();
        log::info!("cleared cookies, cache, storage of {} sites", sites.len());
    }

    /// Queue a write of the cookies, HSTS list and HTTP auth cache to disk. A
    /// no-op with `persist_site_data` off.
    pub fn persist_site_data(&self) {
        self.inner.servo.site_data_manager().persist();
    }

    /// Move the memory HTTP cache into the disk cache and wait until it is written.
    /// Leaves the memory cache empty; does nothing without a disk cache.
    pub fn store_http_cache(&self) {
        self.inner
            .servo
            .network_manager()
            .store_http_cache_to_disk();
    }

    /// Shut Servo down cleanly: drop every webview, then the `Servo` handle —
    /// its `Drop` spins the exit pass in which the net/storage threads write the
    /// persisted site data. Skipping it (a bare `process::exit`) loses logins.
    pub fn shutdown(self) {
        // The disk cache otherwise keeps only what the memory cache evicted.
        self.store_http_cache();
        // Dropping the webviews releases their delegate handles, making `self`
        // the last owner of the inner state — dropping it drops the `Servo`.
        self.inner.tabs.borrow_mut().clear();
    }
}
