//! The egui layer: [`AppUi`] holds the gamepad cursor and the overlay state and
//! lays the chrome out over the page; the widgets live in the submodules. egui
//! itself belongs to [`crate::platform::window::AppWindow`].

mod brand;
mod chrome;
mod clear_row;
mod confirm;
mod cursor;
mod download_chip;
mod drawer;
mod favicon;
mod game;
mod hints;
mod home;
mod hub;
mod intro;
mod keys;
mod labels;
mod list_rows;
mod mark;
mod memory;
mod modal;
mod osk;
mod overlays;
mod panel;
mod prompt;
mod scale;
mod search_picker;
mod settings;
mod space_bar;
mod svg;
mod tab_thumbs;
pub mod theme;
mod toast;
mod toolbar;
mod unloaded;
mod update_notice;

pub use self::brand::splash::add_splash;
pub use self::game::mode::game_mode_hint;
pub use self::home::TAG_ICON;
pub use self::labels::bookmark_label;
pub use self::overlays::Focus;
pub use self::toast::{NOTICE, Toast};

use crate::{
    app::command::AppCommand,
    browser::{AppBrowser, Favicon, effective_user_agent},
    config::{
        AppConfig, Brand, FaceLabels, HomeConfig, HomeSearch, InterfaceConfig, LinkHintsConfig,
        MemoryUse, PadLayout, SpaceStyle, TabLayout, ToolbarPosition,
    },
    data::bookmarks::{self, Filter, Launch},
    data::session::TabInfo,
    overlay::confirm::Confirm,
    overlay::drawer::{Drawer, Drawers},
    overlay::game::input_maps::InputMaps,
    overlay::game::map_edit::MapEdit,
    overlay::grid::FieldAt,
    overlay::hints::Hints,
    overlay::home::Home,
    overlay::hub::{Hub, Screen, Section},
    overlay::intro::Intro,
    overlay::osk::Osk,
    overlay::prompt::Prompt,
    overlay::settings::Settings,
    overlay::unloaded::UnloadedCard,
    overlay::update_notice::UpdateNotice,
    platform::window::AppWindow,
    update::Updater,
};
use egui_sdl2::egui;
use std::time::{Duration, Instant};

/// How often a fading toast is redrawn.
const FADE_FRAME: Duration = Duration::from_millis(33);

/// The wait before the next frame of an overlay that has `left` to live and
/// fades through its last `fade`: until the fade starts, then [`FADE_FRAME`].
fn fade_wake(left: Duration, fade: Duration) -> Duration {
    match left.checked_sub(fade) {
        Some(until_fade) if !until_fade.is_zero() => until_fade,
        _ => FADE_FRAME.min(left),
    }
}

/// Pick the theme and its color scheme before any context is styled with them;
/// returns the problems with the theme's files.
pub fn set_theme(interface: &InterfaceConfig) -> Vec<String> {
    let (theme, scheme) = (&interface.theme, &interface.color_scheme);
    theme::set(theme, scheme, theme_overrides(interface)).problems
}

/// The `[interface]` choices that win over the theme's style.
fn theme_overrides(interface: &InterfaceConfig) -> theme::Overrides {
    theme::Overrides {
        corners: interface.corners.share(),
        selection: interface.selection.style(),
        cursor: interface.cursor.style(),
        drawer_opacity: interface.drawer_opacity.share(),
        page_icons: interface.page_icons.style(),
    }
}

/// Style a freshly built [`egui::Context`]: the accent theme plus a launcher's
/// pinned zoom. The fit to the panel needs a frame's measurements and arrives
/// with `sync_scale` (see [`scale`]).
pub fn init_egui_ctx(ctx: &egui::Context) {
    theme::apply(ctx);
    // Ctrl+=/- belong to the page zoom; egui's own would scale the chrome for a
    // frame until the configured scale is pushed back.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    if let Some(scale) = crate::config::device_scale() {
        ctx.set_zoom_factor(scale);
    }
}

/// The field the OSK types into, so its renderer can park egui's caret — egui
/// keys the caret by widget id and won't follow an external edit. `None` where
/// there is no egui caret (the page, a settings row).
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum OskField {
    None,
    AddressBar,
    Prompt,
    Home,
    /// A list row being typed; it paints the caret itself.
    Row,
}

/// The egui ids of the chrome's text fields — spelled once, because the
/// widget that creates one and the focus query that asks about it must agree.
pub(super) mod ids {
    pub const LOCATION: &str = "location";
    pub const HOME_SEARCH: &str = "home_search";
}

/// Drop egui's keyboard focus, so Enter reaches only the overlay's selected row.
fn drop_egui_focus(ctx: &egui::Context) {
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

/// Drop egui's keyboard focus unless a text field holds it; returns whether
/// any was dropped.
fn drop_focus_off_fields(ctx: &egui::Context) -> bool {
    let off_field = ctx.memory(|m| m.focused().is_some()) && !ctx.text_edit_focused();
    if off_field {
        drop_egui_focus(ctx);
    }
    off_field
}

/// The OSK's selection anchor and caret, as char indices; equal when nothing is
/// selected.
pub(super) type OskCaret = (usize, usize);

/// Park egui's selection at `(anchor, caret)` (clamped to `char_count`) in an
/// externally-edited single-line `TextEdit`, so it tracks the OSK's (see
/// [`OskField`]). Call *before* the field renders so it lands this frame.
pub(super) fn park_caret(
    ctx: &egui::Context,
    id: egui::Id,
    (anchor, caret): OskCaret,
    char_count: usize,
) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let at = |pos: usize| egui::text::CCursor::new(pos.min(char_count));
    let range = egui::text::CCursorRange::two(at(anchor), at(caret));
    state.cursor.set_char_range(Some(range));
    egui::TextEdit::store_state(ctx, id, state);
}

/// Select a `TextEdit`'s whole text, the way a desktop browser's address bar does
/// on focus — otherwise typing appends to the URL already there.
pub(super) fn select_all(ctx: &egui::Context, id: egui::Id, char_count: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let range = egui::text::CCursorRange::two(
        egui::text::CCursor::new(0),
        egui::text::CCursor::new(char_count),
    );
    state.cursor.set_char_range(Some(range));
    egui::TextEdit::store_state(ctx, id, state);
}

/// Toolbar layout decided before the egui closure ([`AppUi::toolbar_layout`]):
/// these reads borrow all of `self`, which can't overlap `egui.run`.
struct ToolbarLayout {
    position: ToolbarPosition,
    /// Whether the bar is shown this frame (auto-hide forces it while typing).
    shown: bool,
    /// Bottom auto-hide bar: floats as an overlay instead of reserving a strip.
    overlay: bool,
}

