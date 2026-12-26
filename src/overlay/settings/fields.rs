//! The static config-field table for the settings overlay: every editable
//! [`crate::config::AppConfig`] field as a [`Field`] row. A [`Kind`] bundles the
//! field's presentation with its typed get/set accessors into the config, so
//! adding a setting is adding one row to [`FIELDS`]. The binding list is not
//! here — it's dynamic, behind a [`Kind::Door`] row (see [`super::controls`]).

use super::SettingsSection;
use crate::browser::{PageValue, memory};
use crate::config::{
    AppConfig, Brand, Channel, CornerMode, CursorMode, DrawerOpacity, ExperimentalPreset,
    HintColors, HintTargets, HomeLayout, HomeSearch, HomeSize, HomeSort, LogLevel, MemoryProfile,
    MemoryUse, OskStyle, PadLayout, PageIconMode, PageTheme, Scaling, SelectionMode,
    ShaderResolution, SpaceStyle, StickRole, TabCap, TabLayout, TextureFilter, TextureLimit,
    ToolbarPosition, bounds, js_preset,
};
use crate::overlay::confirm::Ask;
use crate::overlay::drawer::Modes;
use crate::platform::render::shaders;
use crate::ui::theme;

/// How a field is displayed, edited, and reached in a config. `Choice` carries
/// `(label, stored value)` pairs; `Int`/`Float` carry the bounds dpad steps
/// within (so the renderer and the adjust logic share one source of truth for
/// the range). The `get`/`set` fn pointers are the field's only binding to
/// [`AppConfig`].
pub enum Kind {
    Bool {
        get: fn(&AppConfig) -> bool,
        set: fn(&mut AppConfig, bool),
    },
    /// A row that runs something instead of holding a value; a task that wipes
    /// asks first (see [`Task::ask`]).
    Action { task: Task },
    /// A row that opens another screen.
    Door { door: Door },
    /// Free text, typed via the on-screen keyboard (Left/Right does nothing; A
    /// opens it). `get_mut` hands the OSK the draft's own buffer.
    Text {
        get: fn(&AppConfig) -> String,
        get_mut: fn(&mut AppConfig) -> &mut String,
    },
    Choice {
        opts: Opts,
        get: fn(&AppConfig) -> String,
        set: fn(&mut AppConfig, &str),
    },
    Int {
        min: i64,
        max: i64,
        step: i64,
        /// Label shown instead of a bare `0` (e.g. "Unlimited").
        zero: Option<&'static str>,
        /// Label shown at `min` when that step stands for a mode, not a number.
        least: Option<fn(&AppConfig) -> String>,
        get: fn(&AppConfig) -> i64,
        set: fn(&mut AppConfig, i64),
    },
    Float {
        min: f64,
        max: f64,
        step: f64,
        decimals: usize,
        /// Shown in place of the bare number.
        describe: Option<fn(f64) -> String>,
        get: fn(&AppConfig) -> f64,
        set: fn(&mut AppConfig, f64),
    },
}

/// A choice row's `(label, stored value)` pairs.
pub enum Opts {
    Fixed(&'static [(&'static str, &'static str)]),
    /// Listed when stepped; `label` names a value without listing.
    Listed {
        list: fn(&AppConfig) -> Vec<(String, String)>,
        label: fn(&AppConfig, &str) -> String,
    },
}

impl Opts {
    fn list(&self, config: &AppConfig) -> Vec<(String, String)> {
        match self {
            Opts::Fixed(opts) => opts
                .iter()
                .map(|(l, v)| (l.to_string(), v.to_string()))
                .collect(),
            Opts::Listed { list, .. } => list(config),
        }
    }

