//! The chrome's theme: its [`Style`] and [`Palette`], read from a theme file
//! (see [`file`]), plus the icon font and egui's visuals. [`set`] switches the
//! theme; [`apply`] installs its fonts and visuals on an egui context, so every
//! `selectable` widget, text selection and link picks the accent up without
//! per-widget styling, and [`apply_visuals`] pushes a new palette alone.

mod color;
mod file;
mod palette;
mod style;

pub use file::{
    check, exists, first_scheme, has_scheme, label, list, scheme_label, schemes, DEFAULT,
    DEFAULT_SCHEME,
};
pub use palette::Palette;
pub use style::{Cursor, Font, Frames, Icons, Logo, Selection, Shadows, Style, Switch, VGA_CELL};

use egui_phosphor::Variant;
use egui_sdl2::egui;
use std::sync::{Mutex, PoisonError, RwLock};

/// A theme as the chrome draws it.
#[derive(Debug, PartialEq)]
struct Theme {
    style: Style,
    palette: Palette,
}

/// The theme in force; [`style`] and [`palette`] read it on every draw.
static CURRENT: RwLock<Option<&'static Theme>> = RwLock::new(None);

/// What [`set`] changed, and the problems with the theme's files.
pub struct Applied {
    pub style: bool,
    pub palette: bool,
    pub problems: Vec<String>,
}

/// Switch to `theme` in its color scheme `scheme`. A live context also needs
/// [`apply`] when the style changed, or [`apply_visuals`] when only the palette did.
pub fn set(theme: &str, scheme: &str) -> Applied {
    let loaded = file::load(theme, scheme);
    let theme = Theme {
        style: loaded.style,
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
    set(DEFAULT, DEFAULT_SCHEME);
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .expect("set stores a theme")
}

/// The style in force.
pub fn style() -> &'static Style {
    &current().style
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
const BOX_UPRIGHT: f32 = 2.0;

/// Box `rect` in the style's frame line, in the palette's frame color; nothing
/// without frames.
pub fn frame_box(painter: &egui::Painter, rect: egui::Rect) {
    if style().frames == Frames::None {
        return;
    }
    let r = rect.shrink2(BOX_INSET);
    let level = |y: f32| egui::Rect::from_x_y_ranges(r.x_range(), y..=y + 1.0);
    let upright = |x: f32| egui::Rect::from_x_y_ranges(x..=x + BOX_UPRIGHT, r.y_range());
    for line in [
        level(r.top()),
        level(r.bottom() - 1.0),
        upright(r.left()),
        upright(r.right() - BOX_UPRIGHT),
    ] {
        painter.rect_filled(line, 0.0, palette().frame);
    }
}

/// Row / section-bar font size shared across the full-screen overlays.
pub const ROW_FONT: f32 = 15.0;

/// The Phosphor weight the chrome icons are drawn in. Bold holds up at the icon
/// sizes a handheld runs; the lighter weights wash out under 20px.
const ICON_VARIANT: Variant = Variant::Bold;

/// Family holding Phosphor's filled weight (see [`icon_fill`]). A named family,
/// not another fallback in `Proportional`: both weights map a glyph to the same
/// code point, so the solid one would shadow the outlined one.
const FILL_FAMILY: &str = "phosphor-fill";

/// The UI's text face. It leads the proportional family, so its metrics set
/// the rows; it maps U+ECE0, so Phosphor's `DOT_OUTLINE` would draw as its
/// glyph instead.
const UI_FONT: &str = "IBMPlexSans-Regular";

/// VGA text mode's face; see [`Font::Vga`].
const VGA_FONT: &str = "PxPlus-IBM-VGA-8x16";

/// The pixel icons, outlined and filled: Phosphor on the VGA face's cell
/// grid, from `tools/pixel-icons.py`.
const PIXEL_ICONS: &str = "PhosphorPixel-Bold";
const PIXEL_ICONS_FILL: &str = "PhosphorPixel-Fill";

/// Icon size for buttons and rows. Phosphor draws its artwork inset in the em
/// box, so an icon needs a few points over the body text to match it optically.
pub const ICON_SIZE: f32 = 15.0;

/// The brand colors the bundled brand SVGs are drawn in, as lowercase `#rrggbb`.
mod drawn {
    use egui_sdl2::egui::Color32;
    pub const BACKGROUND: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
    pub const INK: Color32 = Color32::from_rgb(0xec, 0xec, 0xea);
    pub const ACCENT: Color32 = Color32::from_rgb(0x3f, 0xb8, 0xa0);
    pub const WARM: Color32 = Color32::from_rgb(0xff, 0x8c, 0x69);
    pub const FAR_WAVE: Color32 = Color32::from_rgb(0x26, 0x57, 0x50);
    pub const SUN_TOP: Color32 = Color32::from_rgb(0xff, 0xb8, 0x70);
    pub const MID_WAVE: Color32 = Color32::from_rgb(0x33, 0x88, 0x78);
}

/// `svg` with each of its drawn brand colors swapped for the palette in force's,
/// and its sun, of `sun_diameter` in the SVG's units, moved by the palette's drop.
/// The sun is the group with `id="sun"` and a `translate(x y)` first in its transform.
pub fn recolor_svg(svg: &[u8], sun_diameter: Option<f32>) -> std::borrow::Cow<'_, [u8]> {
    let p = palette();
    let swaps = [
        (drawn::BACKGROUND, p.background),
        (drawn::INK, p.ink),
        (drawn::ACCENT, p.accent),
        (drawn::WARM, p.brand.warm),
        (drawn::FAR_WAVE, p.brand.far_wave),
        (drawn::SUN_TOP, p.brand.sun_top),
        (drawn::MID_WAVE, p.brand.mid_wave),
    ];
    if p.brand.sun_drop == 0.0 && swaps.iter().all(|(from, to)| from == to) {
        return std::borrow::Cow::Borrowed(svg);
    }
    let svg = match sun_diameter {
        Some(d) if p.brand.sun_drop != 0.0 => {
            std::borrow::Cow::Owned(drop_sun(svg, p.brand.sun_drop * d))
        }
        _ => std::borrow::Cow::Borrowed(svg),
    };
    let swaps = swaps.map(|(from, to)| (hex(from), hex(to)));
    // One pass, so a color swapped in is never swapped again.
    let mut out = Vec::with_capacity(svg.len());
    let mut rest: &[u8] = &svg;
    while let Some(at) = rest.iter().position(|&b| b == b'#') {
        out.extend_from_slice(&rest[..at]);
        rest = &rest[at..];
        match swaps
            .iter()
            .find(|(from, _)| rest.starts_with(from.as_bytes()))
        {
            Some((from, to)) => {
                out.extend_from_slice(to.as_bytes());
                rest = &rest[from.len()..];
            }
            None => {
                out.push(b'#');
                rest = &rest[1..];
            }
        }
    }
    out.extend_from_slice(rest);
    std::borrow::Cow::Owned(out)
}

