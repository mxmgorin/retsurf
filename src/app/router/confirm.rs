//! Input on the confirmation popup.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, ConfirmAction};

impl App {
    /// Act on a screen input while the confirmation popup has focus: A presses
    /// the lit button, a step lights the other, B leaves it.
    pub(super) fn route_confirm(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => {
                let action = match self.ui.confirm.on_cancel() {
                    true => ConfirmAction::Dismiss,
                    false => ConfirmAction::Accept,
                };
                out.push(AppCommand::Confirm(action));
            }
            ScreenInput::Cancel => out.push(AppCommand::Confirm(ConfirmAction::Dismiss)),
            ScreenInput::Nav(dx, dy) if dx != 0 || dy != 0 => self.ui.confirm.step(),
            ScreenInput::Confirm(false)
            | ScreenInput::ToggleOsk
            | ScreenInput::Hints
            | ScreenInput::Nav(..)
            | ScreenInput::Shoulder(_) => {}
        }
    }
}