/// Per-frame inputs snapshotted from the browser before the render closure (see
/// [`AppUi::frame_snapshot`]), as owned copies — so the browser borrow doesn't
/// leak into `egui.run` (which borrows `self`).
struct FrameInputs {
    /// Page-zoom chip percentage (`None` at the default zoom).
    zoom_pct: Option<u16>,
    /// Whether the shown tab can go back and forward.
    history_steps: (bool, bool),
    /// Tab snapshots for the tabs screen and Quick Tabs (empty unless either is open).
    tab_infos: Vec<TabInfo>,
    tab_count: usize,
    osk_field: OskField,
    /// Where the OSK's caret sits, mirrored into each `TextEdit`.
    osk_caret: OskCaret,
    chrome_hidden: ChromeHidden,
}

/// The sites whose icons this frame draws: the tabs of the `drawer` up, the
/// Hub's current section and Home's bookmarks when `home_shown`,
/// each tab with its live icon.
fn page_icon_wants<'a>(
    hub: &'a Hub,
    home_shown: bool,
    strip: Option<Drawer>,
    tabs: &'a [TabInfo],
) -> Vec<(&'a str, Option<&'a Favicon>)> {
    let mut wanted = Vec::new();
    let tab = |t: &'a TabInfo| (t.url.as_str(), t.favicon.as_ref());
    if strip == Some(Drawer::QuickTabs) {
        wanted.extend(tabs.iter().map(tab));
    }
    if hub.visible {
        match (hub.screen(), hub.section()) {
            (Screen::Tabs, _) => {
                wanted.extend(tabs.iter().map(|t| (t.url.as_str(), t.favicon.as_ref())))
            }
            (Screen::Activity, Section::History) => wanted.extend(
                hub.history()
                    .entries()
                    .iter()
                    .map(|e| (e.url.as_str(), None)),
            ),
            (Screen::Activity, Section::Downloads) => {}
        }
    }
    if home_shown {
        wanted.extend(hub.bookmarks.all().iter().map(|b| (b.url.as_str(), None)));
    }
    wanted
}

/// Home's bookmarks as a frame shows them: the filter in force, the
/// filters offered, and the tiles as indices into the bookmarks.
struct HomeList {
    visible: Vec<usize>,
    filters: Vec<Filter>,
    filter: Filter,
}

/// The reasons the chrome hides, kept apart so leaving one does not reveal the
/// bar while the other still holds it.
#[derive(Clone, Copy, Default)]
struct ChromeHidden {
    page_fullscreen: bool,
    game_mode: bool,
    /// The tab runs a bookmark as an app or a game.
    launched: bool,
    /// Home, set to show no toolbar.
    home: bool,
}

impl ChromeHidden {
    fn any(self) -> bool {
        self.page_fullscreen || self.game_mode || self.launched || self.home
    }
}

/// Overlays shown for a while and then dropped without an event of their own.
#[derive(Clone, Copy, Default, PartialEq)]
struct Transients {
    cursor: bool,
    toast: bool,
}

/// The chrome's indicators, which change on wakes that mark nothing else dirty.
#[derive(Clone, Copy, Default, PartialEq)]
struct Indicators {
    downloads: download_chip::Chip,
    /// A loading edge is on screen, on the toolbar or along the screen's edge.
    loading: bool,
}

pub struct AppUi {
    /// Cached so focus/scale queries don't each need the window; refreshed every
    /// frame, because a software resize builds a fresh context.
    egui_ctx: egui::Context,
    repaint_delay: Option<Duration>,
    /// The web view's rect (logical px), measured from the central panel each
    /// frame. Maps cursor/browser coordinates and anchors the overlays.
    webview_rect: egui::Rect,
    /// Toolbar thickness (logical px), measured each frame. Stays valid across
    /// window-size changes, so the SDL-resize fast path sizes the viewport with it.
    toolbar_height: f32,
    /// The toolbar's on-screen rect (logical px), `NOTHING` while hidden; the
    /// hit-tests tell chrome from page with it.
    toolbar_rect: egui::Rect,
    /// The on-screen keyboard's drawn height (logical px), measured while it is up.
    osk_height: f32,
    /// The keyboard was opened over a page field: scroll the page so the field
    /// clears the keys, once [`Self::osk_height`] is known (see [`AppUi::update`]).
    osk_lift_pending: bool,
    /// The keyboard was opened for the address bar. Held while it is up: a tap
    /// on a key takes egui focus off the field the destination is read from.
    osk_on_address_bar: bool,
    repaint_pending: bool,
    /// Loop passes still to be drawn whatever else says, for the changes egui
    /// cannot report: the first frame, a resize, an explicit repaint.
    forced_passes: u8,
    /// egui handle to Servo's FBO color texture (rendered directly by WebRender).
    /// `None` in software mode, where the window composites the page itself.
    browser_tex_id: Option<egui::TextureId>,
    /// The page drawn through [`Self::shader`]; `None` where `browser_tex_id` is.
    page_shader: Option<game::shader::PageShader>,
    /// The shader id Game Mode draws the page through.
    shader: String,
    /// Whether the pad cursor is drawn over a game.
    game_cursor: bool,
    /// A kiosk session: no toast or loading edge over the page.
    kiosk: bool,
    /// The rows [`Self::shader`] sees the game in.
    shader_resolution: crate::config::ShaderResolution,
    /// Last browser viewport size (physical px) we requested, to avoid churn.
    browser_viewport: (u32, u32),
    /// The toast on screen, if any (see [`toast`]).
    toast: Option<toast::ShownToast>,
    /// The toolbar's downloads button (see [`download_chip`]).
    download_chip: download_chip::DownloadChip,
    /// What the frame last built, and the one last drawn, show of the indicators.
    indicators_built: Indicators,
    indicators_drawn: Indicators,
    /// The edge drawers, Quick Access and Quick Tabs.
    pub drawers: Drawers,
    /// Game Mode's map list and one map's rows.
    pub input_maps: InputMaps,
    /// Its map editor, opened from a map.
    pub map_edit: MapEdit,
    /// The live map's name, for the Game Mode section's row. Empty until Settings opens:
    /// naming it earlier would load every map for a row nobody has asked for.
    input_map_name: String,
    /// What the search glyphs offer and the empty fields name.
    search_engines: search_picker::SearchEngines,
    /// Gamepad cursor position (logical px). The UI owns it — it draws the
    /// overlay — and the gamepad moves it via `move_cursor` (see [`cursor`]).
    cursor: (f32, f32),
    /// When the cursor last moved or clicked, or `None` if it never has. Drives
    /// the auto-hide: the overlay shows only within `cursor_linger` of this.
    cursor_last_move: Option<Instant>,
    /// How long the cursor stays visible after a move (from the interface config).
    cursor_linger: Duration,
    /// The click button is held.
    cursor_pressed: bool,
    /// When the click button was last pressed.
    cursor_pressed_at: Option<Instant>,
    /// What the frame last built, and the one last drawn, show of the overlays
    /// that expire on a timer: the frame that hides one has to reach the panel.
    transients_built: Transients,
    transients_drawn: Transients,
    /// `[interface] scale`: the user's factor over the fit to the panel.
    ui_scale: f32,
    /// `RETSURF_SCALE`, standing in for the panel's own fit where a launcher
    /// knows better (Android, which reports a density a resolution cannot).
    forced_scale: Option<f32>,
    toolbar_position: ToolbarPosition,
    toolbar_autohide: bool,
    /// Auto-hide target: hidden after a scroll down, forced shown while typing.
    toolbar_shown: bool,
    /// Signed scroll distance accumulated since the last direction flip; the
    /// toolbar flips visibility once it crosses a threshold (debounces jitter).
    scroll_accum: f32,
    osk: Osk,
    /// The Hub (Tabs / Bookmarks / History / Downloads); open it
    /// via [`AppUi::hub_open`] so competing overlays close.
    pub hub: Hub,
    /// The full-screen settings overlay (edits a config draft).
    pub settings: Settings,
    /// Self-update manager (About section): in-place on PortMaster / desktop
    /// installs, "open the release page" elsewhere. See [`crate::update`].
    pub update: Updater,
    /// The startup notice of what [`Updater::take_startup_offer`] found.
    pub update_notice: UpdateNotice,
    pub intro: Intro,
    /// The Home overlay's selection / search-field state.
    pub home: Home,
    /// Whether the active tab is on Home (mirrored each frame from
    /// [`crate::browser::AppBrowser::on_home_page`]); drives [`Focus::Home`].
    home_active: bool,
    /// The card over the shown tab's placeholder; drives [`Focus::Unloaded`].
    pub unloaded: UnloadedCard,
    /// `[home]`, and the banner it may draw, rasterized on first use.
    home_config: HomeConfig,
    /// Whether the device has a pad: a controller, or buttons wired to keys.
    has_pad: bool,
    banner: svg::SvgTexture,
    /// The About section's icon, rasterized on first use.
    about_icon: svg::SvgTexture,
    /// Site icons for whichever lists are on screen (see [`page_icon_wants`]).
    page_icons: favicon::PageIcons,
    /// Pictures of the tabs while the tab grid is on screen.
    tab_thumbs: tab_thumbs::TabThumbs,
    /// `[interface] tab_layout`.
    tab_layout: TabLayout,
    /// `[interface] space_style`.
    space_style: SpaceStyle,
    /// `[interface] theme` and `color_scheme`, as last applied.
    theme_id: (String, String),
    /// The `[interface]` overrides of the theme's style, as last applied.
    theme_overrides: theme::Overrides,
    /// The problems last reported with the theme's files.
    theme_problems: Vec<String>,
    /// Link-hint navigation state; the rects come from the browser.
    pub hints: Hints,
    /// `[link_hints] targets` and `colors`.
    hint_look: hints::Look,
    /// Modal page prompts: queued `<select>` pickers and JS dialogs.
    pub prompt: Prompt,
    /// The confirmation popup's question, while one is up.
    pub confirm: Confirm,
    /// Per-axis direction the cursor is edge-scrolling, `(0, 0)` when not.
    edge_scroll: (i8, i8),
    /// `[interface] button_hints`: what the buttons do, named at the foot of the overlays.
    button_hints: bool,
    /// Which letters and colours the face buttons wear on screen.
    pad_layout: PadLayout,
    /// Whether the last input came from the keyboard; picks the code alphabet.
    last_input_keyboard: bool,
    /// Where the memory report goes (`[debug] memory_use`).
    memory_use: MemoryUse,
    /// The latest rolled-up memory report to draw, refreshed from the main loop.
    memory_summary: Option<memory::MemorySummary>,
}

