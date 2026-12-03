//! Rendering of the modal page-prompt overlay (state and resolution live in
//! [`crate::overlay::prompt`]): `<select>` pickers and the JS `alert` / `confirm` /
//! `prompt` dialogs, drawn as a centered panel above everything else with the
//! page dimmed behind it.

use super::keys;
use super::theme::{self, palette};
use super::OskCaret;
use crate::command::{AppCommand, PromptAction};
use crate::config::FaceLabels;
use crate::overlay::prompt::{select_rows, Prompt, SelectRow};
use egui_phosphor::bold;
use egui_sdl2::egui;
use servo::{EmbedderControl, SelectElement, SelectElementOption, SimpleDialog};

const ROW_H: f32 = 26.0;

/// Draw the front pending control as a modal: a dimmed backdrop and a centered
/// panel. Gamepad/keyboard: up/down move, A/Enter activate, B/Esc dismiss; the
/// mouse clicks rows and buttons directly.
pub(super) fn add_prompt(
    ctx: &egui::Context,
    prompt: &mut Prompt,
    osk_caret: Option<OskCaret>,
    osk_lift: f32,
    face: FaceLabels,
    commands: &mut Vec<AppCommand>,
) {
    let screen = ctx.content_rect();
    // Dim what's behind so the modal reads as blocking.
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("prompt_dim"),
    ))
    .rect_filled(screen, 0.0, palette().scrim);

    // Dialog text is cloned out first so the prompt can hand out its edit
    // buffer mutably while rendering (the select arm only needs reads).
    let dialog = match prompt.front() {
        Some(EmbedderControl::SimpleDialog(d)) => {
            let (has_input, has_cancel) = match d {
                SimpleDialog::Alert(_) => (false, false),
                SimpleDialog::Confirm(_) => (false, true),
                SimpleDialog::Prompt(_) => (true, true),
            };
            Some((d.message().to_string(), has_input, has_cancel))
        }
        _ => None,
    };

    // Tooltip order puts the modal above the Foreground overlays (Hub, OSK,
    // the dim layer painted above), so `osk_lift` recenters it clear of the keys.
    let offset = egui::vec2(0.0, -osk_lift / 2.0);
    egui::Area::new(egui::Id::new("prompt"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, offset)
        .show(ctx, |ui| {
            let card = theme::card_frame().show(ui, |ui| {
                ui.set_max_width((screen.width() - 64.0).min(480.0));
                if let Some((message, has_input, has_cancel)) = dialog {
                    add_dialog(
                        ui, screen, prompt, &message, has_input, has_cancel, osk_caret, commands,
                    );
                } else if let Some(EmbedderControl::SelectElement(select)) = prompt.front() {
                    add_select(ui, screen, prompt, select, face, commands);
                }
            });
            theme::retro_box(ui.painter(), card.response.rect);
        });
}

/// The `<select>` picker: the options list (group labels and disabled options
/// shown but not focusable) and, for multi-selects, a trailing OK.
fn add_select(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    prompt: &Prompt,
    select: &SelectElement,
    face: FaceLabels,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    let multiple = select.allow_select_multiple();
    let row_w = (screen.width() - 96.0).min(448.0);
    match multiple {
        true => keys::button_hint_row(
            ui,
            &[
                (&[], "Select options"),
                (&[face.a], "toggles"),
                (&[], "OK applies"),
            ],
        ),
        false => {
            ui.label(egui::RichText::new("Select an option").color(dim));
        }
    }
    ui.add_space(6.0);

    let selected_slot = prompt.selected_slot();
    let rows = select_rows(select);
    // The OK button takes the slot past the options (see `Prompt::slot_count`).
    let ok_slot = rows
        .iter()
        .filter(|row| matches!(row, SelectRow::Option { slot: Some(_), .. }))
        .count();
    egui::ScrollArea::vertical()
        .max_height(screen.height() * 0.6)
        .show(ui, |ui| {
            for row in rows {
                match row {
                    SelectRow::Option { option, slot } => {
                        add_option_row(
                            ui,
                            option,
                            row_w,
                            slot,
                            selected_slot,
                            prompt,
                            multiple,
                            commands,
                        );
                    }
                    SelectRow::Group(label) => {
                        ui.label(egui::RichText::new(label).color(dim).small());
                    }
                }
            }
        });

    if multiple {
        ui.add_space(6.0);
        let ok = ui.add_sized(
            [90.0, ROW_H],
            egui::Button::selectable(
                ok_slot == selected_slot,
                egui::RichText::new("OK")
                    .color(theme::ink(ok_slot == selected_slot, palette().text)),
            ),
        );
        if ok.clicked() {
            commands.push(AppCommand::Prompt(PromptAction::ClickSlot(ok_slot)));
        }
    }
}