/// `svg` with the sun group's translation moved down by `dy`; unchanged without one.
fn drop_sun(svg: &[u8], dy: f32) -> Vec<u8> {
    const MARK: &str = r#"id="sun" transform="translate("#;
    let text = String::from_utf8_lossy(svg);
    let Some(at) = text.find(MARK).map(|i| i + MARK.len()) else {
        return svg.to_vec();
    };
    let Some(len) = text[at..].find(')') else {
        return svg.to_vec();
    };
    let mut xy = text[at..at + len].split_whitespace().map(str::parse::<f32>);
    let (Some(Ok(x)), Some(Ok(y))) = (xy.next(), xy.next()) else {
        return svg.to_vec();
    };
    format!("{}{x} {}{}", &text[..at], y + dy, &text[at + len..]).into_bytes()
}

/// `color` as SVG writes it: lowercase `#rrggbb`.
fn hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

/// Install the look's fonts and text sizes, the icon font and the palette's
/// visuals (see [`apply_visuals`]).
pub fn apply(ctx: &egui::Context) {
    let style = style();
    let (face, bytes): (&str, &'static [u8]) = match style.font {
        Font::Vga => (
            VGA_FONT,
            include_bytes!("../../../resources/fonts/PxPlus_IBM_VGA_8x16.ttf"),
        ),
        Font::Plex => (
            UI_FONT,
            include_bytes!("../../../resources/fonts/IBMPlexSans-Regular.ttf"),
        ),
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert(face.to_owned(), egui::FontData::from_static(bytes).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, face.to_owned());
    // A face on a cell grid is a monospace one.
    if style.font.cell().is_some() {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, face.to_owned());
    }
    // `add_to_fonts` puts Phosphor *second*: the UI face keeps the family's
    // metrics, and Phosphor still wins the private-use range the emoji faces map.
    egui_phosphor::add_to_fonts(&mut fonts, ICON_VARIANT);
    fonts
        .font_data
        .insert(FILL_FAMILY.to_owned(), Variant::Fill.font_data().into());
    // The UI face leads this family too, so a filled icon lays out identically
    // to the outlined one it swaps with.
    let mut fill = vec![face.to_owned(), FILL_FAMILY.to_owned()];
    if style.icons == Icons::Pixel {
        for (name, bytes) in [
            (
                PIXEL_ICONS,
                &include_bytes!("../../../resources/fonts/PhosphorPixel-Bold.ttf")[..],
            ),
            (
                PIXEL_ICONS_FILL,
                &include_bytes!("../../../resources/fonts/PhosphorPixel-Fill.ttf")[..],
            ),
        ] {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_static(bytes).into());
        }
        // Ahead of Phosphor, which still draws an icon they lack.
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(1, PIXEL_ICONS.to_owned());
        fill.insert(1, PIXEL_ICONS_FILL.to_owned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name(FILL_FAMILY.into()), fill);
    ctx.set_fonts(fonts);
    let defaults = egui::Style::default().text_styles;
    ctx.all_styles_mut(|egui_style| {
        for (text_style, font) in egui_style.text_styles.iter_mut() {
            if let Some(default) = defaults.get(text_style) {
                font.size = text_size(default.size);
            }
        }
    });
    apply_visuals(ctx);
}