impl AppUi {
    pub fn new(window: &AppWindow, config: &AppConfig) -> Self {
        let AppConfig {
            interface,
            home: home_config,
            link_hints,
            history,
            downloads,
            osk,
            controls,
            debug,
            update,
            ..
        } = config;
        let user_agent = effective_user_agent(&config.browser);
        Self {
            egui_ctx: window.egui_ctx().clone(),
            repaint_delay: None,
            webview_rect: egui::Rect::ZERO,
            toolbar_height: 0.0,
            toolbar_rect: egui::Rect::NOTHING,
            osk_height: 0.0,
            osk_lift_pending: false,
            osk_on_address_bar: false,
            repaint_pending: false,
            forced_passes: 1,
            browser_tex_id: window.browser_texture(),
            page_shader: window.page_gl_texture().map(game::shader::PageShader::new),
            shader: crate::platform::render::shaders::NONE.to_string(),
            game_cursor: true,
            kiosk: false,
            shader_resolution: crate::config::ShaderResolution::default(),
            browser_viewport: (0, 0),
            toast: None,
            download_chip: download_chip::DownloadChip::new(),
            indicators_built: Indicators::default(),
            indicators_drawn: Indicators::default(),
            drawers: Drawers::new(),
            input_maps: InputMaps::new(),
            map_edit: MapEdit::new(),
            input_map_name: String::new(),
            search_engines: search_picker::SearchEngines::default(),
            cursor: {
                // Points, like every rect it is tested against.
                let (w, h) = window.size();
                let ppp = window.egui_ctx().pixels_per_point();
                (w as f32 / ppp / 2.0, h as f32 / ppp / 2.0)
            },
            cursor_last_move: None,
            cursor_linger: Duration::from_millis(interface.cursor_linger_ms),
            cursor_pressed: false,
            cursor_pressed_at: None,
            transients_built: Transients::default(),
            transients_drawn: Transients::default(),
            ui_scale: interface.scale,
            forced_scale: crate::config::device_scale(),
            toolbar_position: interface.toolbar_position,
            toolbar_autohide: interface.toolbar_autohide,
            toolbar_shown: true,
            scroll_accum: 0.0,
            osk: Osk::new(osk, controls.pad_layout),
            hub: Hub::new(history, downloads, user_agent),
            settings: Settings::new(),
            update: Updater::new(update),
            update_notice: UpdateNotice::default(),
            intro: Intro::default(),
            home: Home::new(search_field(home_config.search)),
            home_active: false,
            unloaded: UnloadedCard::default(),
            page_icons: favicon::PageIcons::new(interface.page_icons.shown()),
            tab_thumbs: tab_thumbs::TabThumbs::default(),
            tab_layout: interface.tab_layout,
            space_style: interface.space_style,
            theme_id: (interface.theme.clone(), interface.color_scheme.clone()),
            theme_overrides: theme_overrides(interface),
            theme_problems: Vec::new(),
            home_config: home_config.clone(),
            has_pad: false,
            banner: home::banner(),
            about_icon: settings::about_icon(),
            hints: Hints::new(link_hints.codes),
            hint_look: link_hints.into(),
            prompt: Prompt::new(),
            confirm: Confirm::default(),
            edge_scroll: (0, 0),
            button_hints: interface.button_hints,
            pad_layout: controls.pad_layout,
            last_input_keyboard: false,
            memory_use: debug.memory_use,
            memory_summary: None,
        }
    }

    /// Whether anything wants Servo's memory report; drives the main loop's
    /// periodic requests.
    #[inline]
    pub fn memory_reports_wanted(&self) -> bool {
        self.memory_use != MemoryUse::Off
    }