/// One option row: enabled ones carry the slot [`select_rows`] gave them;
/// disabled ones render dim and unclickable. The chosen state is marked with a
/// check box (multi) or a radio dot (single).
#[allow(clippy::too_many_arguments)]
fn add_option_row(
    ui: &mut egui::Ui,
    option: &SelectElementOption,
    row_w: f32,
    slot: Option<usize>,
    selected_slot: usize,
    prompt: &Prompt,
    multiple: bool,
    commands: &mut Vec<AppCommand>,
) {
    let chosen = prompt.is_chosen(option.id);
    let label = if multiple {
        let box_glyph = if chosen {
            bold::CHECK_SQUARE
        } else {
            bold::SQUARE
        };
        format!("{box_glyph} {}", option.label)
    } else if chosen {
        format!("{} {}", bold::RADIO_BUTTON, option.label)
    } else {
        option.label.clone()
    };

    let Some(this) = slot else {
        ui.add_sized(
            [row_w, ROW_H],
            egui::Label::new(egui::RichText::new(label).color(palette().disabled)).truncate(),
        );
        return;
    };

    let selected = this == selected_slot;
    let text = if chosen {
        egui::RichText::new(label)
            .color(theme::ink(selected, palette().accent))
            .strong()
    } else {
        egui::RichText::new(label).color(theme::ink(selected, palette().text))
    };
    let row = ui.add_sized(
        [row_w, ROW_H],
        egui::Button::selectable(selected, text).truncate(),
    );
    if row.clicked() {
        commands.push(AppCommand::Prompt(PromptAction::ClickSlot(this)));
    }
}

/// A simple dialog: the page's message (scrollable when long), the `prompt()`
/// text field, and the OK / Cancel buttons (slots 0 / 1).
#[allow(clippy::too_many_arguments)]
fn add_dialog(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    prompt: &mut Prompt,
    message: &str,
    has_input: bool,
    has_cancel: bool,
    osk_caret: Option<OskCaret>,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    // Web content can't draw browser chrome — the header marks the message as
    // coming from the page so it can't impersonate the UI.
    ui.label(egui::RichText::new("The page says:").color(dim));
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .max_height(screen.height() * 0.5)
        .show(ui, |ui| {
            ui.label(egui::RichText::new(message).color(palette().text));
        });
    ui.add_space(8.0);

    if has_input {
        // The gamepad types into this buffer through the on-screen keyboard
        // (X opens it); a physical keyboard can click and type directly.
        let edit_id = egui::Id::new("prompt_input");
        // While the OSK types here, mirror its caret (egui won't follow the
        // external edit on its own); desktop editing is left untouched.
        if let Some(pos) = osk_caret {
            super::park_caret(ui.ctx(), edit_id, pos, prompt.input_mut().chars().count());
        }
        ui.add(
            egui::TextEdit::singleline(prompt.input_mut())
                .desired_width(f32::INFINITY)
                .vertical_align(egui::Align::Center)
                .id(edit_id),
        );
        ui.add_space(8.0);
    }

    let selected = prompt.selected_slot();
    ui.horizontal(|ui| {
        let ok = ui.add_sized(
            [90.0, ROW_H],
            egui::Button::selectable(
                selected == 0,
                egui::RichText::new("OK").color(theme::ink(selected == 0, palette().text)),
            ),
        );
        if ok.clicked() {
            commands.push(AppCommand::Prompt(PromptAction::ClickSlot(0)));
        }
        if has_cancel {
            let cancel = ui.add_sized(
                [90.0, ROW_H],
                egui::Button::selectable(
                    selected == 1,
                    egui::RichText::new("Cancel").color(theme::ink(selected == 1, palette().text)),
                ),
            );
            if cancel.clicked() {
                commands.push(AppCommand::Prompt(PromptAction::ClickSlot(1)));
            }
        }
    });
}
