//! Rendering of the row that clears a list; its state lives in
//! [`crate::overlay::clear_row`].

use super::panel::{self, Tone};
use crate::overlay::clear_row::ClearRow;
use egui_phosphor::bold;
use egui_sdl2::egui;

/// What an armed row reads in place of its label.
const CONFIRM: &str = "Press again to clear";

/// The button of `row`: the trash glyph and `label`, centred, the label giving
/// way to the confirmation while armed; muted unless `enabled`.
pub(super) fn clear_button(
    row: &ClearRow,
    label: &str,
    selected: bool,
    enabled: bool,
) -> egui::Button<'static> {
    let label = match row.armed() {
        true => CONFIRM,
        false => label,
    };
    let tone = match enabled {
        true => Tone::Danger,
        false => Tone::Muted,
    };
    panel::action_button(selected, bold::TRASH, label, tone)
}