    /// Adopt edited diagnostics live. Clears the stale snapshot once nothing
    /// wants it, so it doesn't flash on the next enable.
    pub fn set_memory_use(&mut self, memory_use: MemoryUse) {
        self.memory_use = memory_use;
        if !self.memory_reports_wanted() {
            self.memory_summary = None;
        }
    }

    /// Adopt a fresh memory report for the overlay, rolling it up for display.
    pub fn set_memory_summary(&mut self, report: servo::profile_traits::mem::MemoryReportResult) {
        self.memory_summary = Some(memory::MemorySummary::from_report(report));
    }

    /// Write the latest figures to the log, if `[debug] memory_use` asked for it.
    pub fn log_memory_summary(&self, ctx: &egui::Context, compose_bytes: usize) {
        if let (true, Some(summary)) = (self.memory_use.in_log(), &self.memory_summary) {
            summary.log();
            memory::log_chrome(ctx, compose_bytes);
        }
    }

    /// Whether an egui widget (e.g. the address bar) currently wants keyboard
    /// input. Used on Android to show/hide the system soft keyboard.
    pub fn wants_keyboard(&self) -> bool {
        self.egui_ctx.egui_wants_keyboard_input()
    }

    /// Take keyboard focus off the chrome's text fields.
    pub fn drop_keyboard_focus(&self) {
        drop_egui_focus(&self.egui_ctx);
    }

    #[inline]
    pub fn take_repaint_delay(&mut self) -> Option<Duration> {
        self.repaint_delay.take()
    }

    /// Render one more frame without blocking on input: commands drain *after*
    /// [`AppUi::update`], so a UI change they make would wait for the next input.
    /// Two passes — this one draws output built before the command ran.
    #[inline]
    pub fn request_repaint(&mut self) {
        self.repaint_delay = Some(Duration::ZERO);
        self.forced_passes = 2;
    }

    /// Whether the frame just built differs from the one on the panel. Compose
    /// and present is the whole frame cost without a GPU (~90 ms at 752x560), so
    /// an identical frame is worth not drawing.
    pub fn take_frame_dirty(&mut self, window: &AppWindow) -> bool {
        let forced = self.forced_passes > 0;
        self.forced_passes = self.forced_passes.saturating_sub(1);
        forced
            || self.repaint_pending
            || window.repaint_delay() < Duration::MAX
            || self.cursor_visible_for().is_some()
            || self.transients_built != self.transients_drawn
            || self.toast_visible_for().is_some()
            || self.indicators_built != self.indicators_drawn
    }

    /// Height of the browser viewport (logical px) — for screen-relative scrolls.
    #[inline]
    pub fn browser_area_height(&self) -> f32 {
        self.webview_rect.height()
    }

    /// Width of the browser viewport (logical px) — keeps hit-test points inside.
    #[inline]
    pub fn browser_area_width(&self) -> f32 {
        self.webview_rect.width()
    }

    /// The web view's top-left corner in points.
    #[inline]
    pub fn webview_origin(&self) -> (f32, f32) {
        (self.webview_rect.left(), self.webview_rect.top())
    }

    /// A window pixel (as SDL reports events) in web-view points — the space the
    /// page's own rects come back in.
    #[inline]
    pub fn to_browser_rel_pos(&self, x: f32, y: f32) -> (f32, f32) {
        browser_rel(self.to_points(x, y), self.webview_rect)
    }

    /// A window-pixel distance in points, for the deltas SDL reports in pixels.
    #[inline]
    pub fn to_points(&self, dx: f32, dy: f32) -> (f32, f32) {
        let ppp = self.egui_ctx.pixels_per_point();
        (dx / ppp, dy / ppp)
    }

    /// The gamepad cursor as a page coordinate; it is kept in points already.
    #[inline]
    pub fn cursor_browser_rel(&self) -> (f32, f32) {
        browser_rel(self.cursor, self.webview_rect)
    }

    /// Refresh egui's cached window size once per frame: SDL delivers no
    /// size-changed event on Android rotation, and the UI would keep laying out
    /// for the previous orientation.
    #[cfg(target_os = "android")]
    pub fn sync_window_size(&mut self, window: &mut AppWindow) {
        window.sync_egui_window_size();
    }

    pub fn handle_event(&mut self, window: &mut AppWindow, event: &sdl2::event::Event) -> bool {
        use sdl2::event::Event;
        use sdl2::keyboard::Keycode;
        let resp = window.on_event(event);
        self.repaint_pending |= resp.repaint;
        match event {
            // Android's Back is the app's, never a field's.
            Event::KeyDown {
                keycode: Some(Keycode::AcBack),
                ..
            }
            | Event::KeyUp {
                keycode: Some(Keycode::AcBack),
                ..
            } => false,
            // A focused chrome field owns the keys wherever the pointer is; a
            // lifted finger leaves none.
            Event::KeyDown { .. }
            | Event::KeyUp { .. }
            | Event::TextInput { .. }
            | Event::TextEditing { .. } => self.wants_keyboard(),
            // egui reports pointer events consumed over the page too, which needs them.
            _ => resp.consumed & self.is_pointer_over_chrome(window),
        }
    }

    /// Fold the idle-repaint sources into `repaint_delay` so the blocking wait
    /// wakes when something time-based comes due. Each source only shortens it.
    fn schedule_idle_repaints(&mut self, cursor_visible: Option<Duration>) {
        self.repaint_delay = cursor_visible.map(|left| fade_wake(left, cursor::FADE));
        // A tap let go before its least showing ends needs a frame to unpress.
        if let Some(left) = self.press_shown_for() {
            self.repaint_delay = Some(self.repaint_delay.map_or(left, |d| d.min(left)));
        }
        // Without this the wait blocks on input and the hint refresh never fires.
        if let Some(refresh) = self.hints.refresh_in() {
            self.repaint_delay = Some(self.repaint_delay.map_or(refresh, |d| d.min(refresh)));
        }
        // ~1 Hz while a report is wanted, so its periodic request fires when idle.
        if self.memory_reports_wanted() {
            let tick = Duration::from_secs(1);
            self.repaint_delay = Some(self.repaint_delay.map_or(tick, |d| d.min(tick)));
        }
        // A toast wakes once as its fade starts, every frame through it, and
        // once more at its expiry to be erased.
        if let Some(left) = self.toast_visible_for() {
            let wake = fade_wake(left, toast::FADE);
            self.repaint_delay = Some(self.repaint_delay.map_or(wake, |d| d.min(wake)));
        }
        if self.take_fresh_toast() {
            self.request_repaint();
        }
        // The downloads button's ending mark wakes once more to be erased.
        if let Some(left) = self.download_chip.ended_for(Instant::now()) {
            self.repaint_delay = Some(self.repaint_delay.map_or(left, |d| d.min(left)));
        }
    }

