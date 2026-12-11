//! Rendering of the intro (state lives in [`crate::overlay::intro`]): a card
//! centred over an undimmed screen, so what a row changes shows behind it. Its
//! header names the card and how far along it is; buttons at its foot name the
//! pad buttons that press them, on a device with a pad.

use super::drawer::drawer_icon;
use super::game::mode::key_caps;
use super::keys::{self, BUTTON_HINT_FONT};
use super::panel::{self, Lead, RowIcon, Tone, Trail, ROW_H};
use super::theme::{self, palette, text_size, ROW_FONT};
use super::update_notice::{BUTTON, CARD_W, HEADER_ICON_SIZE, SCREEN_MARGIN, TITLE_FONT};
use crate::app::command::{AppCommand, IntroAction};
use crate::config::{Face, FaceLabels, PadLayout};
use crate::event::bindings::Action;
use crate::overlay::drawer::Drawer;
use crate::overlay::game::map_edit::pad_label;
use crate::overlay::intro::{Gesture, Intro, Step};
use egui_phosphor::bold;
use egui_sdl2::egui;
use inputbind::{Pad, PadGesture};

/// Type size of the pad picture's buttons.
const PAD_CAP_FONT: f32 = 18.0;
/// How far each button of the pad picture sits from its centre, in cap heights.
const PAD_SPREAD: f32 = 1.1;
/// The space a card's body keeps above and below it.
const BODY_GAP: f32 = 8.0;

fn card_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::new("intro"))
}

fn backdrop_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::new("intro_backdrop"))
}

/// Draw the intro's card; `layout` is the pad it names buttons for.
pub(super) fn add_intro(
    ctx: &egui::Context,
    intro: &Intro,
    layout: PadLayout,
    commands: &mut Vec<AppCommand>,
) {
    let Some(step) = intro.step() else {
        return;
    };
    // Above the other Foreground overlays, which egui stacks by last interaction.
    ctx.move_to_top(backdrop_layer());
    ctx.move_to_top(card_layer());
    let screen = ctx.content_rect();
    add_backdrop(ctx, screen);
    let width = (screen.width() - 2.0 * SCREEN_MARGIN).min(CARD_W);
    let face = layout.labels();

    egui::Area::new(card_layer().id)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            let card = theme::card_frame().show(ui, |ui| {
                ui.set_width(width);
                add_header(ui, intro, step);
                ui.separator();
                ui.add_space(BODY_GAP);
                match step {
                    Step::Pad => add_pad(ui, intro, layout, width, commands),
                    Step::Look => add_rows(ui, intro, width, commands),
                    Step::Controls => add_shortcuts(ui, intro, face, width),
                }
                if intro.last() {
                    ui.add_space(BODY_GAP);
                    ui.label(
                        egui::RichText::new("All of these are in Settings too.")
                            .color(palette().dim),
                    );
                }
                ui.add_space(BODY_GAP);
                add_buttons(ui, intro, step, face, commands);
            });
            theme::frame_box(ui.painter(), card.response.rect);
        });
}

/// An unpainted layer under the card that takes a tap beside it, so it never
/// reaches the screen behind.
fn add_backdrop(ctx: &egui::Context, screen: egui::Rect) {
    egui::Area::new(backdrop_layer().id)
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.allocate_response(screen.size(), egui::Sense::click());
        });
}

/// The brand's sun beside the greeting and the card's name, and how far along
/// the cards are.
fn add_header(ui: &mut egui::Ui, intro: &Intro, step: Step) {
    ui.horizontal(|ui| {
        ui.label(
            theme::icon(theme::brand_icons::SUN)
                .size(text_size(HEADER_ICON_SIZE))
                .color(palette().accent),
        );
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(match intro.first_start {
                    true => "Welcome to retsurf",
                    false => "New in retsurf",
                })
                .size(text_size(TITLE_FONT))
                .color(palette().text)
                .strong(),
            );
            ui.label(egui::RichText::new(title(step)).color(palette().dim));
        });
        let (at, of) = intro.progress();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.label(egui::RichText::new(format!("{at}/{of}")).color(palette().dim));
        });
    });
}

