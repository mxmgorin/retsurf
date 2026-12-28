//! The chrome's theme: its [`Style`] and [`Palette`], read from a theme file
//! (see [`file`]), plus the icon font and egui's visuals. [`set`] switches the
//! theme; [`apply`] installs its fonts and visuals on an egui context, so every
//! `selectable` widget, text selection and link picks the accent up without
//! per-widget styling, and [`apply_visuals`] pushes a new palette alone.

mod color;
mod file;
mod fonts;
mod palette;
mod style;
mod visuals;

pub use color::{contrast, mix};
pub use file::{
    DEFAULT, DEFAULT_SCHEME, check, exists, first_scheme, has_scheme, label, list, scheme_label,
    schemes,
};
pub use fonts::{ICON_SIZE, brand_icons, icon, icon_fill};
pub use palette::{Palette, TEXT_CONTRAST};
pub use style::{
    Cursor, Font, Frames, Icons, Logo, PageIconStyle, Selection, Shadows, Style, Switch, VGA_CELL,
};
pub use visuals::apply_visuals;

use egui_sdl2::egui;
use std::sync::{Mutex, PoisonError, RwLock};

/// A theme as the chrome draws it.
#[derive(Debug, PartialEq)]
struct Theme {
    /// The theme's style under the user's overrides.
    style: Style,
    /// The style the theme sets.
    own: Style,
    palette: Palette,
}

/// The user's choices that win over a theme's style.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overrides {
    pub corners: Option<f32>,
    pub selection: Option<Selection>,
    pub cursor: Option<Cursor>,
    pub drawer_opacity: Option<f32>,
    pub page_icons: Option<PageIconStyle>,
}

/// The theme in force; [`style`] and [`palette`] read it on every draw.
static CURRENT: RwLock<Option<&'static Theme>> = RwLock::new(None);

/// What [`set`] changed, and the problems with the theme's files.
pub struct Applied {
    pub style: bool,
    pub palette: bool,
    pub problems: Vec<String>,
}

/// Switch to `theme` in its color scheme `scheme`, `overrides` over its style.
/// A live context also needs [`apply`] when the style changed, or
/// [`apply_visuals`] when only the palette did.
pub fn set(theme: &str, scheme: &str, overrides: Overrides) -> Applied {
    let loaded = file::load(theme, scheme);
    let mut style = loaded.style.clone();
    let Overrides {
        corners,
        selection,
        cursor,
        drawer_opacity,
        page_icons,
    } = overrides;
    style.corners = corners.unwrap_or(style.corners);
    style.selection = selection.unwrap_or(style.selection);
    style.cursor = cursor.unwrap_or(style.cursor);
    style.drawer_opacity = drawer_opacity.unwrap_or(style.drawer_opacity);
    style.page_icons = page_icons.unwrap_or(style.page_icons);
    let theme = Theme {
        style,
        own: loaded.style,
        palette: loaded.palette,
    };
    let mut current = CURRENT.write().unwrap_or_else(PoisonError::into_inner);
    let (style, palette) = match *current {
        Some(old) => (old.style != theme.style, old.palette != theme.palette),
        None => (true, true),
    };
    if style || palette {
        *current = Some(intern(theme));
    }
    Applied {
        style,
        palette,
        problems: loaded.problems,
    }
}

/// `theme` for the rest of the run: draws hold its colors across frames. Each
/// distinct theme is stored once, however often it is switched back to.
fn intern(theme: Theme) -> &'static Theme {
    static SEEN: Mutex<Vec<&'static Theme>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = seen.iter().find(|known| ***known == theme) {
        return known;
    }
    let theme: &'static Theme = Box::leak(Box::new(theme));
    seen.push(theme);
    theme
}

fn current() -> &'static Theme {
    if let Some(theme) = *CURRENT.read().unwrap_or_else(PoisonError::into_inner) {
        return theme;
    }
    set(DEFAULT, DEFAULT_SCHEME, Overrides::default());
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .expect("set stores a theme")
}

/// The style in force.
pub fn style() -> &'static Style {
    &current().style
}

/// The style the theme in force sets, before the user's overrides.
pub fn own_style() -> &'static Style {
    &current().own
}

/// The colors in force.
pub fn palette() -> &'static Palette {
    &current().palette
}

/// The cell grid the face in force draws crisp on, if it has one.
pub fn cell() -> Option<egui::Vec2> {
    style().font.cell()
}

/// `radius` as the style draws it: scaled by its corners.
pub fn corner(radius: impl Into<egui::CornerRadius>) -> egui::CornerRadius {
    let radius = radius.into();
    let share = style().corners;
    if share == 1.0 {
        return radius;
    }
    let scale = |r: u8| (r as f32 * share).round() as u8;
    egui::CornerRadius {
        nw: scale(radius.nw),
        ne: scale(radius.ne),
        sw: scale(radius.sw),
        se: scale(radius.se),
    }
}

/// Paint a disc of `radius` at `center`; under partial corners, a square rounded
/// by [`corner`].
pub fn disc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    fill: egui::Color32,
    stroke: egui::Stroke,
) {
    if style().corners == 1.0 {
        painter.circle(center, radius, fill, stroke);
        return;
    }
    let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(2.0 * radius));
    painter.rect(rect, corner(radius), fill, stroke, egui::StrokeKind::Inside);
}

/// `color` as ink on a selected row: on a solid selection bar what sits on it
/// takes the bar's own ink.
pub fn ink(selected: bool, color: egui::Color32) -> egui::Color32 {
    match selected && style().selection == Selection::Bar {
        true => palette().on_accent,
        false => color,
    }
}

