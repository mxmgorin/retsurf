//! The central input router: decides what a contextual [`InputCommand`] does
//! given the current state. This is where the "keyboard open? Hub open? cursor
//! over the page or toolbar?" branches live — the gamepad itself stays
//! state-agnostic and only emits intents.
//!
//! Intents that mean the same on every screen are handled here; a
//! [`ScreenInput`] goes to the screen with focus, one module per screen.

mod analog;
mod confirm;
mod drawer;
mod home;
mod hub;
mod input_maps;
mod intro;
mod map_edit;
mod osk;
mod page;
mod prompt;
mod settings;
mod unloaded;
mod update_notice;

pub(super) use analog::Sticks;

use super::{App, AppCommand, InputCommand};
use crate::browser::BrowserCommand;
use crate::event::game::input_map::ClickButton;
use crate::overlay::osk::{OskCommand, PadInput};
use crate::ui::Focus;

/// The [`InputCommand`]s whose meaning is up to the screen with focus, by the
/// same names.
#[derive(Clone, Copy)]
enum ScreenInput {
    Confirm(bool),
    Cancel,
    ToggleOsk,
    Hints,
    Nav(i32, i32),
    Shoulder(i32),
}

/// The button as SDL spells it, which is what the page is told.
fn sdl_button(button: ClickButton) -> sdl2::mouse::MouseButton {
    match button {
        ClickButton::Left => sdl2::mouse::MouseButton::Left,
        ClickButton::Right => sdl2::mouse::MouseButton::Right,
        ClickButton::Middle => sdl2::mouse::MouseButton::Middle,
    }
}

impl App {
    /// Whether switching tabs and spaces acts under `focus`: nothing owns the
    /// device, or Quick Tabs lists what it switches.
    fn switches_tabs(&self, focus: Focus) -> bool {
        !focus.takes_over() || self.quick_tabs_active()
    }

    /// Route one contextual input intent against the current input owner — see
    /// [`Focus`] for the overlay precedence.
    pub(super) fn route_input(&mut self, command: &InputCommand, out: &mut Vec<AppCommand>) {
        let focus = self.ui.focus();
        // A release lands on whatever has focus by then; the pressed look ends
        // with it regardless.
        if let InputCommand::Confirm(false) = command {
            self.ui.press_cursor(false);
        }
        // Hint mode reads each intent first; what it passes keeps the bare page's
        // meaning, hence `Focus::Hints | Focus::Page` below.
        if focus == Focus::Hints && self.hints_input(command) {
            return;
        }
        let input = match *command {
            InputCommand::Confirm(pressed) => ScreenInput::Confirm(pressed),
            InputCommand::Cancel => ScreenInput::Cancel,
            InputCommand::ToggleOsk => ScreenInput::ToggleOsk,
            InputCommand::Hints => ScreenInput::Hints,
            InputCommand::Nav(dx, dy) => ScreenInput::Nav(dx, dy),
            InputCommand::Shoulder(delta) => ScreenInput::Shoulder(delta),
            // Tab switching is parked while a modal prompt is up — it belongs
            // to the page that opened it.
            InputCommand::CycleTab(delta) => {
                if !self.ui.prompt.visible() && self.switches_tabs(focus) {
                    self.browser.cycle_tab(delta);
                    self.follow_shown_tab();
                }
                return;
            }
            InputCommand::CycleSpace(delta) => {
                if !self.ui.prompt.visible() && self.switches_tabs(focus) {
                    self.browser.cycle_space(delta);
                    self.follow_shown_tab();
                }
                return;
            }
            // Combo symbols and typed letters: hint mode's alone. Elsewhere the
            // D-pad already moves via the aim vector.
            InputCommand::DpadPress(..) | InputCommand::HintKey(_) => return,
            // Only while the keyboard is up; both edges go, for the held
            // modifiers. Elsewhere the triggers are ordinary bindable pads.
            InputCommand::Trigger { right, pressed } => {
                let input = match right {
                    true => PadInput::RightTrigger(pressed),
                    false => PadInput::LeftTrigger(pressed),
                };
                self.osk_input(input, out);
                return;
            }
            // The stock zoom pads are the keyboard's Shift and Enter.
            InputCommand::Zoom(delta) => {
                if focus != Focus::Osk && !focus.takes_over() {
                    let cmd = BrowserCommand::Zoom(delta);
                    self.browser.execute_command(&cmd, &self.config);
                }
                return;
            }
            // Dedicated keyboard keys act only while the keyboard is open. The one
            // exception is Y (Space): outside the keyboard it reloads the page.
            InputCommand::Osk(cmd) => {
                if focus == Focus::Osk {
                    self.ui.osk(cmd, &self.browser, out);
                } else if matches!(cmd, OskCommand::Space) && !focus.takes_over() {
                    self.browser
                        .execute_command(&BrowserCommand::Reload, &self.config);
                }
                return;
            }
            // A game's own click with a button Confirm cannot carry: the page
            // only, since the chrome has no second button to press.
            InputCommand::Click { button, pressed } => {
                if self.ui.cursor_over_browser() {
                    let (x, y) = self.ui.cursor_browser_rel();
                    self.page_button(sdl_button(button), x, y, pressed);
                }
                return;
            }
            InputCommand::OskButton(input) => {
                self.osk_input(input, out);
                return;
            }
            InputCommand::Analog(analog) => {
                self.route_analog(analog, out);
                return;
            }
        };
        match focus {
            Focus::Osk => self.route_osk(input, out),
            Focus::Prompt => self.route_prompt(input, out),
            Focus::Confirm => self.route_confirm(input, out),
            Focus::Intro => self.route_intro(input, out),
            Focus::UpdateNotice => self.route_update_notice(input, out),
            Focus::Hub => self.route_hub(input, out),
            Focus::Drawer => self.route_drawer(input, out),
            Focus::GameInputMaps => self.route_input_maps(input, out),
            Focus::GameMapEdit => self.route_map_edit(input, out),
            Focus::Settings => self.route_settings(input, out),
            Focus::Home => self.route_home(input, out),
            Focus::Unloaded => self.route_unloaded(input, out),
            Focus::Hints | Focus::Page => self.route_page(input, out),
        }
    }
}