    fn label(&self, config: &AppConfig, value: &str) -> String {
        match self {
            Opts::Fixed(opts) => opts
                .iter()
                .find(|(_, v)| *v == value)
                .map_or_else(|| value.to_string(), |(l, _)| l.to_string()),
            Opts::Listed { label, .. } => label(config, value),
        }
    }
}

/// `Kind::Bool` over a config path.
macro_rules! flag {
    ($($seg:ident).+) => {
        Kind::Bool {
            get: |c| c.$($seg).+,
            set: |c, v| c.$($seg).+ = v,
        }
    };
}

/// `Kind::Text` over a config `String` path.
macro_rules! text {
    ($($seg:ident).+) => {
        Kind::Text {
            get: |c| c.$($seg).+.clone(),
            get_mut: |c| &mut c.$($seg).+,
        }
    };
}

/// `Kind::Choice` over a `token_enum!` config path (`CHOICES` / `as_str` /
/// `from_value`).
macro_rules! choice {
    ($($seg:ident).+: $ty:ty) => {
        Kind::Choice {
            opts: Opts::Fixed(<$ty>::CHOICES),
            get: |c| c.$($seg).+.as_str().to_string(),
            set: |c, v| c.$($seg).+ = <$ty>::from_value(v),
        }
    };
}

/// `Kind::Int` over a config path (cast to/from its native `$ty`), ranged by a
/// shared [`bounds::IntBounds`]; `step` is the GUI dpad step, the optional
/// trailing label replaces a bare `0`.
macro_rules! int {
    ($($seg:ident).+ as $ty:ty, $b:expr, $step:expr) => {
        int!($($seg).+ as $ty, $b, $step, None)
    };
    ($($seg:ident).+ as $ty:ty, $b:expr, $step:expr, $zero:expr) => {
        Kind::Int {
            min: $b.min,
            max: $b.max,
            step: $step,
            zero: $zero,
            least: None,
            get: |c| c.$($seg).+ as i64,
            set: |c, v| c.$($seg).+ = v as $ty,
        }
    };
}

/// `Kind::Float` over a config path (cast to/from its native `$ty`), ranged by
/// a shared [`bounds::FloatBounds`]; `step` is the GUI dpad step, `decimals`
/// the display precision.
macro_rules! float {
    ($($seg:ident).+ as $ty:ty, $b:expr, $step:expr, $decimals:expr) => {
        float!($($seg).+ as $ty, $b, $step, $decimals, None)
    };
    ($($seg:ident).+ as $ty:ty, $b:expr, $step:expr, $decimals:expr, $describe:expr) => {
        Kind::Float {
            min: $b.min,
            max: $b.max,
            step: $step,
            decimals: $decimals,
            describe: $describe,
            get: |c| c.$($seg).+ as f64,
            set: |c, v| c.$($seg).+ = v as $ty,
        }
    };
}

/// The share of top speed at half the travel past the dead zone.
fn cursor_curve_label(exponent: f64) -> String {
    if exponent <= 1.0 {
        return "Linear".to_string();
    }
    let half = 0.5f64.powf(exponent) * 100.0;
    let decimals = if half < 10.0 { 1 } else { 0 };
    format!("{exponent:.2}, half push {half:.decimals$}%")
}

/// The screen a [`Kind::Door`] row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// The binding list (see [`super::controls`]).
    Bindings,
    /// The search-engine list (see [`super::search_engines`]).
    SearchEngines,
    /// Game Mode's input-map screens, which [`super::Settings::open_door`]
    /// leaves to its caller.
    InputMaps,
}

/// What a [`Kind::Action`] row runs; the app does the work (see
/// [`crate::app`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Wipe history, site data, the HTTP cache, the saved session and the open
    /// tabs. Bookmarks and the settings themselves stay.
    ClearData,
    /// Every settings row and the control bindings back to how they ship. The
    /// user's own content is [`Task::ClearData`]'s business.
    RestoreDefaults,
    /// Show the log files: the system share sheet on Android, their folder elsewhere.
    Logs,
}

impl Task {
    /// The verb shown as the row's value — what the press will do.
    pub fn verb(self) -> &'static str {
        match self {
            Task::ClearData => "Clear",
            Task::RestoreDefaults => "Restore",
            Task::Logs if cfg!(target_os = "android") => "Share",
            Task::Logs => "Open",
        }
    }

    /// What the confirmation popup asks before a task that destroys something;
    /// `None` for one that runs at once.
    pub fn ask(self) -> Option<Ask> {
        match self {
            Task::ClearData => Some(Ask::ClearData),
            Task::RestoreDefaults => Some(Ask::RestoreDefaults),
            Task::Logs => None,
        }
    }
}

/// A row in a settings section. `cat` is its sub-header, drawn only in a section with
/// several (empty: none); `restart` marks a field the running app can't apply
/// live, flagged with `*`.
pub struct Field {
    pub section: SettingsSection,
    pub cat: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub restart: bool,
    /// Also a quick row, in these modes.
    pub quick: Option<Modes>,
    /// The quick row's label, where `label` leans on its sub-header.
    quick_label: Option<&'static str>,
    /// Shown only where this holds.
    shown_if: Option<fn() -> bool>,
    /// The page setting it is, which a page takes only when it loads.
    pub on_load: Option<PageValue>,
}

impl Field {
    const fn quick(mut self, modes: Modes) -> Self {
        self.quick = Some(modes);
        self
    }

    const fn on_load(mut self, value: PageValue) -> Self {
        self.on_load = Some(value);
        self
    }

    const fn shown_if(mut self, when: fn() -> bool) -> Self {
        self.shown_if = Some(when);
        self
    }

    pub fn shown(&self) -> bool {
        self.shown_if.is_none_or(|when| when())
    }

    const fn quick_as(mut self, modes: Modes, label: &'static str) -> Self {
        self.quick_label = Some(label);
        self.quick(modes)
    }

    /// What the row reads as out of its tab.
    pub fn quick_label(&self) -> &'static str {
        self.quick_label.unwrap_or(self.label)
    }
}

