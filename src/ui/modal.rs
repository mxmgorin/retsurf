//! Modal cards: a card centred over the screen above the other overlays, on a
//! backdrop that takes a tap beside it so it never reaches the screen behind,
//! dimmed where the card blocks what is behind. Also the cards' shared sizes and
//! their buttons, which name the pad buttons that press them.

use super::keys::{self, BUTTON_HINT_FONT};
use super::panel::{self, ROW_H, Tone, tone_ink};
use super::theme::{self, palette};
use egui_sdl2::egui;

/// The card's content width at most; narrower screens keep SCREEN_MARGIN a side.
pub(super) const CARD_W: f32 = 400.0;
pub(super) const SCREEN_MARGIN: f32 = 32.0;
pub(super) const TITLE_FONT: f32 = 17.0;
pub(super) const HEADER_ICON_SIZE: f32 = 30.0;

/// Show the card named `id`, `add_contents` given its content width; `dim`
/// shades the screen behind. Returns whether a tap landed beside the card.
pub(super) fn add_modal(
    ctx: &egui::Context,
    id: &str,
    dim: bool,
    add_contents: impl FnOnce(&mut egui::Ui, f32),
) -> bool {
    let card = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(id));
    let backdrop = egui::LayerId::new(egui::Order::Foreground, card.id.with("backdrop"));
    // Above the other Foreground overlays, which egui stacks by last interaction.
    ctx.move_to_top(backdrop);
    ctx.move_to_top(card);
    let screen = ctx.content_rect();
    let tapped = egui::Area::new(backdrop.id)
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            if dim {
                ui.painter().rect_filled(screen, 0.0, palette().scrim);
            }
            ui.allocate_response(screen.size(), egui::Sense::click())
                .clicked()
        })
        .inner;
    let width = card_width(screen);
    egui::Area::new(card.id)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            let frame = theme::card_frame().show(ui, |ui| {
                ui.set_width(width);
                add_contents(ui, width);
            });
            theme::frame_box(ui.painter(), frame.response.rect);
        });
    tapped
}

/// A card's content width on `screen`.
pub(super) fn card_width(screen: egui::Rect) -> f32 {
    (screen.width() - 2.0 * SCREEN_MARGIN).min(CARD_W)
}

/// A card button: `label` in `tone`, after `cap` as a pad cap where given;
/// `lit` marks it as the one A presses.
#[derive(Clone, Copy)]
pub(super) struct CardButton<'a> {
    pub cap: Option<&'a str>,
    pub label: &'a str,
    pub lit: bool,
    pub tone: Tone,
}

/// `buttons` left to right in equal shares of `width`; returns the index of
/// the one clicked.
pub(super) fn add_buttons(ui: &mut egui::Ui, width: f32, buttons: &[CardButton]) -> Option<usize> {
    let mut clicked = None;
    panel::action_bar(ui, width, buttons.len(), |ui, at, share| {
        if add_button(ui, buttons[at], share).clicked() {
            clicked = Some(at);
        }
    });
    clicked
}

/// `button` as a plate `width` wide.
fn add_button(ui: &mut egui::Ui, button: CardButton, width: f32) -> egui::Response {
    let cap_id = egui::IdSalt::new("cap");
    let mut atoms = egui::Atoms::default();
    if let Some(cap) = button.cap {
        let size = keys::cap_size(ui, cap, BUTTON_HINT_FONT);
        atoms.push_right(egui::Atom::custom(cap_id, size));
    }
    let ink = tone_ink(button.lit, button.tone);
    atoms.push_right(egui::RichText::new(button.label).color(ink));
    let resp = panel::plate(button.lit, atoms)
        .min_size(egui::vec2(width, ROW_H))
        .truncate()
        .atom_ui(ui);
    if let (Some(cap), Some(rect)) = (button.cap, resp.rect(cap_id)) {
        keys::paint_ring_cap(ui, rect, cap, BUTTON_HINT_FONT);
    }
    resp.response
}
