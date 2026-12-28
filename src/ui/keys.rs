//! Buttons and keys named on screen, each drawn as a cap so it reads apart
//! from the words around it, solid or, in a button hint, a ring: a circle for a
//! one-glyph name, a pill for a longer one. Button-hint rows share one measure,
//! so a row is laid out before it is drawn.

use super::theme::{cell, corner, palette, style, text_size};
use egui_sdl2::egui;
use egui_sdl2::egui::emath::GuiRounding as _;

/// Type size of a button-hint row.
pub(super) const BUTTON_HINT_FONT: f32 = 13.0;
/// Space between one button hint and the next.
const BUTTON_HINT_GAP: f32 = 16.0;
/// Space between a cap and what it is next to.
pub(super) const CAP_GAP: f32 = 5.0;
/// A cap's height, as a share of its label's type size.
const CAP_HEIGHT: f32 = 1.15;
/// The line of a ring cap.
const RING_W: f32 = 1.0;
/// Space between one button hint and the next on a [`pinned_button_hints`] line.
const PINNED_HINT_GAP: f32 = 2.0 * CAP_GAP;
/// A pill's inner margin across, as a share of its label's type size.
const PILL_MARGIN: f32 = 0.35;
/// A cap label's size, as a share of the size asked for.
const CAP_FONT: f32 = 0.78;

/// The shoulders that step a section or a filter.
pub(super) const SHOULDERS: [&str; 2] = ["L1", "R1"];

/// One button or key as a cap, its label at `size`.
pub(super) fn key_cap(ui: &mut egui::Ui, key: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(cap_size(ui, key, size), egui::Sense::hover());
    paint_cap(ui, rect, key, size, palette().cap);
}

/// `key` as a cap of `fill` over `rect`, which [`cap_size`] sized; its label at
/// `size` in the screen's background colour.
pub(super) fn paint_cap(
    ui: &egui::Ui,
    rect: egui::Rect,
    key: &str,
    size: f32,
    fill: egui::Color32,
) {
    let line = egui::Stroke::NONE;
    paint_cap_in(ui, rect, key, size, fill, line, palette().background);
}

/// `key` as a ring cap over `rect`, which [`cap_size`] sized; ring and label at
/// `size` in the dim text colour.
pub(super) fn paint_ring_cap(ui: &egui::Ui, rect: egui::Rect, key: &str, size: f32) {
    let dim = palette().dim;
    let ring = egui::Stroke::new(RING_W, dim);
    paint_cap_in(ui, rect, key, size, egui::Color32::TRANSPARENT, ring, dim);
}

/// `key` as a cap of `fill` within a `line` over `rect`, which [`cap_size`]
/// sized; its label at `size` in `label_color`.
fn paint_cap_in(
    ui: &egui::Ui,
    rect: egui::Rect,
    key: &str,
    size: f32,
    fill: egui::Color32,
    line: egui::Stroke,
    label_color: egui::Color32,
) {
    let painter = ui.painter();
    let radius = rect.height() / 2.0;
    match is_round(key) && style().corners == 1.0 {
        true => painter.circle(rect.center(), radius - line.width / 2.0, fill, line),
        false => painter.rect(rect, corner(radius), fill, line, egui::StrokeKind::Inside),
    };
    if cell().is_none() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            key,
            cap_font(size),
            label_color,
        );
        return;
    }
    // A cell face leaves blank rows and a column in its cell: centre the ink.
    let label = cap_label(ui, key, size);
    let at = rect.center() - ink(&label).center().to_vec2();
    painter.galley_with_override_text_color(
        at.round_to_pixels(painter.pixels_per_point()),
        label,
        label_color,
    );
}

/// A cap's label type at `size`.
fn cap_font(size: f32) -> egui::FontId {
    egui::FontId::proportional(text_size(size * CAP_FONT))
}

/// `key` laid out as a cap's label at `size`.
fn cap_label(ui: &egui::Ui, key: &str, size: f32) -> std::sync::Arc<egui::Galley> {
    ui.painter()
        .layout_no_wrap(key.to_owned(), cap_font(size), palette().background)
}