    /// Snapshot the per-frame browser inputs as owned copies, so the browser
    /// borrow doesn't leak into `egui.run`. The tab reads happen *before* the
    /// long `get_state_mut` borrow below: both touch the browser's tab list.
    fn frame_snapshot(&mut self, browser: &mut AppBrowser) -> FrameInputs {
        let zoom_pct = browser.zoom_chip();
        let tab_infos = if self.hub.visible || self.drawers.visible {
            self.hub.tabs.set_spaces(browser.tab_spaces());
            browser.tabs()
        } else {
            Vec::new()
        };
        FrameInputs {
            zoom_pct,
            history_steps: browser.history_steps(),
            tab_infos,
            tab_count: browser.tab_count(),
            osk_field: self.osk_target_field(),
            osk_caret: self.osk.caret(),
            chrome_hidden: ChromeHidden {
                page_fullscreen: browser.is_fullscreen(),
                game_mode: browser.in_game_mode(),
                launched: browser.launched().is_some(),
                home: self.home_active && !self.home_config.toolbar,
            },
        }
    }

    /// `[home]`, applied live.
    pub fn set_home(&mut self, home: &HomeConfig) {
        self.home_config = home.clone();
        self.home.set_search(search_field(home.search));
    }

    /// Mirror whether the device has a pad; returns whether it changed.
    pub fn set_has_pad(&mut self, pad: bool) -> bool {
        let changed = pad != self.has_pad;
        self.has_pad = pad;
        changed
    }

    /// Whether pad buttons are named in the hints, at the section bars and on
    /// the cards' buttons: with button hints on, on a device with a pad.
    fn pad_hints(&self) -> bool {
        self.button_hints && self.has_pad
    }

