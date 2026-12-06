//! The palette in force as egui's own visuals.

use super::{corner, palette, style, Selection};
use egui_sdl2::egui;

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
