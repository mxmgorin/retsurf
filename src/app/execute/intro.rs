//! The intro's slice of command dispatch: opening it with the cards this
//! device gets and has not seen, and each card's actions. What a card sets is a
//! global value, saved as it changes; the cards seen are saved as they are.

use super::super::{App, AppCommand, IntroAction};
use crate::event::bindings::{self, Action};
use crate::overlay::intro::{self, Gesture, Turn};
use crate::overlay::settings::Settings;

impl App {
    /// Open the intro on the cards this device gets.
    pub(in crate::app) fn open_intro(&mut self) {
        let pad = self.event_handler.has_pad();
        let shortcuts = shortcuts(pad);
        let steps = intro::steps(self.event_handler.has_controller(), !shortcuts.is_empty());
        self.ui
            .intro
            .open(steps, intro::load_seen(), pad, shortcuts);
        self.refresh_intro();
    }

    pub(super) fn intro_action(&mut self, action: &IntroAction, out: &mut Vec<AppCommand>) {
        match action {
            IntroAction::Next => self.intro_next(),
            IntroAction::Back => {
                let turn = self.ui.intro.back();
                self.intro_turned(turn);
            }
            IntroAction::Skip => self.finish_intro(),
            IntroAction::Select(row) => self.ui.intro.select(*row),
            IntroAction::Adjust(dx) => {
                let Some(label) = self.ui.intro.field() else {
                    return;
                };
                let kind = &Settings::fields()[intro::field_index(label)].kind;
                self.step_global(kind, *dx, out);
                self.refresh_intro();
            }
            IntroAction::Face(face) => match intro::swap_for(*face) {
                Some(swap) => {
                    if swap != self.config.controls.swap_face_buttons {
                        let mut config = self.config.clone();
                        config.controls.swap_face_buttons = swap;
                        self.apply_config(config, out);
                    }
                    self.intro_next();
                }
                None => self.ui.intro.miss(),
            },
        }
    }

    /// Moves past the card shown, saving it as seen.
    fn intro_next(&mut self) {
        let turn = self.ui.intro.next();
        if turn == Turn::Shown {
            intro::save_seen(self.ui.intro.seen());
        }
        self.intro_turned(turn);
    }

    fn intro_turned(&mut self, turn: Turn) {
        match turn {
            Turn::Shown => self.refresh_intro(),
            Turn::Done => self.finish_intro(),
        }
    }

    /// Re-read the card's values from the global config, which its rows set.
    fn refresh_intro(&mut self) {
        let global = self.global_config();
        self.ui
            .intro
            .refresh(global.as_ref().unwrap_or(&self.config));
    }

    /// Close the intro, saving every card it offered as seen.
    fn finish_intro(&mut self) {
        self.ui.intro.finish();
        intro::save_seen(self.ui.intro.seen());
    }
}

/// The gestures the Controls card names: the pad's on a device with one, else
/// the keyboard's where one is likely; none on a touch-only device.
fn shortcuts(pad: bool) -> Vec<(Gesture, Action)> {
    if !pad && cfg!(any(target_os = "android", feature = "eink")) {
        return vec![];
    }
    let store = bindings::load_store();
    let names = crate::event::key_names();
    intro::SHORTCUTS
        .into_iter()
        .filter_map(|action| {
            let gesture = match pad {
                true => intro::simplest(bindings::pad_gestures(&store, action)).map(Gesture::Pad),
                false => bindings::key_gesture(&store, action, &names).map(Gesture::Key),
            };
            gesture.map(|gesture| (gesture, action))
        })
        .collect()
}
