//! Rendering of the row that clears a list; the confirmation popup asks first.

use super::panel::{self, Tone};
use egui_phosphor::bold;
use egui_sdl2::egui;

/// A clear row `width` wide: the trash glyph and `label`, centred; muted
/// unless `enabled`.
pub(super) fn add_clear(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let tone = match enabled {
        true => Tone::Danger,
        false => Tone::Muted,
    };
    let icon = panel::ActionIcon::Glyph(bold::TRASH);
    panel::add_action(ui, width, selected, icon, label, tone)
}