fn title(step: Step) -> &'static str {
    match step {
        Step::Pad => "Your pad",
        Step::Look => "Your look",
        Step::Controls => "Your controls",
    }
}

/// The Pad card: what to do, a picture of the pad in the chosen layout with its
/// A lit, and the layout's row.
fn add_pad(
    ui: &mut egui::Ui,
    intro: &Intro,
    layout: PadLayout,
    width: f32,
    commands: &mut Vec<AppCommand>,
) {
    let (text, color) = match intro.missed() {
        false => (
            "Pick the layout printed on your pad, then press the lit button.",
            palette().dim,
        ),
        true => ("Not that one: press the lit button.", palette().warn),
    };
    ui.label(egui::RichText::new(text).color(color));
    ui.add_space(BODY_GAP);
    add_pad_picture(ui, layout, width);
    ui.add_space(BODY_GAP);
    add_rows(ui, intro, width, commands);
}

/// The four face buttons where `layout` puts them, A in the accent.
fn add_pad_picture(ui: &mut egui::Ui, layout: PadLayout, width: f32) {
    let (places, labels) = (layout.places(), layout.labels());
    let cap = |ui: &egui::Ui, label| keys::cap_size(ui, label, PAD_CAP_FONT);
    let spread = cap(ui, labels.a).y * PAD_SPREAD;
    let side = 2.0 * spread + cap(ui, labels.a).y;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, side), egui::Sense::hover());
    let buttons = [
        (places.a, labels.a, palette().accent),
        (places.b, labels.b, palette().cap),
        (places.x, labels.x, palette().cap),
        (places.y, labels.y, palette().cap),
    ];
    for (place, label, fill) in buttons {
        let towards = match place {
            Face::North => egui::vec2(0.0, -1.0),
            Face::South => egui::vec2(0.0, 1.0),
            Face::West => egui::vec2(-1.0, 0.0),
            Face::East => egui::vec2(1.0, 0.0),
        };
        let at = egui::Rect::from_center_size(rect.center() + towards * spread, cap(ui, label));
        keys::paint_cap(ui, at, label, PAD_CAP_FONT, fill);
    }
}

/// The card's settings rows: the focused one a stepper, the rest their values.
fn add_rows(ui: &mut egui::Ui, intro: &Intro, width: f32, commands: &mut Vec<AppCommand>) {
    for (index, label) in intro.rows().iter().enumerate() {
        let selected = index == intro.row();
        let lead = Lead {
            icon: RowIcon::Glyph(row_glyph(label)),
            label,
            rest: "",
            dot: false,
        };
        let value = intro.value(index);
        let (resp, step) = match selected {
            true => panel::stepper_row(ui, width, true, lead, value, Tone::Plain),
            false => {
                let trail = Trail {
                    value,
                    ..Trail::default()
                };
                let resp = panel::marked_row(ui, width, false, lead, trail, Tone::Plain);
                (resp, None)
            }
        };
        if let Some(dx) = step {
            commands.push(AppCommand::Intro(IntroAction::Adjust(dx)));
        } else if resp.clicked() {
            commands.push(AppCommand::Intro(IntroAction::Select(index)));
        }
    }
}

/// The icon a settings row wears here.
fn row_glyph(label: &str) -> &'static str {
    match label {
        "Gamepad layout" => bold::GAME_CONTROLLER,
        "Theme" => bold::PAINT_BRUSH,
        "Color scheme" => bold::PALETTE,
        "Interface scale" => bold::MAGNIFYING_GLASS_PLUS,
        "Page theme" => bold::CIRCLE_HALF,
        _ => bold::DOT,
    }
}