/// Put the palette in force onto egui's dark or light theme: its fills, a translucent
/// accent fill behind selected widgets, ringed by the solid accent, plus
/// accent-colored links and caret.
pub fn apply_visuals(ctx: &egui::Context) {
    let p = palette();
    let mut visuals = match p.light {
        true => egui::Visuals::light(),
        false => egui::Visuals::dark(),
    };
    visuals.window_fill = p.window;
    visuals.panel_fill = p.window;
    visuals.widgets.noninteractive.bg_fill = p.window;
    visuals.widgets.noninteractive.weak_bg_fill = p.window;
    visuals.extreme_bg_color = p.field;
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, p.button),
        (&mut visuals.widgets.hovered, p.button_hover),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
    }
    // A low-alpha wash tints the row without swamping the text over it; a bar
    // inverts it instead, solid with no ring.
    let (fill, stroke) = match style().selection {
        Selection::Bar => (p.accent, egui::Stroke::new(0.0, p.on_accent)),
        Selection::Wash => (
            p.accent.linear_multiply(0.30),
            egui::Stroke::new(1.0, p.accent),
        ),
    };
    visuals.selection.bg_fill = fill;
    visuals.selection.stroke = stroke;
    visuals.hyperlink_color = p.accent;
    visuals.text_cursor.stroke.color = p.accent;
    // A blink asks for a frame twice a second, and without a GPU that is a full
    // software rasterization of the chrome (80 ms on a Miyoo).
    visuals.text_cursor.blink = false;
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.fg_stroke.color = p.dim;
    widgets.noninteractive.bg_stroke.color = p.border;
    widgets.inactive.fg_stroke.color = p.icon;
    widgets.hovered.fg_stroke.color = p.text;
    widgets.hovered.bg_stroke.color = p.muted;
    widgets.active.fg_stroke.color = p.text;
    widgets.active.bg_stroke.color = p.text;
    widgets.open.fg_stroke.color = p.text;
    widgets.open.bg_stroke.color = p.border;
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.corner_radius = corner(widget.corner_radius);
    }
    visuals.faint_bg_color = p.surface;
    visuals.code_bg_color = p.field;
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.warn;
    visuals.window_stroke.color = p.hairline;
    visuals.window_corner_radius = corner(visuals.window_corner_radius);
    visuals.menu_corner_radius = corner(visuals.menu_corner_radius);
    ctx.set_visuals(visuals);
}

/// An icon glyph (one of [`egui_phosphor::bold`]'s constants) as widget text at
/// [`ICON_SIZE`]. Callers add color like any other [`egui::RichText`].
pub fn icon(glyph: &str) -> egui::RichText {
    egui::RichText::new(glyph).size(text_size(ICON_SIZE))
}

/// The filled counterpart of [`icon`], for the "on" half of a pair (a saved
/// bookmark against an unsaved one). Takes an [`egui_phosphor::fill`] constant.
pub fn icon_fill(glyph: &str) -> egui::RichText {
    egui::RichText::new(glyph)
        .size(text_size(ICON_SIZE))
        .family(egui::FontFamily::Name(FILL_FAMILY.into()))
}

/// Component-wise sRGB lerp. Fine for a subtle brand tint (no need for linear space).
pub fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Side of the square close button (logical px).
pub const CLOSE_SIZE: f32 = 28.0;

/// A mouse-only close button drawn at `rect`; a gamepad closes the overlay with
/// B instead. `id` must be unique per call site — two overlays can be on screen
/// at once.
pub fn close_button(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id) -> egui::Response {
    let resp = ui.interact(rect, id, egui::Sense::click());
    let hot = resp.hovered();
    let line = if hot {
        palette().accent
    } else {
        palette().control_line
    };
    let ink = if hot {
        palette().accent
    } else {
        palette().control_ink
    };
    let painter = ui.painter();
    painter.rect_stroke(
        rect,
        corner(6.0),
        egui::Stroke::new(1.0, line),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::bold::X,
        egui::FontId::proportional(text_size(ICON_SIZE)),
        ink,
    );
    resp
}