/// The box `galley`'s glyphs ink, in its own coordinates; all of it when nothing inks.
pub(super) fn ink(galley: &egui::Galley) -> egui::Rect {
    galley
        .rows
        .iter()
        .flat_map(|row| row.glyphs.iter().map(move |glyph| (row.pos, glyph)))
        .filter(|(_, glyph)| !glyph.uv_rect.is_nothing())
        .map(|(row, glyph)| {
            let min = row + glyph.pos.to_vec2() + glyph.uv_rect.offset;
            egui::Rect::from_min_size(min, glyph.uv_rect.size)
        })
        .reduce(egui::Rect::union)
        .unwrap_or(galley.rect)
}

/// A one-glyph label gets a circle.
fn is_round(key: &str) -> bool {
    key.chars().count() == 1
}

/// The size [`key_cap`] takes.
pub(super) fn cap_size(ui: &egui::Ui, key: &str, size: f32) -> egui::Vec2 {
    if let Some(cell) = cell() {
        let label = cap_label(ui, key, size);
        // Half a cell of air either side, a face pixel less where it would split unevenly.
        let px = text_size(size * CAP_FONT) / cell.y;
        let air = label.size().x + cell.x - ink(&label).width();
        let trim = if (air / px).round() as i32 % 2 == 1 {
            px
        } else {
            0.0
        };
        return egui::vec2(label.size().x + cell.x - trim, text_size(size));
    }
    let height = size * CAP_HEIGHT;
    let width = match is_round(key) {
        true => height,
        false => (text_width(ui, key, size * CAP_FONT) + 2.0 * size * PILL_MARGIN).max(height),
    };
    egui::vec2(width, height)
}

/// The D-pad's axes as one cap each: up with down, then left with right.
pub(super) fn dpad_caps() -> (String, String) {
    use egui_phosphor::bold::{CARET_DOWN, CARET_LEFT, CARET_RIGHT, CARET_UP};
    (
        format!("{CARET_UP}{CARET_DOWN}"),
        format!("{CARET_LEFT}{CARET_RIGHT}"),
    )
}

/// A button hint: the caps of what does it, then what it does. No caps is a note.
pub(super) type ButtonHint<'a> = (&'a [&'a str], &'a str);

/// A row of button hints, wrapping where the width runs out.
pub(super) fn button_hint_row(ui: &mut egui::Ui, hints: &[ButtonHint]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(CAP_GAP, CAP_GAP);
        for (i, hint) in hints.iter().enumerate() {
            if i > 0 {
                ui.add_space(BUTTON_HINT_GAP - CAP_GAP);
            }
            add_button_hint(ui, hint);
        }
    });
}

/// `hints` in lines centred across `width`, broken between hints and never
/// inside one; returns the height they took.
pub(super) fn centered_button_hints(ui: &mut egui::Ui, hints: &[ButtonHint], width: f32) -> f32 {
    let widths: Vec<f32> = hints
        .iter()
        .map(|hint| button_hint_width(ui, hint))
        .collect();
    let mut lines: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, &w) in widths.iter().enumerate() {
        if i > start && used + BUTTON_HINT_GAP + w > width {
            lines.push(start..i);
            (start, used) = (i, w);
        } else {
            used += if i == start { w } else { BUTTON_HINT_GAP + w };
        }
    }
    if start < hints.len() {
        lines.push(start..hints.len());
    }
    let top = ui.cursor().top();
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = CAP_GAP;
        for line in lines {
            let gaps = BUTTON_HINT_GAP * line.len().saturating_sub(1) as f32;
            let line_w = widths[line.clone()].iter().sum::<f32>() + gaps;
            ui.allocate_ui_with_layout(
                egui::vec2(line_w, 0.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = CAP_GAP;
                    for (i, hint) in hints[line].iter().enumerate() {
                        if i > 0 {
                            ui.add_space(BUTTON_HINT_GAP - CAP_GAP);
                        }
                        add_button_hint(ui, hint);
                    }
                },
            );
        }
    });
    ui.cursor().top() - top
}