/// The Controls card: a row per action, its icon and name, then its gesture
/// as caps.
fn add_shortcuts(ui: &mut egui::Ui, intro: &Intro, face: FaceLabels, width: f32) {
    for (gesture, action) in &intro.shortcuts {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::hover());
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.label(
            theme::icon(shortcut_glyph(*action))
                .size(text_size(ROW_FONT))
                .color(palette().text),
        );
        row.label(
            egui::RichText::new(action.label())
                .size(text_size(ROW_FONT))
                .color(palette().text),
        );
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (verb, caps) = caps(gesture, face);
            // Right to left: the last cap first.
            for (i, cap) in caps.iter().rev().enumerate() {
                if i > 0 {
                    ui.label(egui::RichText::new("+").color(palette().dim));
                }
                keys::key_cap(ui, cap, ROW_FONT);
            }
            if let Some(verb) = verb {
                ui.label(egui::RichText::new(verb).color(palette().dim));
            }
        });
    }
}

/// The icon a Controls row wears: its drawer's where it opens one.
fn shortcut_glyph(action: Action) -> &'static str {
    match action {
        Action::QuickTabs => drawer_icon(Drawer::QuickTabs),
        Action::QuickAccess => drawer_icon(Drawer::QuickAccess),
        Action::LinkHints => bold::CURSOR_CLICK,
        Action::Osk => bold::KEYBOARD,
        Action::Address => bold::MAGNIFYING_GLASS,
        _ => bold::DOT,
    }
}

/// A gesture as the word before its caps, if any, and the caps, the face buttons
/// as the pad prints them.
fn caps(gesture: &Gesture, face: FaceLabels) -> (Option<&'static str>, Vec<String>) {
    let cap = |pad| pad_cap(pad, face);
    match gesture {
        Gesture::Pad(PadGesture::Tap(pad)) => (None, vec![cap(*pad)]),
        Gesture::Pad(PadGesture::Hold(pad)) => (Some("Hold"), vec![cap(*pad)]),
        Gesture::Pad(PadGesture::Chord(leader, second)) => (None, vec![cap(*leader), cap(*second)]),
        Gesture::Key(gesture) => (None, key_caps(gesture).1),
    }
}

fn pad_cap(pad: Pad, face: FaceLabels) -> String {
    match pad {
        Pad::A => face.a,
        Pad::B => face.b,
        Pad::X => face.x,
        Pad::Y => face.y,
        pad => pad_label(pad),
    }
    .to_string()
}

/// Skip at the leading edge, Back and Next at the trailing one, each with its
/// pad button on a device with a pad. The Pad card has no Skip: its face
/// buttons answer it.
fn add_buttons(
    ui: &mut egui::Ui,
    intro: &Intro,
    step: Step,
    face: FaceLabels,
    commands: &mut Vec<AppCommand>,
) {
    let cap = |label: &'static str| intro.pad.then_some(label);
    let mut push = |action| commands.push(AppCommand::Intro(action));
    ui.horizontal(|ui| {
        if step != Step::Pad && add_button(ui, cap(face.x), "Skip", false).clicked() {
            push(IntroAction::Skip);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let next = match intro.last() {
                true => "Done",
                false => "Next",
            };
            if add_button(ui, cap(face.a), next, true).clicked() {
                push(IntroAction::Next);
            }
            if !intro.first() && add_button(ui, cap(face.b), "Back", false).clicked() {
                push(IntroAction::Back);
            }
        });
    });
}

/// A button reading `label`, after `cap` as a cap where given; `primary` lights
/// it as the one A presses.
fn add_button(ui: &mut egui::Ui, cap: Option<&str>, label: &str, primary: bool) -> egui::Response {
    let cap_id = ui.next_auto_id().with("cap");
    let mut atoms = egui::Atoms::default();
    if let Some(cap) = cap {
        let size = keys::cap_size(ui, cap, BUTTON_HINT_FONT);
        atoms.push_right(egui::Atom::custom(cap_id, size));
    }
    atoms.push_right(egui::RichText::new(label).color(theme::ink(primary, palette().text)));
    let resp = egui::Button::selectable(primary, atoms)
        .min_size(BUTTON)
        .atom_ui(ui);
    if let (Some(cap), Some(rect)) = (cap, resp.rect(cap_id)) {
        keys::paint_cap(ui, rect, cap, BUTTON_HINT_FONT, palette().cap);
    }
    resp.response
}
