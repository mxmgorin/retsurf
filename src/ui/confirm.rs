//! Rendering of the confirmation popup (state lives in
//! [`crate::overlay::confirm`]): the question over a dimmed screen, the button
//! that does it beside the one that leaves it.

use super::modal::{self, CardButton, TITLE_FONT};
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
    let tapped = modal::add_modal(ctx, "confirm", true, |ui, width| {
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
        // A names the lit button; B leaves it from either.
        let cancel = CardButton {
            cap: face.map(|f| if on_cancel { f.a } else { f.b }),
            label: ask.cancel(),
            lit: on_cancel,
            tone: Tone::Plain,
        };
        let verb = CardButton {
            cap: face.filter(|_| !on_cancel).map(|f| f.a),
            label: ask.verb(),
            lit: !on_cancel,
            tone: match ask.destructive() {
                true => Tone::Danger,
                false => Tone::Plain,
            },
        };
        match modal::add_buttons(ui, width, &[cancel, verb]) {
            Some(0) => push(ConfirmAction::Dismiss),
            Some(_) => push(ConfirmAction::Accept),
            None => {}
        }
    });
    if tapped {
        push(ConfirmAction::Dismiss);
    }
}