/// One button hint's caps as rings, then its words, which never wrap.
fn add_button_hint(ui: &mut egui::Ui, (keys, action): &ButtonHint) {
    for key in *keys {
        let size = cap_size(ui, key, BUTTON_HINT_FONT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        paint_ring_cap(ui, rect, key, BUTTON_HINT_FONT);
    }
    let text = egui::RichText::new(*action)
        .color(palette().dim)
        .size(text_size(BUTTON_HINT_FONT));
    ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
}

/// The width [`add_button_hint`] takes.
fn button_hint_width(ui: &egui::Ui, (keys, action): &ButtonHint) -> f32 {
    let caps: f32 = keys
        .iter()
        .map(|key| cap_size(ui, key, BUTTON_HINT_FONT).x + CAP_GAP)
        .sum();
    caps + text_width(ui, action, BUTTON_HINT_FONT)
}

fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    let font = egui::FontId::proportional(text_size(size));
    ui.fonts_mut(|f| {
        f.layout_no_wrap(text.to_string(), font, palette().dim)
            .size()
            .x
    })
}

/// A line of button hints as it is laid out.
pub(super) enum HintLine<'a> {
    /// `back` leading, `main` trailing and `rest` beside it, as
    /// [`pinned_button_hints`] lays them.
    Pinned {
        back: ButtonHint<'a>,
        rest: Vec<ButtonHint<'a>>,
        main: Option<ButtonHint<'a>>,
    },
    /// Centred, broken between hints where the width runs out.
    Centred(Vec<ButtonHint<'a>>),
}

impl HintLine<'_> {
    /// Lay the line out `width` wide.
    pub(super) fn show(&self, ui: &mut egui::Ui, width: f32) {
        match self {
            HintLine::Pinned { back, rest, main } => {
                pinned_button_hints(ui, *back, rest, *main, width)
            }
            HintLine::Centred(hints) => {
                centered_button_hints(ui, hints, width);
            }
        }
    }
}

/// The height of a line of button hints.
pub(super) fn button_hint_line_h(ui: &egui::Ui) -> f32 {
    let font = egui::FontId::proportional(text_size(BUTTON_HINT_FONT));
    ui.fonts_mut(|f| f.row_height(&font))
        .max(BUTTON_HINT_FONT * CAP_HEIGHT)
}

/// One line `width` wide: `back` pinned to its leading edge, `main` to its
/// trailing one and `rest` beside `main`, dropping from the end of `rest` where
/// room runs out; the line's height is the same whatever the hints.
pub(super) fn pinned_button_hints(
    ui: &mut egui::Ui,
    back: ButtonHint,
    rest: &[ButtonHint],
    main: Option<ButtonHint>,
    width: f32,
) {
    let line_h = button_hint_line_h(ui);
    let back_w = button_hint_width(ui, &back);
    // Each hint after `back` with the gap before it.
    let trailing_w = |shown: usize| -> f32 {
        let hints = rest[..shown].iter().chain(main.as_ref());
        hints
            .map(|hint| PINNED_HINT_GAP + button_hint_width(ui, hint))
            .sum()
    };
    let mut shown = rest.len();
    while shown > 0 && back_w + trailing_w(shown) > width {
        shown -= 1;
    }
    let free = (width - back_w - trailing_w(shown)).max(0.0);
    ui.allocate_ui_with_layout(
        egui::vec2(width, line_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(egui::vec2(width, line_h));
            ui.spacing_mut().item_spacing.x = CAP_GAP;
            add_button_hint(ui, &back);
            ui.add_space(free);
            for hint in rest[..shown].iter().chain(main.as_ref()) {
                ui.add_space(PINNED_HINT_GAP - CAP_GAP);
                add_button_hint(ui, hint);
            }
        },
    );
}