/// Ink of what has nothing to do now; on a selected row lifted until it reads
/// over the selection.
pub fn muted_ink(selected: bool) -> egui::Color32 {
    match selected {
        false => palette().disabled,
        true => muted_on_selection(palette(), style().selection),
    }
}

/// `p`'s muted ink lifted until it reads over the fill of the `selection` look.
fn muted_on_selection(p: &Palette, selection: Selection) -> egui::Color32 {
    let over = visuals::selection_on_panel(p, selection);
    color::lift(p.disabled, over, palette::CONTROL_CONTRAST)
}

/// The size text set at `size` draws at: as given, or on a face's cell grid the
/// largest whole multiple of the cell height within it, one cell at least.
pub fn text_size(size: f32) -> f32 {
    match cell() {
        Some(cell) => (size / cell.y).floor().max(1.0) * cell.y,
        None => size,
    }
}

/// The floating card (modal prompt, update notice, the drawers): one frame, so
/// they read as the same surface. Hard shadows cast [`HARD_SHADOW`]; the caller
/// boxes it with [`frame_box`].
pub fn card_frame() -> egui::Frame {
    let frame = egui::Frame::default()
        .fill(palette().panel)
        .corner_radius(corner(10.0))
        .inner_margin(14.0);
    match style().shadows {
        Shadows::Hard => frame.shadow(HARD_SHADOW),
        Shadows::Soft => frame.stroke(egui::Stroke::new(1.0, palette().hairline)),
    }
}

/// A hard shadow: one VGA cell across and half a cell down, as text mode darkens
/// the cells beside a window.
pub const HARD_SHADOW: egui::Shadow = egui::Shadow {
    offset: [VGA_CELL.x as i8, VGA_CELL.x as i8],
    blur: 0,
    spread: 0,
    color: egui::Color32::from_black_alpha(110),
};

/// A frame line's inset from its box's edge, across and down. The upright lines
/// are [`BOX_UPRIGHT`] wide, the level ones a point, as the VGA face draws them.
const BOX_INSET: egui::Vec2 = egui::vec2(3.0, 5.0);
pub const BOX_UPRIGHT: f32 = 2.0;

/// Box `rect` in the style's frame line, in the palette's frame color; nothing
/// without frames.
/// Dividers marked inside run on to the uprights.
pub fn frame_box(painter: &egui::Painter, rect: egui::Rect) {
    if style().frames == Frames::None {
        return;
    }
    let r = rect.shrink2(BOX_INSET);
    let level = |y: f32| egui::Rect::from_x_y_ranges(r.x_range(), y..=y + 1.0);
    let upright = |x: f32| egui::Rect::from_x_y_ranges(x..=x + BOX_UPRIGHT, r.y_range());
    let mut lines = vec![
        level(r.top()),
        level(r.bottom() - 1.0),
        upright(r.left()),
        upright(r.right() - BOX_UPRIGHT),
    ];
    lines.extend(take_dividers(painter, r).map(|d| level(d.top())));
    for line in lines {
        painter.rect_filled(line, 0.0, palette().frame);
    }
}

/// [`frame_box`] with its lines on `rect`'s edge.
pub fn frame_edge(painter: &egui::Painter, rect: egui::Rect) {
    frame_box(painter, rect.expand2(BOX_INSET));
}

/// A divider as drawn, for the [`frame_box`] around it.
#[derive(Clone)]
struct Divider {
    pass: u64,
    layer: egui::LayerId,
    line: egui::Rect,
}

/// Where the dividers marked this pass wait for their [`frame_box`].
fn dividers_id() -> egui::Id {
    egui::Id::unique("frame_dividers")
}

/// Mark a divider `line` just drawn, for the [`frame_box`] drawn around it later
/// in the pass to run on to its uprights; nothing without frames.
pub fn mark_divider(ui: &egui::Ui, line: egui::Rect) {
    if style().frames == Frames::None {
        return;
    }
    // A line scrolled out of sight stays unseen.
    let line = line.intersect(ui.clip_rect());
    if !line.is_positive() {
        return;
    }
    let pass = ui.ctx().cumulative_pass_nr();
    let layer = ui.layer_id();
    ui.ctx().data_mut(|d| {
        let marked = d.get_temp_mut_or_default::<Vec<Divider>>(dividers_id());
        marked.retain(|d| d.pass == pass);
        marked.push(Divider { pass, layer, line });
    });
}

/// Take the dividers marked this pass on `painter`'s layer inside `r`; returns their lines.
fn take_dividers(painter: &egui::Painter, r: egui::Rect) -> impl Iterator<Item = egui::Rect> {
    let pass = painter.ctx().cumulative_pass_nr();
    let layer = painter.layer_id();
    let inside = |d: &Divider| d.layer == layer && r.contains(d.line.center());
    let taken: Vec<Divider> = painter.ctx().data_mut(|d| {
        let marked = d.get_temp_mut_or_default::<Vec<Divider>>(dividers_id());
        marked.retain(|d| d.pass == pass);
        let (taken, rest) = marked.drain(..).partition(inside);
        *marked = rest;
        taken
    });
    taken.into_iter().map(|d| d.line)
}

/// Row / section-bar font size shared across the full-screen overlays.
pub const ROW_FONT: f32 = 15.0;

/// Install the look's fonts and text sizes, the icon font and the palette's
/// visuals (see [`apply_visuals`]).
pub fn apply(ctx: &egui::Context) {
    fonts::install(ctx);
    apply_visuals(ctx);
}