    /// Home's footer for its focus: what A, X and Y do there.
    fn home_footer(&self, list: &HomeList, face: FaceLabels) -> Vec<home::FooterHint> {
        let hint = |caps: &[&'static str], label: &'static str| home::FooterHint {
            caps: caps.to_vec(),
            label,
        };
        let mut out = Vec::new();
        match self.home.tile().and_then(|tile| list.visible.get(tile)) {
            Some(&at) => {
                let open = match self.hub.bookmarks.all()[at].launch {
                    Launch::Site => "Open",
                    Launch::App | Launch::Game => "Launch",
                };
                out.push(hint(&[face.a], open));
                out.push(hint(&[face.x], "Remove"));
                out.push(hint(&[face.y], "Options"));
            }
            None if self.home.search_focused() => {
                out.push(hint(&[face.a], "Type"));
                if !list.visible.is_empty() {
                    let toward = match self.home_config.search {
                        HomeSearch::Bottom => egui_phosphor::bold::CARET_UP,
                        HomeSearch::Top | HomeSearch::Off => egui_phosphor::bold::CARET_DOWN,
                    };
                    out.push(hint(&[toward], "Bookmarks"));
                }
            }
            None => {}
        }
        out
    }

    /// Home's bookmark filter.
    fn home_filter(&self) -> Filter {
        Filter::parse(&self.home_config.bookmarks.filter)
    }

    /// The filters Home offers.
    pub fn home_filters(&self) -> Vec<Filter> {
        bookmarks::filters(self.hub.bookmarks.all(), &self.home_filter())
    }

    /// Indices into the bookmarks of Home's tiles, in their order.
    pub fn home_visible(&self) -> Vec<usize> {
        let sort = self.home_config.bookmarks.sort;
        let all = self.hub.bookmarks.all();
        bookmarks::view(all, &self.home_filter(), sort, bookmark_label)
    }

    /// Home's list as of now: the filter, what it offers, what it shows.
    fn home_list(&self) -> HomeList {
        let filter = self.home_filter();
        let all = self.hub.bookmarks.all();
        HomeList {
            visible: bookmarks::view(
                all,
                &filter,
                self.home_config.bookmarks.sort,
                bookmark_label,
            ),
            filters: bookmarks::filters(all, &filter),
            filter,
        }
    }

    /// The index in the bookmarks of the Home tile at `tile`, the grid's
    /// own index.
    pub fn home_bookmark_at(&self, tile: usize) -> Option<usize> {
        self.home_visible().get(tile).copied()
    }

    /// The index in the bookmarks of Home's focused tile.
    pub fn home_focused_bookmark(&self) -> Option<usize> {
        self.home
            .tile()
            .and_then(|tile| self.home_bookmark_at(tile))
    }

    /// `[interface] button_hints`, applied live.
    pub fn set_button_hints(&mut self, on: bool) {
        self.button_hints = on;
    }

    /// `[link_hints]`, applied live.
    pub fn set_link_hints(&mut self, link_hints: &LinkHintsConfig) {
        self.hints.show_codes = link_hints.codes;
        self.hint_look = link_hints.into();
    }

    /// `[interface] tab_layout`, applied live.
    pub fn set_tab_layout(&mut self, layout: TabLayout) {
        self.tab_layout = layout;
    }

    /// `[interface] space_style`, applied live.
    pub fn set_space_style(&mut self, style: SpaceStyle) {
        self.space_style = style;
    }

    /// `[interface] theme`, `color_scheme` and the overrides, applied live from the
    /// theme's files, read again: a new style brings its fonts, text sizes and
    /// visuals, a new palette its visuals; the brand images redraw on their next use.
    pub fn set_theme(&mut self, interface: &InterfaceConfig) {
        let (theme, scheme) = (&interface.theme, &interface.color_scheme);
        let overrides = theme_overrides(interface);
        let applied = theme::set(theme, scheme, overrides);
        if applied.style {
            theme::apply(&self.egui_ctx);
        } else if applied.palette {
            theme::apply_visuals(&self.egui_ctx);
        }
        let id = (theme.clone(), scheme.clone());
        if self.theme_id != id || applied.problems != self.theme_problems {
            self.report_theme(theme, &applied.problems);
        }
        self.theme_id = id;
        self.theme_overrides = overrides;
    }

    /// Applies the theme edited in the open Settings draft once it differs from
    /// the one last applied.
    fn preview_theme(&mut self) {
        let Some(interface) = self.settings.draft_interface() else {
            return;
        };
        let (theme, scheme) = &self.theme_id;
        if *theme == interface.theme
            && *scheme == interface.color_scheme
            && self.theme_overrides == theme_overrides(interface)
        {
            return;
        }
        let interface = interface.clone();
        self.set_theme(&interface);
    }

    /// Log the problems with `theme`'s files and toast the first.
    pub fn report_theme(&mut self, theme: &str, problems: &[String]) {
        self.theme_problems = problems.to_vec();
        for problem in problems {
            log::warn!("{problem}");
        }
        let Some(first) = problems.first() else {
            return;
        };
        let more = match problems.len() {
            1 => String::new(),
            n => format!(" (+{} more)", n - 1),
        };
        let name = theme::label(theme);
        self.toast_for(Toast::warn(format!("Theme {name}: {first}{more}")), NOTICE);
    }

    /// `[interface] page_icons`, applied live; off frees every icon texture.
    pub fn set_page_icons(&mut self, on: bool) {
        self.page_icons.set_enabled(on);
    }

    pub fn update(
        &mut self,
        window: &mut AppWindow,
        browser: &mut AppBrowser,
        commands: &mut Vec<AppCommand>,
    ) {
        let mut desired_px: Option<(u32, u32)> = None;
        // A software resize leaves a fresh context behind; adopt it before
        // anything queries it.
        if self.egui_ctx != *window.egui_ctx() {
            self.egui_ctx = window.egui_ctx().clone();
        }
        // Before the pass: egui swaps in new fonts only as one begins.
        self.preview_theme();
        // Before the layout: every rect below is measured in the zoom in force.
        self.sync_scale(browser);
        // Before the idle wakes are scheduled: an ending mark adds one.
        self.download_chip
            .refresh(self.hub.downloads.progress(), Instant::now());

        // The cursor draws only while it lingers; wake at the end of the linger
        // so it gets erased without another event.
        let cursor_visible = if self.focus() == Focus::Page {
            self.cursor_visible_for()
        } else {
            None
        };
        self.schedule_idle_repaints(cursor_visible);

        let snapshot = self.frame_snapshot(browser);
        let cursor_on_link = self.cursor_over_browser() && browser.points_at_link();
        let shaded = snapshot.chrome_hidden.game_mode
            && self.page_shader.is_some()
            && !self.shader.is_empty()
            && self.shader != crate::platform::render::shaders::NONE;
        // Read before the state borrow below, which holds the tab list.
        let game_geometry = shaded.then(|| browser.game_geometry()).flatten();
        let face = self.pad_layout.labels();
        let pad_hints = self.pad_hints();
        // Android's system bars stay hidden: the toolbar is the only chrome.
        #[cfg(target_os = "android")]
        window.hold_system_fullscreen();
        // Once a frame: the selection is clamped to it, then it is drawn.
        let home_list = self.home_active.then(|| self.home_list());
        if let Some(list) = &home_list {
            self.home.clamp(list.visible.len());
        }
        // A startup find waits for a calm screen: nothing open over the page, no game.
        if matches!(self.focus(), Focus::Page | Focus::Home | Focus::Unloaded)
            && !browser.in_game_mode()
            && let Some(version) = self.update.take_startup_offer()
        {
            self.update_notice.show(version);
        }

        let mut loading_shown = false;
        // How far down the page sits once the bar's slide ends.
        let mut page_shift_settled = 0.0;
        {
            let mut state = browser.get_state_mut();
            // `caret_for` parks a `TextEdit`'s cursor at the OSK caret, for the
            // one field the OSK types into.
            let FrameInputs {
                zoom_pct,
                history_steps,
                tab_infos,
                tab_count,
                osk_field,
                osk_caret,
                chrome_hidden,
            } = snapshot;
            let caret_for = |f| (osk_field == f).then_some(osk_caret);
            let editing = self.address_bar_editing();
            // A draft still open once editing ends was left, not submitted.
            if !editing {
                state.draft = None;
            }
            let ToolbarLayout {
                position,
                shown: toolbar_shown,
                overlay: toolbar_overlay,
            } = self.toolbar_layout(chrome_hidden);
            // A floating top bar pushes the page down by its showing part.
            let pushes_page = toolbar_overlay && position == ToolbarPosition::Top;
            if pushes_page && toolbar_shown {
                page_shift_settled = self.toolbar_height;
            }
            // The `self.update` borrow can't overlap the `self`-borrowing closure.
            let update = self.update.snapshot();
            window.run_ui(|ctx| {
                let ppp = ctx.pixels_per_point();
                let reveal = match toolbar_overlay {
                    true => self.toolbar_reveal(ctx, toolbar_shown),
                    false => 0.0,
                };
                // Whole pixels, so the pushed page meets the bar without a seam.
                let bar_showing = (reveal * self.toolbar_height * ppp).round() / ppp;
                let page_shift = if pushes_page { bar_showing } else { 0.0 };
                let mut root = egui::Ui::new(
                    ctx.clone(),
                    egui::Id::unique("root_ui"),
                    egui::UiBuilder::new().max_rect(ctx.content_rect()),
                );
                root.set_clip_rect(ctx.content_rect());

                let inputs = toolbar::ToolbarInputs {
                    downloads: self.download_chip.shown(),
                    zoom_pct,
                    history_steps,
                    osk_caret: caret_for(OskField::AddressBar),
                    editing,
                    position,
                    search_engines: &self.search_engines,
                };

                // 1) Reserved-space toolbar (auto-hide off): the panel reserves
                //    its strip and the page reflows below it.
                if !toolbar_overlay && toolbar_shown {
                    self.toolbar_rect =
                        toolbar::add_toolbar(&mut root, &mut state, commands, &inputs);
                } else {
                    self.toolbar_rect = egui::Rect::NOTHING;
                }

                // 2) Web view fills whatever's left — the full window when no panel
                //    was reserved. Its size is the viewport we send to Servo.
                let frame = egui::Frame::default().inner_margin(0.0);
                egui::CentralPanel::default()
                    .frame(frame)
                    .show(&mut root, |ui| {
                        let rect = ui.max_rect();
                        // Moved, never resized: a viewport change reflows the page.
                        let page = rect.translate(egui::vec2(0.0, page_shift));
                        self.webview_rect = page;
                        // Panel mode: toolbar thickness is whatever the full content
                        // rect has that this doesn't. The overlay measures its own.
                        if !toolbar_overlay {
                            self.toolbar_height = ctx.content_rect().height() - rect.height();
                        }
                        ui.allocate_rect(rect, egui::Sense::hover());

                        desired_px = Some((
                            (rect.width() * ppp).round().max(1.0) as u32,
                            (rect.height() * ppp).round().max(1.0) as u32,
                        ));

                        // In software mode the page is composited under the chrome
                        // by the window itself, and this rect stays empty.
                        match (&self.page_shader, self.browser_tex_id) {
                            (Some(pass), _) if shaded => {
                                let rows = self.shader_resolution.rows(&self.shader);
                                pass.paint(ui, page, &self.shader, game_geometry, rows);
                            }
                            (pass, Some(tex)) => {
                                if let Some(pass) = pass {
                                    pass.reset();
                                }
                                // WebRender renders bottom-up into the FBO, so flip V.
                                let uv = egui::Rect::from_min_max(
                                    egui::pos2(0.0, 1.0),
                                    egui::pos2(1.0, 0.0),
                                );
                                ui.painter().image(tex, page, uv, egui::Color32::WHITE);
                            }
                            _ => {}
                        }
                    });

                // 3) Floating overlay toolbar (auto-hide, either edge): over the
                //    full-height web view, so toggling it resizes nothing.
                if toolbar_overlay {
                    // Draw only while shown: a foreground `Area` costs a
                    // tessellation pass every frame even off-screen.
                    if reveal > 0.0 {
                        self.toolbar_rect = toolbar::add_toolbar_overlay(
                            ctx,
                            ctx.content_rect().width(),
                            self.toolbar_height - bar_showing,
                            &mut state,
                            commands,
                            &inputs,
                        );
                        self.toolbar_height = self.toolbar_rect.height();
                    } else {
                        self.toolbar_rect = egui::Rect::NOTHING;
                    }
                }

                let edge_alone = state.is_loading()
                    && !self.kiosk
                    && !self.toolbar_rect.is_positive()
                    && matches!(self.focus(), Focus::Page | Focus::Home | Focus::Unloaded);
                if edge_alone {
                    toolbar::paint_screen_loading_edge(ctx, position);
                }
                loading_shown =
                    state.is_loading() && (self.toolbar_rect.is_positive() || edge_alone);

                let drawer = self.drawers.visible.then(|| self.drawers.drawer());
                let wanted = page_icon_wants(&self.hub, self.home_active, drawer, &tab_infos);
                self.page_icons.sync(ctx, wanted);
                let tab_grid = self.hub.visible
                    && self.hub.screen() == Screen::Tabs
                    && self.tab_layout == TabLayout::Grid;
                let thumbs = tab_infos.iter().filter(|_| tab_grid);
                self.tab_thumbs
                    .sync(ctx, thumbs.filter_map(|tab| tab.thumbnail.as_ref()));

                // A backdrop over the blank web view, below the foreground overlays.
                if let Some(list) = &home_list {
                    let footer = match pad_hints {
                        true => self.home_footer(list, face),
                        false => Vec::new(),
                    };
                    let mark = match self.home_config.brand {
                        Brand::Banner => self
                            .banner
                            .texture(ctx)
                            .map_or(home::Mark::Wordmark, home::Mark::Banner),
                        Brand::Wordmark => home::Mark::Wordmark,
                        Brand::Icon => home::Mark::Icon,
                        Brand::None => home::Mark::None,
                    };
                    let filter_row = home::FilterRow {
                        filters: &list.filters,
                        filter: &list.filter,
                        shoulders: pad_hints,
                    };
                    let home_caret = caret_for(OskField::Home);
                    let tiles = home::Tiles {
                        bookmarks: self.hub.bookmarks.all(),
                        visible: &list.visible,
                        icons: &self.page_icons,
                    };
                    let view = home::HomeView {
                        tiles,
                        layout: self.home_config.bookmarks.layout,
                        size: self.home_config.bookmarks.size,
                        mark,
                        search: self.home_config.search,
                        search_engines: &self.search_engines,
                        keys_top: home_caret.map(|_| ctx.content_rect().bottom() - self.osk_height),
                        filter_row,
                        drawer_buttons: !self.home_config.toolbar,
                        footer: &footer,
                    };
                    // The on-screen share: a pushed page hangs off the bottom.
                    let area = self.webview_rect.intersect(ctx.content_rect());
                    home::add_home(ctx, &mut self.home, view, area, home_caret, commands);
                }
                if self.unloaded.visible() {
                    let area = self.webview_rect.intersect(ctx.content_rect());
                    let other_tabs = tab_count > 1;
                    unloaded::add_unloaded(ctx, &self.unloaded, area, other_tabs, commands);
                }

                let row_caret = caret_for(OskField::Row);

                // Before the Hub/OSK chain, so the OSK can open on top of a field.
                if self.settings.visible() {
                    // The overlay owns its row selection; an egui-focused row
                    // would take Enter a second time and activate twice.
                    drop_egui_focus(ctx);
                    let about = settings::AboutView {
                        update: &update,
                        icon: match self.settings.is_info_section() {
                            true => self.about_icon.texture(ctx),
                            false => None,
                        },
                    };
                    let view = settings::SettingsView {
                        about,
                        input_map_name: &self.input_map_name,
                        face,
                        button_hints: pad_hints,
                        caret: row_caret,
                        keys_top: row_caret.map(|_| ctx.content_rect().bottom() - self.osk_height),
                    };
                    settings::add_settings(ctx, &self.settings, view, commands);
                }

                // Last frame's height; the OSK is drawn after this.
                let osk_height = match self.osk.visible {
                    true => self.osk_height,
                    false => 0.0,
                };

                // Its own block rather than the chain below, so the keyboard can
                // open over it to pick a key for a row.
                if self.map_edit.visible() {
                    drop_egui_focus(ctx);
                    let edit = &self.map_edit;
                    game::map_edit::add_map_edit(ctx, edit, row_caret, osk_height, commands);
                }

                // Same, for the keyboard that types a map name.
                if self.input_maps.visible() {
                    drop_egui_focus(ctx);
                    let maps = &self.input_maps;
                    game::input_maps::add_input_maps(ctx, maps, row_caret, osk_height, commands);
                }

                // Its layer order puts it above whatever else is up.
                if self.prompt.visible() {
                    // Last frame's height; the OSK is drawn after this.
                    let osk_lift = if self.osk.visible {
                        self.osk_height
                    } else {
                        0.0
                    };
                    prompt::add_prompt(
                        ctx,
                        &mut self.prompt,
                        caret_for(OskField::Prompt),
                        osk_lift,
                        pad_hints.then_some(face),
                        commands,
                    );
                }

                // Below the page's prompt, whose layer order is higher.
                if self.update_notice.visible() {
                    drop_egui_focus(ctx);
                    update_notice::add_update_notice(ctx, &self.update_notice, &update, commands);
                }

                if self.intro.visible() {
                    drop_egui_focus(ctx);
                    intro::add_intro(ctx, &self.intro, self.pad_layout, pad_hints, commands);
                }

                self.transients_built.cursor = false;
                if self.hub.visible {
                    drop_egui_focus(ctx);
                    let view = hub::HubView {
                        tabs: &tab_infos,
                        icons: &self.page_icons,
                        thumbs: &self.tab_thumbs,
                        tab_layout: self.tab_layout,
                        space_style: self.space_style,
                        downloads: self.download_chip.shown(),
                        face,
                        button_hints: pad_hints,
                    };
                    hub::add_hub(ctx, &mut self.hub, &view, commands);
                }
                if self.drawers.visible || self.osk.visible {
                    if self.drawers.visible {
                        // Same as the Hub's: a focused row would activate twice.
                        drop_egui_focus(ctx);
                        let view = drawer::DrawerView {
                            tabs: &tab_infos,
                            icons: &self.page_icons,
                            face,
                            button_hints: pad_hints,
                            space_style: self.space_style,
                            caret: row_caret,
                            keys_top: row_caret
                                .map(|_| ctx.content_rect().bottom() - self.osk_height),
                            page: self.webview_rect,
                        };
                        drawer::add_drawer(ctx, &self.drawers, &view, commands);
                        // The auto-hide toolbar is a Foreground area too, and egui
                        // stacks those by last interaction: a tap on it would cover the drawer.
                        if toolbar_overlay && reveal > 0.0 {
                            ctx.set_sublayer(toolbar::overlay_layer(), drawer::layer());
                        }
                    }
                    // Over the drawer too, which names a bookmark through it.
                    if self.osk.visible {
                        // Clear a bottom toolbar so its address bar stays visible
                        // below the keys.
                        let bottom_inset = match self.toolbar_position {
                            ToolbarPosition::Bottom => self.toolbar_height,
                            ToolbarPosition::Top => 0.0,
                        };
                        let drawn =
                            osk::add_osk(ctx, &self.osk, self.pad_layout, bottom_inset, commands);
                        let screen = ctx.content_rect();
                        let height = screen.bottom() - drawn.top();
                        // Whatever clears the keys was laid out by last frame's height: redraw.
                        if (height - self.osk_height).abs() > panel::EPSILON {
                            self.request_repaint();
                        }
                        self.osk_height = height;
                        if osk::keep_on_screen(&mut self.osk, drawn, screen) {
                            self.request_repaint();
                        }
                    }
                } else if self.hub.visible {
                    // The page's hints and cursor stay under the full-screen lists.
                } else if self.hints.visible {
                    // Rects the page has scrolled out from under are left
                    // undrawn: a hint would mark whatever took that place.
                    if !self.hints.is_stale() {
                        let codes = self.hints.show_codes.then_some(face);
                        let uncovered = self.page_uncovered(ctx);
                        let (page, look) = (self.webview_rect, self.hint_look);
                        hints::add_hints(ctx, &self.hints, page, uncovered, look, codes);
                    }
                } else if let Some(left) =
                    cursor_visible.filter(|_| self.game_cursor || !snapshot.chrome_hidden.game_mode)
                {
                    self.transients_built.cursor = true;
                    let look = cursor::Look {
                        edge_scroll: self.edge_scroll,
                        on_link: cursor_on_link,
                        pressed: self.cursor_pressed || self.press_shown_for().is_some(),
                        left,
                    };
                    cursor::paint_cursor(ctx, egui::pos2(self.cursor.0, self.cursor.1), &look);
                }

                // After the drawer and the keyboard, so it stays above what asked.
                if self.confirm.visible() {
                    drop_egui_focus(ctx);
                    let caps = pad_hints.then_some(face);
                    confirm::add_confirm(ctx, &self.confirm, caps, commands);
                }

                self.transients_built.toast = self.add_toast(ctx);

                // Drawn last so it sits above everything; non-interactive, so it
                // never blocks input.
                if self.memory_use.on_screen()
                    && let Some(summary) = &self.memory_summary
                {
                    memory::add_memory(ctx, summary);
                }

                // Focus Tab parks on a button would take every key from the app.
                if drop_focus_off_fields(ctx) {
                    self.request_repaint();
                }
            });
        }

        self.indicators_built = Indicators {
            downloads: match self.toolbar_rect.is_positive() {
                true => self.download_chip.shown(),
                false => download_chip::Chip::Hidden,
            },
            loading: loading_shown,
        };

        if let Some(size) = desired_px
            && size != self.browser_viewport
        {
            self.browser_viewport = size;
            browser.resize(size.0, size.1);
        }

        // Now that the keyboard's height is known, scroll the field clear of it.
        if self.osk_lift_pending && self.osk_height > 0.0 {
            // The strip a pushed page hangs off-screen is hidden too.
            let hidden = self.osk_height + page_shift_settled;
            let covered = (hidden / self.webview_rect.height()).clamp(0.0, 0.9);
            browser.lift_focus_above(covered);
            self.osk_lift_pending = false;
        }

        // A freshly shown anchored `Area` sizes itself invisibly and asks for a
        // follow-up to paint positioned; without this it waits for a keypress.
        let egui_delay = window.repaint_delay();
        if egui_delay < Duration::MAX {
            self.repaint_delay = Some(self.repaint_delay.map_or(egui_delay, |d| d.min(egui_delay)));
        }
    }

    /// Paints the UI (toolbar over the page) and presents to the window.
    pub fn draw(
        &mut self,
        window: &mut AppWindow,
        page_painted: bool,
    ) -> Option<crate::platform::window::CompositeTiming> {
        // Where the software backend composites the page frame; the GL backend
        // draws it as a texture in the same rect and ignores this.
        let ppp = self.egui_ctx.pixels_per_point();
        let page_at = (
            (self.webview_rect.left() * ppp).round() as i32,
            (self.webview_rect.top() * ppp).round() as i32,
        );
        let timing = window.paint(page_at, page_painted);
        self.repaint_pending = false;
        self.transients_drawn = self.transients_built;
        self.indicators_drawn = self.indicators_built;
        timing
    }
}

/// A point in screen points as the page's own coordinate — only the web view's
/// origin comes off. Both devices end here: the cursor is kept in points and
/// SDL reports pixels, so one conversion too many aims one of them elsewhere.
fn browser_rel((x, y): (f32, f32), webview: egui::Rect) -> (f32, f32) {
    (x - webview.left(), y - webview.top())
}

/// The side of the grid `search` puts Home's field on, if any.
fn search_field(search: HomeSearch) -> Option<FieldAt> {
    match search {
        HomeSearch::Top => Some(FieldAt::Above),
        HomeSearch::Bottom => Some(FieldAt::Below),
        HomeSearch::Off => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{ChromeHidden, browser_rel, egui};

    /// The cursor is kept in points and SDL reports pixels; converting the
    /// cursor twice put a press at the corner into the middle of the page.
    #[test]
    fn the_pad_cursor_and_the_mouse_land_on_the_same_page_pixel() {
        let webview = egui::Rect::from_min_size(egui::pos2(0.0, 33.0), egui::vec2(640.0, 447.0));
        let ppp = 2.0;
        // A point near the bottom-right corner, where the two diverged most.
        let cursor = (636.0, 476.0);
        let mouse_px = (cursor.0 * ppp, cursor.1 * ppp);
        // What the mouse path does before it gets here, and the cursor must not.
        let to_points = |(x, y): (f32, f32)| (x / ppp, y / ppp);
        let from_mouse = browser_rel(to_points(mouse_px), webview);
        assert_eq!(browser_rel(cursor, webview), from_mouse);
        assert_eq!(from_mouse, (636.0, 443.0));
    }

    /// The reasons are separate so that a page dropping fullscreen inside Game
    /// Mode — which it does on every navigation — cannot flash the chrome back.
    #[test]
    fn one_reason_ending_does_not_reveal_the_chrome_while_the_other_holds() {
        let all = ChromeHidden {
            page_fullscreen: true,
            game_mode: true,
            launched: true,
            home: false,
        };
        assert!(all.any());
        assert!(
            ChromeHidden {
                page_fullscreen: false,
                game_mode: false,
                ..all
            }
            .any()
        );
        assert!(
            ChromeHidden {
                page_fullscreen: false,
                launched: false,
                ..all
            }
            .any()
        );
        assert!(
            ChromeHidden {
                game_mode: false,
                launched: false,
                ..all
            }
            .any()
        );
        assert!(!ChromeHidden::default().any());
    }
}
