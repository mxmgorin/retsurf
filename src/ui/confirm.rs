//! Rendering of the confirmation popup (state lives in
//! [`crate::overlay::confirm`]): the question over a dimmed screen, the button
//! that does it beside the one that leaves it.

use super::modal::{self, TITLE_FONT};
use super::panel::Tone;
use super::theme::{palette, text_size};
use crate::app::command::{AppCommand, ConfirmAction};
use crate::config::FaceLabels;
use crate::overlay::confirm::Confirm;
use egui_sdl2::egui;

/// The space between the question and the buttons.
const BODY_GAP: f32 = 10.0;

/// Draw the question up, if any; `face` names the pad buttons on them.
pub(super) fn add_confirm(
    ctx: &egui::Context,
    confirm: &Confirm,
    face: Option<FaceLabels>,
    commands: &mut Vec<AppCommand>,
) {
    let Some(ask) = confirm.ask() else {
        return;
    };
    let mut push = |action| commands.push(AppCommand::Confirm(action));
    let tapped = modal::add_modal(ctx, "confirm", true, |ui, _| {
        ui.label(
            egui::RichText::new(ask.question())
                .size(text_size(TITLE_FONT))
                .color(palette().text),
        );
        if let Some(detail) = ask.detail() {
            ui.label(egui::RichText::new(detail).color(palette().dim));
        }
        ui.add_space(BODY_GAP);
        let on_cancel = confirm.on_cancel();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // A names the lit button; B leaves it from either.
            let cancel_cap = face.map(|f| if on_cancel { f.a } else { f.b });
            let cancel = modal::add_button(ui, cancel_cap, ask.cancel(), on_cancel, Tone::Plain);
            if cancel.clicked() {
                push(ConfirmAction::Dismiss);
            }
            let tone = match ask.destructive() {
                true => Tone::Danger,
                false => Tone::Plain,
            };
            let cap = face.filter(|_| !on_cancel).map(|f| f.a);
            if modal::add_button(ui, cap, ask.verb(), !on_cancel, tone).clicked() {
                push(ConfirmAction::Accept);
            }
        });
    });
    if tapped {
        push(ConfirmAction::Dismiss);
    }
}
