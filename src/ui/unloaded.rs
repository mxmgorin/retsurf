//! Rendering of the card over an unloaded page (state lives in
//! [`crate::overlay::unloaded`]): a card centred in the web view's rect on the
//! theme's background, so the toolbar stays usable. It names the page and why
//! it went, what helps, what turning the guard off costs, and its buttons.

use super::labels::site_label;
use super::modal::{self, CARD_W, CardButton, HEADER_ICON_SIZE, SCREEN_MARGIN, TITLE_FONT};
use super::panel::Tone;
use super::theme::{self, palette, text_size};
use crate::app::command::{AppCommand, UnloadedAction};
use crate::browser::UnloadReason;
use crate::overlay::unloaded::{CHOICES, Choice, UnloadedCard};
use egui_phosphor::bold;
use egui_sdl2::egui;

/// What every placeholder says the unloading spared, after its cause.
const SPARED: &str =
    "so retsurf unloaded this page before the browser crashed or the device froze.";

/// Draw the card over the placeholder, confined to `area`, the web view's
/// rect; `other_tabs` when closing them would free memory.
pub(super) fn add_unloaded(
    ctx: &egui::Context,
    card: &UnloadedCard,
    area: egui::Rect,
    other_tabs: bool,
    commands: &mut Vec<AppCommand>,
) {
    let Some(page) = card.page() else {
        return;
    };
    let backdrop = egui::Id::unique("unloaded");
    egui::Area::new(backdrop)
        .order(egui::Order::Middle)
        .fixed_pos(area.min)
        .constrain(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.painter().rect_filled(area, 0.0, palette().background);
        });
    let id = backdrop.with("card");
    // Over the backdrop, which shares its order.
    ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
    let width = (area.width() - 2.0 * SCREEN_MARGIN).min(CARD_W);
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(area.center())
        .pivot(egui::Align2::CENTER_CENTER)
        .constrain(false)
        .show(ctx, |ui| {
            let frame = theme::card_frame().show(ui, |ui| {
                ui.set_width(width);
                add_header(ui, &site_label(&page.url));
                let cause = format!("{}, {SPARED}", cause(page.reason));
                ui.label(egui::RichText::new(cause).color(palette().dim));
                ui.separator();
                add_help(ui, other_tabs);
                ui.add_space(10.0);
                add_buttons(ui, card.selected(), width, commands);
            });
            theme::frame_box(ui.painter(), frame.response.rect);
        });
}

/// Draw the header: a warning sign and what was unloaded.
fn add_header(ui: &mut egui::Ui, host: &str) {
    ui.horizontal(|ui| {
        ui.label(
            theme::icon(bold::WARNING)
                .size(text_size(HEADER_ICON_SIZE))
                .color(palette().warn),
        );
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(format!("{host} was unloaded to free memory"))
                    .size(text_size(TITLE_FONT))
                    .color(palette().text)
                    .strong(),
            );
        });
    });
}

/// Draw what helps, and what turning the guard off would cost.
fn add_help(ui: &mut egui::Ui, other_tabs: bool) {
    ui.label(
        egui::RichText::new("What helps")
            .color(palette().text)
            .strong(),
    );
    let tips = [
        other_tabs.then_some("Close other tabs"),
        Some("A lighter memory profile"),
        Some("The site's mobile or lite version"),
    ];
    for tip in tips.into_iter().flatten() {
        ui.horizontal(|ui| {
            ui.label(theme::icon(bold::DOT).color(palette().dim));
            ui.label(egui::RichText::new(tip).color(palette().text));
        });
    }
    ui.add_space(6.0);
    let guard_off = format!(
        "You could also turn off the memory guard in {}, but then running out of memory may \
         close retsurf with all its tabs or freeze the device.",
        label(Choice::Settings)
    );
    ui.label(egui::RichText::new(guard_off).color(palette().dim));
}

/// Draw the buttons across `width`, in their order.
fn add_buttons(ui: &mut egui::Ui, selected: Choice, width: f32, commands: &mut Vec<AppCommand>) {
    let buttons: Vec<CardButton> = (CHOICES.iter())
        .map(|&choice| CardButton {
            cap: None,
            label: label(choice),
            lit: selected == choice,
            tone: Tone::Plain,
        })
        .collect();
    if let Some(at) = modal::add_buttons(ui, width, &buttons) {
        commands.push(AppCommand::Unloaded(UnloadedAction::Choose(CHOICES[at])));
    }
}

/// The clause naming why the page went.
fn cause(reason: UnloadReason) -> &'static str {
    match reason {
        UnloadReason::Idle => "The tab sat unused while others were open",
        UnloadReason::LowMemory => "The device was almost out of memory",
        UnloadReason::Pressure => "The device ran low on memory and began to slow down",
    }
}

fn label(choice: Choice) -> &'static str {
    match choice {
        Choice::TryAgain => "Try again",
        Choice::Settings => "Memory settings",
        Choice::Close => "Close tab",
    }
}