/// A switch's state as a row shows it.
pub fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// `kind`'s value in `config` as a row shows it; empty for a row with none.
pub fn value_of(kind: &Kind, config: &AppConfig) -> String {
    match kind {
        Kind::Action { task } => task.verb().to_string(),
        Kind::Door { .. } => String::new(),
        Kind::Bool { get, .. } => on_off(get(config)).to_string(),
        Kind::Text { get, .. } => {
            let t = get(config);
            if t.is_empty() {
                "(default)".to_string()
            } else {
                t
            }
        }
        Kind::Choice { opts, get, .. } => opts.label(config, &get(config)),
        Kind::Int {
            min,
            zero,
            least,
            get,
            ..
        } => {
            let v = get(config);
            match (least, zero) {
                (Some(least), _) if v == *min => least(config),
                (_, Some(label)) if v == 0 => label.to_string(),
                _ => format!("{v}"),
            }
        }
        Kind::Float {
            decimals,
            describe,
            get,
            ..
        } => match describe {
            Some(describe) => describe(get(config)),
            None => format!("{:.*}", decimals, get(config)),
        },
    }
}

/// Step `kind` in `config` by `dx` (-1 left, +1 right): toggle a bool, cycle a
/// choice, or step a number within its bounds. Rows holding no value ignore it.
pub fn step(kind: &Kind, config: &mut AppConfig, dx: i32) {
    match kind {
        Kind::Text { .. } | Kind::Action { .. } | Kind::Door { .. } => {}
        Kind::Bool { get, set } => {
            let v = !get(config);
            set(config, v);
        }
        Kind::Choice { opts, get, set } => {
            let cur = get(config);
            let opts = opts.list(config);
            let n = opts.len() as i32;
            if n == 0 {
                return;
            }
            let idx = opts.iter().position(|(_, v)| *v == cur).unwrap_or(0) as i32;
            let next = (idx + dx).rem_euclid(n) as usize;
            set(config, &opts[next].1);
        }
        Kind::Int {
            min,
            max,
            step,
            get,
            set,
            ..
        } => {
            let v = (get(config) + dx as i64 * step).clamp(*min, *max);
            set(config, v);
        }
        Kind::Float {
            min,
            max,
            step,
            get,
            set,
            ..
        } => {
            let v = (get(config) + dx as f64 * step).clamp(*min, *max);
            set(config, v);
        }
    }
}

/// Whether `kind` holds different values in `a` and `b`; never for a row
/// holding no value.
pub fn differs(kind: &Kind, a: &AppConfig, b: &AppConfig) -> bool {
    match kind {
        Kind::Action { .. } | Kind::Door { .. } => false,
        Kind::Bool { get, .. } => get(a) != get(b),
        Kind::Text { get, .. } | Kind::Choice { get, .. } => get(a) != get(b),
        Kind::Int { get, .. } => get(a) != get(b),
        Kind::Float { get, .. } => get(a) != get(b),
    }
}

/// Set `kind` in `to` to its value in `from`; a row holding no value is left.
pub fn copy_value(kind: &Kind, from: &AppConfig, to: &mut AppConfig) {
    match kind {
        Kind::Action { .. } | Kind::Door { .. } => {}
        Kind::Bool { get, set } => set(to, get(from)),
        Kind::Text { get, get_mut } => *get_mut(to) = get(from),
        Kind::Choice { get, set, .. } => set(to, &get(from)),
        Kind::Int { get, set, .. } => set(to, get(from)),
        Kind::Float { get, set, .. } => set(to, get(from)),
    }
}

/// User-Agent presets: the keywords [`crate::config::BrowserConfig::user_agent`]
/// understands (empty keeps Servo's platform default).
const UA_CHOICES: &[(&str, &str)] = &[
    ("Default", ""),
    ("Desktop", "desktop"),
    ("Mobile", "mobile"),
    ("iOS", "ios"),
];

/// The User-Agent choice — a free `String` in the config, not a `token_enum!`:
/// a value outside [`UA_CHOICES`] shows verbatim and cycles back into the list
/// when adjusted.
const fn ua_kind() -> Kind {
    Kind::Choice {
        opts: Opts::Fixed(UA_CHOICES),
        get: |c| c.browser.user_agent.clone(),
        set: |c, v| c.browser.user_agent = v.to_string(),
    }
}

/// The engine searches go to, picked by name from the user's list.
const SEARCH_ENGINE: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |c| {
            c.browser
                .search_engines
                .iter()
                .map(|e| (e.name.clone(), e.name.clone()))
                .collect()
        },
        label: |_, v| v.to_string(),
    },
    get: |c| c.browser.search_engine.clone(),
    set: |c, v| c.browser.search_engine = v.to_string(),
};

/// The JS preset row's label, which Quick Access finds it by.
pub const JS_PRESET: &str = "JS preset";
/// The page font size row's label, which Quick Access finds it by.
pub const PAGE_FONT_SIZE: &str = "Page font size";

/// The JS engine preset; its options include the user's own.
const JS_PRESETS: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |c| {
            js_preset::all(&c.js_presets)
                .into_iter()
                .map(|(id, _)| (js_preset::label(&id), id))
                .collect()
        },
        label: |_, v| js_preset::label(v),
    },
    get: |c| c.performance.js_preset.clone(),
    set: |c, v| c.performance.js_preset = v.to_string(),
};

/// The page shader; its options include the user's files.
const SHADER: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| shaders::list(),
        label: |_, v| shaders::label(v),
    },
    get: |c| c.game_mode.view.shader.clone(),
    set: |c, v| c.game_mode.view.shader = v.to_string(),
};

