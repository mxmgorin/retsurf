//! Input on a modal page prompt.

use super::ScreenInput;
use crate::app::command::{AppCommand, PromptAction};
use crate::app::App;

impl App {
    /// Act on a screen input while a page prompt has focus.
    pub(super) fn route_prompt(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => out.push(AppCommand::Prompt(PromptAction::Activate)),
            ScreenInput::Cancel => out.push(AppCommand::Prompt(PromptAction::Cancel)),
            ScreenInput::ToggleOsk => self.show_osk(out),
            ScreenInput::Nav(dx, dy) => self.ui.prompt.move_sel(dx, dy),
            // Page navigation is parked while the modal prompt is up.
            ScreenInput::Shoulder(_) => {}
            ScreenInput::Confirm(false) | ScreenInput::Hints => {}
        }
    }
}
