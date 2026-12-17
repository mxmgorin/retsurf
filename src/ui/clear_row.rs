//! Rendering of the row that clears a list; the confirmation popup asks first.

use super::panel::{self, Tone};
use egui_phosphor::bold;
use egui_sdl2::egui;

/// The button of a clear row: the trash glyph and `label`, centred; muted
/// unless `enabled`.
pub(super) fn clear_button(label: &str, selected: bool, enabled: bool) -> egui::Button<'static> {
    let tone = match enabled {
        true => Tone::Danger,
        false => Tone::Muted,
    };
    panel::action_button(selected, bold::TRASH, label, tone)
}