/// The chrome's theme; its options include the user's files. A theme without the
/// color scheme in use takes its first.
const THEME: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| theme::list(),
        label: |_, v| theme::label(v),
    },
    get: |c| c.interface.theme.clone(),
    set: |c, v| {
        c.interface.theme = v.to_string();
        if !theme::has_scheme(v, &c.interface.color_scheme) {
            c.interface.color_scheme = theme::first_scheme(v).unwrap_or_default();
        }
    },
};

/// The theme's color scheme, among those the theme in the draft has.
const COLOR_SCHEME: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |c| theme::schemes(&c.interface.theme),
        label: |c, v| theme::scheme_label(&c.interface.theme, v),
    },
    get: |c| c.interface.color_scheme.clone(),
    set: |c, v| c.interface.color_scheme = v.to_string(),
};

/// Page icons: off, in the theme's style or in one of their own.
const PAGE_ICONS: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| {
            let tokens = PageIconMode::CHOICES.iter().map(|(_, token)| *token);
            tokens
                .map(|t| (page_icons_label(t), t.to_string()))
                .collect()
        },
        label: |_, v| page_icons_label(v),
    },
    get: |c| c.interface.page_icons.as_str().to_string(),
    set: |c, v| c.interface.page_icons = PageIconMode::from_value(v),
};

/// How the page icon mode `value` reads: Theme names the theme's own style.
fn page_icons_label(value: &str) -> String {
    let mode = PageIconMode::from_value(value);
    match mode {
        PageIconMode::Theme => {
            let own = PageIconMode::from(theme::own_style().page_icons);
            format!("{} ({})", mode.label(), own.label())
        }
        _ => mode.label().to_string(),
    }
}

/// A choice row's options from a `token_enum!`'s `CHOICES`, each under `label`.
fn listed(choices: &[(&str, &str)], label: fn(&str) -> String) -> Vec<(String, String)> {
    choices
        .iter()
        .map(|(_, token)| (label(token), token.to_string()))
        .collect()
}

/// A Theme value's label, naming what the theme in force sets.
fn theme_own(own: &str) -> String {
    format!("Theme ({own})")
}

/// Corners: the theme's, square or round.
const CORNERS: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| listed(CornerMode::CHOICES, corners_label),
        label: |_, v| corners_label(v),
    },
    get: |c| c.interface.corners.as_str().to_string(),
    set: |c, v| c.interface.corners = CornerMode::from_value(v),
};

/// How the corner mode `value` reads; a theme's rounding between square and
/// round as a percentage of round.
fn corners_label(value: &str) -> String {
    let mode = CornerMode::from_value(value);
    if mode != CornerMode::Theme {
        return mode.label().to_string();
    }
    let share = theme::own_style().corners;
    let own = [CornerMode::Square, CornerMode::Round]
        .into_iter()
        .find(|mode| mode.share() == Some(share))
        .map_or_else(|| percent(share), |mode| mode.label().to_string());
    theme_own(&own)
}

/// Selection: the theme's, a wash or a bar.
const SELECTION: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| listed(SelectionMode::CHOICES, selection_label),
        label: |_, v| selection_label(v),
    },
    get: |c| c.interface.selection.as_str().to_string(),
    set: |c, v| c.interface.selection = SelectionMode::from_value(v),
};

fn selection_label(value: &str) -> String {
    match SelectionMode::from_value(value) {
        SelectionMode::Theme => {
            theme_own(SelectionMode::from(theme::own_style().selection).label())
        }
        mode => mode.label().to_string(),
    }
}

/// The pad cursor: the theme's, a ring or an arrow.
const CURSOR: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| listed(CursorMode::CHOICES, cursor_label),
        label: |_, v| cursor_label(v),
    },
    get: |c| c.interface.cursor.as_str().to_string(),
    set: |c, v| c.interface.cursor = CursorMode::from_value(v),
};

fn cursor_label(value: &str) -> String {
    match CursorMode::from_value(value) {
        CursorMode::Theme => theme_own(CursorMode::from(theme::own_style().cursor).label()),
        mode => mode.label().to_string(),
    }
}

/// The drawer row's step from full opacity down, in percent.
const DRAWER_OPACITY_STEP: u32 = 10;
/// The least opacity the drawer row offers, in percent: below it rows lose to a
/// busy page.
const DRAWER_OPACITY_LEAST: u32 = 60;
/// Percentage points in a whole.
const PERCENT: f32 = 100.0;

/// Drawer opacity: the theme's, or a share of full in steps.
const DRAWER_OPACITY: Kind = Kind::Choice {
    opts: Opts::Listed {
        list: |_| {
            let full = (bounds::DRAWER_OPACITY.max as f32 * PERCENT) as u32;
            let steps = (DRAWER_OPACITY_LEAST..=full)
                .rev()
                .step_by(DRAWER_OPACITY_STEP as usize);
            std::iter::once(DrawerOpacity::THEME.to_string())
                .chain(steps.map(|pct| pct.to_string()))
                .map(|token| (drawer_opacity_label(&token), token))
                .collect()
        },
        label: |_, v| drawer_opacity_label(v),
    },
    get: |c| match c.interface.drawer_opacity {
        DrawerOpacity::Theme => DrawerOpacity::THEME.to_string(),
        DrawerOpacity::Share(share) => format!("{:.0}", share * PERCENT),
    },
    set: |c, v| {
        c.interface.drawer_opacity = match v.parse::<f32>() {
            Ok(pct) => DrawerOpacity::Share(pct / PERCENT),
            Err(_) => DrawerOpacity::Theme,
        }
    },
};

