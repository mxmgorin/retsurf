//! Rendering of the on-screen keyboard (state and input handling live in
//! [`crate::overlay::osk`]).

use super::theme::{corner, palette, text_size};
use crate::app::command::{AppCommand, InputCommand};
use crate::config::PadLayout;
use crate::overlay::osk::{Key, Osk, OskCommand};
use egui_sdl2::egui;

mod wheel;

const KEY_W: f32 = 36.0;
const KEY_H: f32 = 38.0;
const KEY_GAP: f32 = 4.0;
const KEY_RADIUS: f32 = 6.0;

/// Tab, Caps, Backspace, Lang, Clear, Hide — and the cap on a named key.
const WIDE_W: f32 = 54.0;

/// What every row spans: the top row's thirteen characters and its Backspace.
/// The other rows are sized by hand to match, and a short one centres in it.
const ROW_SPAN: f32 = 13.0 * KEY_W + WIDE_W + 13.0 * KEY_GAP;

/// Space between rows, the panel's padding and corner, and what it keeps clear
/// of the screen's sides when it has to shrink to fit.
const ROW_GAP: f32 = 5.0;
const PANEL_MARGIN: f32 = 12.0;
const PANEL_RADIUS: f32 = 12.0;
const SCREEN_MARGIN: f32 = 8.0;
/// The corner labels' size and inset.
const CORNER_FONT: f32 = 10.0;
const CORNER_INSET: egui::Vec2 = egui::vec2(4.0, 2.0);

/// The grid panel's opacity over the page.
const PANEL_ALPHA: u8 = 245;

/// The picker's caption, and the air under it.
const CAPTION_FONT: f32 = 18.0;
const CAPTION_GAP: f32 = 28.0;

/// The keyboard's own layer, which the dimming and the caption share with it so
/// they need no ordering of their own.
fn osk_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("osk"))
}

/// An even share of the span, capped so a row of three is not three slabs.
fn named_width(row_len: usize) -> f32 {
    let share = (ROW_SPAN - KEY_GAP * row_len.saturating_sub(1) as f32) / row_len as f32;
    share.min(WIDE_W)
}

/// How wide one row lays out, `gap` between keys included.
fn row_width(row: &[Key], key_width: &impl Fn(usize, &Key) -> f32, gap: f32) -> f32 {
    let keys: f32 = row.iter().map(|key| key_width(row.len(), key)).sum();
    keys + gap * row.len().saturating_sub(1) as f32
}

/// What the frame ends up sized to, and so what a shorter row centres in.
fn grid_width(osk: &Osk, key_width: &impl Fn(usize, &Key) -> f32, gap: f32) -> f32 {
    osk.keys()
        .iter()
        .map(|row| row_width(row, key_width, gap))
        .fold(0.0, f32::max)
}

/// The dark rounded panel the grid sits on, scaled by `fit`.
fn panel(fit: f32) -> egui::Frame {
    egui::Frame::default()
        .fill({
            let fill = palette().panel;
            egui::Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), PANEL_ALPHA)
        })
        .corner_radius(corner(PANEL_RADIUS * fit))
        .inner_margin(PANEL_MARGIN * fit)
}

/// The share of its size the keyboard is drawn at: whole wherever it fits, less
/// on a screen narrower than the grid (a portrait panel).
fn fit_scale(ctx: &egui::Context, grid_width: f32) -> f32 {
    let room = ctx.content_rect().width() - 2.0 * SCREEN_MARGIN;
    (room / (grid_width + 2.0 * PANEL_MARGIN)).clamp(f32::MIN_POSITIVE, 1.0)
}

/// The keyboard's area at the bottom, lifted by `bottom_inset` and moved by its
/// offset. Unconstrained: [`keep_on_screen`] reads the offset back from the rect.
fn osk_area(osk: &Osk, bottom_inset: f32) -> egui::Area {
    let (dx, dy) = osk.offset();
    egui::Area::new(egui::Id::unique("osk"))
        .order(egui::Order::Foreground)
        .anchor(
            egui::Align2::CENTER_BOTTOM,
            egui::vec2(dx, dy - bottom_inset),
        )
        .constrain(false)
}

/// Keep the `drawn` rect's centre on `screen`; whether the frame drew it past that.
pub(super) fn keep_on_screen(osk: &mut Osk, drawn: egui::Rect, screen: egui::Rect) -> bool {
    let (dx, dy) = osk.offset();
    let home = drawn.center() - egui::vec2(dx, dy);
    let min = screen.min - home;
    let max = screen.max - home;
    osk.set_bounds((min.x, min.y), (max.x, max.y))
}

