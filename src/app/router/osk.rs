//! Input on the on-screen keyboard.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::AppCommand;
use crate::overlay::osk::{OskCommand, PadInput};
use crate::ui::Focus;

impl App {
    /// Act on a screen input while the keyboard has focus.
    pub(super) fn route_osk(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        let pad = match input {
            ScreenInput::Confirm(true) => PadInput::A,
            ScreenInput::Confirm(false) => return,
            ScreenInput::Cancel => PadInput::B,
            ScreenInput::ToggleOsk => PadInput::X,
            ScreenInput::Hints => PadInput::Y,
            ScreenInput::Nav(dx, dy) => PadInput::Nav(dx, dy),
            // The keyboard may claim them first. Page navigation is parked while
            // the modal prompt is up (it may sit under the keyboard).
            ScreenInput::Shoulder(delta) => {
                if !self.osk_input(PadInput::Shoulder(delta), out) && !self.ui.prompt.visible() {
                    self.step_history(delta);
                }
                return;
            }
        };
        self.osk_input(pad, out);
    }

    /// Offer the keyboard a pad input while it has focus; whether it took it.
    pub(super) fn osk_input(&mut self, input: PadInput, out: &mut Vec<AppCommand>) -> bool {
        self.ui.focus() == Focus::Osk && self.ui.osk_input(input, &self.browser, out)
    }

    /// Raise the on-screen keyboard over what has focus.
    pub(super) fn show_osk(&mut self, out: &mut Vec<AppCommand>) {
        // The keyboard takes over the stick and A — leave hint mode.
        self.ui.hints.hide();
        self.ui.osk(OskCommand::Show, &self.browser, out);
    }
}