fn drawer_opacity_label(value: &str) -> String {
    match value.parse::<f32>() {
        Ok(pct) => percent(pct / PERCENT),
        Err(_) => theme_own(&percent(theme::own_style().drawer_opacity)),
    }
}

/// `share` of full as a whole percentage.
fn percent(share: f32) -> String {
    format!("{:.0}%", share * PERCENT)
}

/// The Loaded tabs row's step below the least count, standing for [`TabCap::Auto`].
const TABS_AUTO: i64 = bounds::LOADED_TABS.min - 1;

/// Loaded tabs: Auto, then the counts from unlimited up.
const LOADED_TABS: Kind = Kind::Int {
    min: TABS_AUTO,
    max: bounds::LOADED_TABS.max,
    step: 1,
    zero: Some("Unlimited"),
    least: Some(|c| match memory::tab_cap(c) {
        0 => "Auto (Unlimited)".to_string(),
        cap => format!("Auto ({cap})"),
    }),
    get: |c| match c.performance.loaded_tabs {
        TabCap::Auto => TABS_AUTO,
        TabCap::Count(count) => count as i64,
    },
    set: |c, v| {
        c.performance.loaded_tabs = match v {
            TABS_AUTO => TabCap::Auto,
            count => TabCap::Count(count as u32),
        }
    },
};

/// Home's bookmark filter; a tag set in the file shows verbatim and
/// cycles back into the list when adjusted.
const HOME_FILTER: Kind = Kind::Choice {
    opts: Opts::Fixed(crate::data::bookmarks::FILTER_CHOICES),
    get: |c| c.home.bookmarks.filter.clone(),
    set: |c, v| c.home.bookmarks.filter = v.to_string(),
};

/// The Web-features preset choice — derived from the experimental bools (shows
/// "Custom" when they match no preset); picking a preset rewrites all of them
/// (the bools are the source of truth, see [`ExperimentalPreset`]).
const fn web_features_kind() -> Kind {
    Kind::Choice {
        opts: Opts::Fixed(ExperimentalPreset::CHOICES),
        get: |c| {
            ExperimentalPreset::detect(&c.experimental)
                .as_str()
                .to_string()
        },
        set: |c, v| c.experimental = ExperimentalPreset::from_value(v).features(),
    }
}

/// Compact constructor for the [`FIELDS`] table — without it `rustfmt` explodes
/// each `Field` literal across six lines and drowns the table.
const fn f(
    section: SettingsSection,
    cat: &'static str,
    label: &'static str,
    kind: Kind,
    restart: bool,
) -> Field {
    Field {
        section,
        cat,
        label,
        kind,
        restart,
        quick: None,
        quick_label: None,
        shown_if: None,
        on_load: None,
    }
}

use SettingsSection as S;