/// Draw the on-screen keyboard: a dark rounded overlay anchored to the bottom.
/// `bottom_inset` lifts it off that edge, to clear a bottom toolbar. A clicked
/// key is pressed through `commands`. Returns the drawn rect.
pub(super) fn add_osk(
    ctx: &egui::Context,
    osk: &Osk,
    layout: PadLayout,
    bottom_inset: f32,
    commands: &mut Vec<AppCommand>,
) -> egui::Rect {
    // The auto-hide toolbar is a Foreground area too, and egui stacks those by
    // last interaction, which the button-less wheel never has.
    ctx.move_to_top(osk_layer());
    if osk.wheel() {
        return wheel::add_wheel(ctx, osk, layout, bottom_inset);
    }
    let face = layout.labels();
    let selected = osk.selected();
    let shift = osk.shift();
    // Hand-tuned to fill `ROW_SPAN`, each on its own shorter row; Space gives up
    // the 40 the Fn key took.
    let key_width = |row_len: usize, key: &Key| match key {
        Key::Space => 200.0,
        Key::Shift => 85.0,
        Key::Enter => 76.0,
        Key::Tab | Key::Caps | Key::Backspace | Key::Lang | Key::Clear | Key::Hide => WIDE_W,
        Key::Named { .. } => named_width(row_len),
        _ => KEY_W,
    };

    // A picker has to read as a question, not as a keyboard that happens to be up.
    if osk.picking() {
        ctx.layer_painter(osk_layer())
            .rect_filled(ctx.content_rect(), 0.0, palette().scrim);
    }

    let fit = fit_scale(ctx, grid_width(osk, &key_width, KEY_GAP));
    let key_width = |row_len: usize, key: &Key| key_width(row_len, key) * fit;
    let label_font = egui::TextStyle::Button.resolve(&ctx.global_style()).size * fit;

    let area = osk_area(osk, bottom_inset).show(ctx, |ui| {
        panel(fit).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(KEY_GAP, ROW_GAP) * fit;
            // The area sizes to the keys, so egui has no width to centre
            // against until they are laid out.
            let width = grid_width(osk, &key_width, KEY_GAP * fit);
            for (r, row) in osk.keys().iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space((width - row_width(row, &key_width, KEY_GAP * fit)) / 2.0);
                    for (c, key) in row.iter().enumerate() {
                        let is_sel = (r, c) == selected;
                        let active = is_sel
                            || (*key == Key::Shift && shift)
                            || (*key == Key::Caps && osk.caps);
                        let size = egui::vec2(key_width(row.len(), key), KEY_H * fit);
                        let fill = if active {
                            palette().accent
                        } else {
                            palette().key
                        };
                        let button = egui::Button::new(
                            egui::RichText::new(osk.key_label(*key))
                                .size(text_size(label_font))
                                .color(palette().text),
                        )
                        .fill(fill)
                        .corner_radius(corner(KEY_RADIUS * fit))
                        .min_size(size);
                        let response = ui.add(button);
                        if response.clicked() {
                            commands.push(AppCommand::Input(InputCommand::Osk(OskCommand::Press(
                                *key,
                            ))));
                        }
                        // Physical-keyboard style: the shifted symbol sits
                        // small in the corner, and the two swap under Shift.
                        if let Key::Char(ch) = key {
                            let main = osk.layout().resolve_char(*ch, shift, osk.caps);
                            let alt = osk.layout().resolve_char(*ch, !shift, osk.caps);
                            if !ch.is_alphabetic() && alt != main {
                                ui.painter().text(
                                    response.rect.right_top()
                                        + egui::vec2(-CORNER_INSET.x, CORNER_INSET.y) * fit,
                                    egui::Align2::RIGHT_TOP,
                                    alt,
                                    egui::FontId::proportional(text_size(CORNER_FONT * fit)),
                                    palette().dim,
                                );
                            }
                        }
                        // The keys with a direct gamepad shortcut wear it
                        // as a small label in the top-left corner.
                        if let Some(btn) = key.button_hint(face) {
                            ui.painter().text(
                                response.rect.left_top() + CORNER_INSET * fit,
                                egui::Align2::LEFT_TOP,
                                btn,
                                egui::FontId::proportional(text_size(CORNER_FONT * fit)),
                                palette().dim,
                            );
                        }
                    }
                });
            }
        });
    });
    // Over the dimming, not inside the frame, where it read as a row of keys.
    if osk.picking() {
        let keys = area.response.rect;
        ctx.layer_painter(osk_layer()).text(
            egui::pos2(keys.center().x, keys.top() - CAPTION_GAP),
            egui::Align2::CENTER_BOTTOM,
            "Pick a key",
            egui::FontId::proportional(text_size(CAPTION_FONT)),
            palette().accent,
        );
    }
    area.response.rect
}