/// Every editable config field, in display order (grouped by [`SettingsSection`]).
/// The binding list is not here: it is built dynamically behind a door row.
#[rustfmt::skip]
pub(super) static FIELDS: &[Field] = &[
    f(S::Browser,  "Browser",     "Search engine",          SEARCH_ENGINE, false),
    f(S::Browser,  "Browser",     "Search engines",         Kind::Door { door: Door::SearchEngines }, false),
    f(S::Browser,  "Browser",     "User agent",             ua_kind(), false).quick(Modes::Browser).on_load(PageValue::UserAgent),
    f(S::Browser,  "Browser",     "Page zoom",              float!(browser.page_zoom as f32, bounds::PAGE_ZOOM, 0.05, 2), false).quick_as(Modes::Browser, "Zoom"),
    f(S::Browser,  "Browser",     PAGE_FONT_SIZE,           int!(browser.page_font_size as u32, bounds::PAGE_FONT_SIZE, 1), false).quick_as(Modes::Browser, "Font size").on_load(PageValue::FontSize),
    f(S::Browser,  "Browser",     "Page theme",             choice!(browser.page_theme: PageTheme), false).quick(Modes::Browser).on_load(PageValue::PageTheme),
    f(S::Browser,  "Browser",     "Restore tabs",           flag!(browser.restore_tabs), false),
    f(S::Browser,  "Browser",     "Start page",             text!(browser.start_page), false),
    f(S::Browser,  "Browser",     "Keep site data",         flag!(browser.persist_site_data), true),

    f(S::Browser,  "Experimental", "Web features",          web_features_kind(), false),
    f(S::Browser,  "Experimental", "WebGL 2",               flag!(experimental.webgl2), false),
    f(S::Browser,  "Experimental", "WebGPU",                flag!(experimental.webgpu), false),
    f(S::Browser,  "Experimental", "OffscreenCanvas",       flag!(experimental.offscreen_canvas), false),
    f(S::Browser,  "Experimental", "CSS columns",           flag!(experimental.columns), false),
    f(S::Browser,  "Experimental", "Container queries",     flag!(experimental.container_queries), false),
    f(S::Browser,  "Experimental", "Web fonts",              flag!(experimental.fontface), false),
    f(S::Browser,  "Experimental", "IntersectionObserver",  flag!(experimental.intersection_observer), false),
    f(S::Browser,  "Experimental", "IndexedDB",             flag!(experimental.indexeddb), false),
    f(S::Browser,  "Experimental", "StorageManager",        flag!(experimental.storage_manager), false),
    f(S::Browser,  "Experimental", "Adopted stylesheets",   flag!(experimental.adopted_stylesheets), false),
    f(S::Browser,  "Experimental", "Notifications",         flag!(experimental.notification), false),
    f(S::Browser,  "Experimental", "Async clipboard",       flag!(experimental.async_clipboard), false),
    f(S::Browser,  "Experimental", "Permissions",           flag!(experimental.permissions), false),

    f(S::Interface, "Look",       "Theme",                  THEME, false),
    f(S::Interface, "Look",       "Color scheme",           COLOR_SCHEME, false),
    f(S::Interface, "Look",       "Corners",                CORNERS, false),
    f(S::Interface, "Look",       "Selection",              SELECTION, false),
    f(S::Interface, "Look",       "Cursor",                 CURSOR, false),
    f(S::Interface, "Look",       "Drawer opacity",         DRAWER_OPACITY, false),
    f(S::Interface, "Look",       "Page icons",             PAGE_ICONS, false),

    f(S::Interface, "Interface",  "Interface scale",        float!(interface.scale as f32, bounds::SCALE, bounds::SCALE_STEP, 2), false),
    f(S::Interface, "Interface",  "Toolbar position",       choice!(interface.toolbar_position: ToolbarPosition), false),
    f(S::Interface, "Interface",  "Auto-hide toolbar",      flag!(interface.toolbar_autohide), false),
    f(S::Interface, "Interface",  "Button hints",           flag!(interface.button_hints), false),
    f(S::Interface, "Interface",  "Tab layout",             choice!(interface.tab_layout: TabLayout), false),
    f(S::Interface, "Interface",  "Spaces",                 choice!(interface.space_style: SpaceStyle), false),
    f(S::Interface, "Interface",  "Cursor linger (ms)",     int!(interface.cursor_linger_ms as u64, bounds::CURSOR_LINGER_MS, 100), false),

    f(S::Interface, "Home",       "Toolbar",                flag!(home.toolbar), false),
    f(S::Interface, "Home",       "Brand",                  choice!(home.brand: Brand), false),
    f(S::Interface, "Home",       "Search",                 choice!(home.search: HomeSearch), false),
    f(S::Interface, "Home",       "Show",                   HOME_FILTER, false),
    f(S::Interface, "Home",       "Sort",                   choice!(home.bookmarks.sort: HomeSort), false).quick(Modes::Home),
    f(S::Interface, "Home",       "Layout",                 choice!(home.bookmarks.layout: HomeLayout), false).quick(Modes::Home),
    f(S::Interface, "Home",       "Size",                   choice!(home.bookmarks.size: HomeSize), false).quick(Modes::Home),

    f(S::Interface, "Link hints", "Codes",                  flag!(link_hints.codes), false),
    f(S::Interface, "Link hints", "Targets",                choice!(link_hints.targets: HintTargets), false),
    f(S::Interface, "Link hints", "Code colors",            choice!(link_hints.colors: HintColors), false),

    // No sub-header: the door belongs to no group.
    f(S::Controls, "",            "Button bindings",        Kind::Door { door: Door::Bindings }, false),

    f(S::Controls, "Gamepad",     "Gamepad layout",         choice!(controls.pad_layout: PadLayout), false),
    f(S::Controls, "Gamepad",     "Swap A/B and X/Y",       flag!(controls.swap_face_buttons), false),
    f(S::Controls, "Gamepad",     "Stick dead zone",        float!(controls.deadzone as f32, bounds::DEADZONE, 0.05, 2), false),
    f(S::Controls, "Gamepad",     "Trigger threshold",      float!(controls.trigger_threshold as f32, bounds::TRIGGER_THRESHOLD, 0.05, 2), false),
    f(S::Controls, "Gamepad",     "Hold gesture (ms)",      int!(controls.hold_ms as u64, bounds::HOLD_MS, 50), false),
    f(S::Controls, "Gamepad",     "Gamepad rumble",         flag!(controls.haptics), false),

    f(S::Controls, "Cursor & scroll", "D-pad",              choice!(controls.dpad: StickRole), false),
    f(S::Controls, "Cursor & scroll", "Left stick",         choice!(controls.left_stick: StickRole), false),
    f(S::Controls, "Cursor & scroll", "Right stick",        choice!(controls.right_stick: StickRole), false),
    f(S::Controls, "Cursor & scroll", "Cursor speed",       float!(controls.cursor_speed as f32, bounds::CURSOR_SPEED, 50.0, 0), false),
    f(S::Controls, "Cursor & scroll", "Cursor curve",       float!(controls.cursor_curve as f32, bounds::CURSOR_CURVE, 0.25, 2, Some(cursor_curve_label)), false),
    f(S::Controls, "Cursor & scroll", "Scroll speed",       float!(controls.scroll_speed as f32, bounds::SCROLL_SPEED, 100.0, 0), false),
    f(S::Controls, "Cursor & scroll", "Edge scrolling",     flag!(controls.edge_scroll), false),

    f(S::Controls, "Keyboard",    "On-screen keyboard",     choice!(osk.style: OskStyle), false),
    f(S::Controls, "Keyboard",    "Auto-show keyboard",     flag!(osk.auto_show), false),
    #[cfg(target_os = "android")]
    f(S::Controls, "Keyboard",    "System keyboard",        flag!(controls.system_keyboard), false),
    f(S::Controls, "Navigation",  "Stick threshold",        float!(controls.nav_threshold as f32, bounds::NAV_THRESHOLD, 0.05, 2), false),
    f(S::Controls, "Navigation",  "Repeat delay (ms)",      int!(controls.nav_initial_delay_ms as u64, bounds::NAV_INITIAL_DELAY_MS, 50), false),
    f(S::Controls, "Navigation",  "Repeat rate (ms)",       int!(controls.nav_repeat_ms as u64, bounds::NAV_REPEAT_MS, 10), false),

    // No sub-header: the door belongs to no group.
    f(S::GameMode, "",            "Input map",              Kind::Door { door: Door::InputMaps }, false),

    f(S::GameMode, "Picture",     "Scaling",                choice!(game_mode.view.scaling: Scaling), false).quick(Modes::Game),
    f(S::GameMode, "Picture",     "Shader",                 SHADER, false).shown_if(crate::platform::window::page_shaders).quick(Modes::Game),
    f(S::GameMode, "Picture",     "Shader resolution",      choice!(game_mode.view.shader_resolution: ShaderResolution), false).quick(Modes::Game),
    f(S::GameMode, "Picture",     "Cursor",                 flag!(game_mode.view.cursor), false).quick(Modes::Game),

    f(S::GameMode, "Compatibility", "Texture limit",        choice!(game_mode.view.texture_limit: TextureLimit), false),
    f(S::GameMode, "Compatibility", "Texture filter",       choice!(game_mode.view.texture_filter: TextureFilter), false),
    f(S::GameMode, "Compatibility", "Game patches",         flag!(game_mode.patches), false),

    f(S::Content,  "History",     "Record history",         flag!(history.enabled), false),
    f(S::Content,  "History",     "Max entries",            int!(history.max_entries as usize, bounds::HISTORY_MAX, 5), false),
    f(S::Content,  "Ad blocker",  "Enabled",                flag!(adblock.enabled), false).quick_as(Modes::Browser, "Ad blocker").on_load(PageValue::AdBlocker),
    f(S::Content,  "Ad blocker",  "Update every (days)",    int!(adblock.update_days as u64, bounds::ADBLOCK_UPDATE_DAYS, 1), false),
    f(S::Content,  "Privacy",     "Clean links",            flag!(privacy.clean_links), false),

    f(S::Content, "Data saving", "Block images",         flag!(data_saving.block_images), false),
    f(S::Content, "Data saving", "Block audio/video",    flag!(data_saving.block_media), false),
    f(S::Content, "Data saving", "Block web fonts",      flag!(data_saving.block_fonts), false),
    f(S::Content, "Data saving", "Max images/page",      int!(data_saving.max_images_per_page as usize, bounds::IMAGES_PER_PAGE, 8, Some("Unlimited")), false),

    f(S::Content, "Audio",       "Audio output",         flag!(audio.enabled), true),
    f(S::Content, "Audio",       "Max decode seconds",   int!(audio.max_decode_seconds as u32, bounds::DECODE_SECONDS, 30, Some("Unlimited")), true),
    f(S::Content, "Video",       "Video playback",       flag!(video.enabled), true),

    f(S::System,   "Performance", "Memory profile",          choice!(performance.memory_profile: MemoryProfile), true),
    f(S::System,   "Performance", "Loaded tabs",            LOADED_TABS, false),
    f(S::System,   "Performance", "Layout threads (0=auto)", int!(performance.layout_threads as u32, bounds::LAYOUT_THREADS, 1), true),
    f(S::System,   "Performance", "Worker pool max (0=auto)", int!(performance.worker_pool_max as u32, bounds::WORKER_POOL_MAX, 1), true),
    f(S::System,   "Performance", "CPU boost on load",       flag!(performance.cpu_boost_on_load), false),
    f(S::System,   "Performance", "Swap tuning",             flag!(performance.swap_tuning), true),
    f(S::System,   "Performance", "Memory guard",            flag!(performance.memory_guard), false),
    f(S::System,   "Performance", "Memory guard floor (MB)", int!(performance.memory_guard_floor_mb as u32, bounds::MEMORY_GUARD_FLOOR_MB, 16, Some("Auto")), true),
    f(S::System,   "Performance", "Memory guard pressure (%)", int!(performance.memory_guard_pressure as u32, bounds::MEMORY_GUARD_PRESSURE, 5, Some("Off")), true),
    f(S::System,   "Performance", "HTTP disk cache (MB)",    int!(performance.http_disk_cache_mb as u32, bounds::HTTP_DISK_CACHE_MB, 8, Some("Off")), true),
    f(S::System,   "Performance", "Frame cap (fps)",        int!(performance.max_fps as u32, bounds::MAX_FPS, 5, Some("Uncapped")), false),
    f(S::System,   "Performance", "WebGL",                  flag!(performance.webgl), true),
    f(S::System,   "Performance", JS_PRESET,                JS_PRESETS, false).quick(Modes::Tab).on_load(PageValue::JsPreset),
    f(S::System,   "Display",     "Window width",           int!(display.width as u32, bounds::WIDTH, 16), true),
    f(S::System,   "Display",     "Window height",          int!(display.height as u32, bounds::HEIGHT, 16), true),
    f(S::System,   "Display",     "Use OpenGL ES",          flag!(display.use_gles), true),
    f(S::System,   "Downloads",   "Save folder",            text!(downloads.dir), true),
    f(S::System,   "Data",        "Clear browsing data",    Kind::Action { task: Task::ClearData }, false),
    f(S::System,   "Updates",     "Update channel",         choice!(update.channel: Channel), false),
    f(S::System,   "Updates",     "Auto-check on startup",  flag!(update.auto_check), false),
    f(S::System,   "Diagnostics", "Log level",              choice!(debug.log_level: LogLevel), false),
    f(S::System,   "Diagnostics", "Logs",                   Kind::Action { task: Task::Logs }, false).shown_if(crate::logging::has_file),
    f(S::System,   "Diagnostics", "Memory use",             choice!(debug.memory_use: MemoryUse), false),
    // Last row: it rewrites every other one.
    f(S::System,   "Reset",       "Restore all defaults",   Kind::Action { task: Task::RestoreDefaults }, true),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_curve_reads_as_its_speed_at_half_push() {
        assert_eq!(cursor_curve_label(1.0), "Linear");
        assert_eq!(cursor_curve_label(2.0), "2.00, half push 25%");
        assert_eq!(cursor_curve_label(6.0), "6.00, half push 1.6%");
    }

    /// A step shows as a difference, and copying the value back takes it away.
    #[test]
    fn a_copied_value_differs_no_more() {
        let base = AppConfig::default();
        for field in FIELDS {
            let mut stepped = base.clone();
            step(&field.kind, &mut stepped, 1);
            let shown = value_of(&field.kind, &stepped) != value_of(&field.kind, &base);
            assert_eq!(
                differs(&field.kind, &stepped, &base),
                shown,
                "{}",
                field.label
            );
            let mut copy = base.clone();
            copy_value(&field.kind, &stepped, &mut copy);
            assert!(!differs(&field.kind, &copy, &stepped), "{}", field.label);
        }
    }

    /// A label names one row per tab; a repeat is a row listed twice.
    #[test]
    fn labels_are_unique_within_a_tab() {
        for (i, a) in FIELDS.iter().enumerate() {
            for b in &FIELDS[i + 1..] {
                let same_tab = a.section == b.section;
                assert!(!(same_tab && a.label == b.label), "{}", a.label);
            }
        }
    }

    /// Every accessor pair reads back what it wrote — catches a `get`/`set`
    /// wired to different config spots.
    #[test]
    fn accessors_roundtrip() {
        for field in FIELDS {
            let mut c = AppConfig::default();
            match &field.kind {
                // No accessors to check — these rows hold no config value.
                Kind::Action { .. } | Kind::Door { .. } => {}
                Kind::Bool { get, set } => {
                    for v in [true, false] {
                        set(&mut c, v);
                        assert_eq!(get(&c), v, "{}", field.label);
                    }
                }
                Kind::Text { get, get_mut } => {
                    *get_mut(&mut c) = "roundtrip".to_string();
                    assert_eq!(get(&c), "roundtrip", "{}", field.label);
                }
                Kind::Choice { opts, get, set } => {
                    let opts = opts.list(&c);
                    assert!(!opts.is_empty(), "{}", field.label);
                    for (_, token) in &opts {
                        set(&mut c, token);
                        assert_eq!(get(&c), *token, "{}", field.label);
                    }
                }
                Kind::Int {
                    min, max, get, set, ..
                } => {
                    for v in [*min, *max] {
                        set(&mut c, v);
                        assert_eq!(get(&c), v, "{}", field.label);
                    }
                }
                Kind::Float {
                    min, max, get, set, ..
                } => {
                    for v in [*min, *max] {
                        set(&mut c, v);
                        let got = get(&c);
                        assert!((got - v).abs() < 1e-3, "{}: {got} != {v}", field.label);
                    }
                }
            }
        }
    }
}
