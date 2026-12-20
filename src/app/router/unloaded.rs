//! Input on the card over an unloaded page.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, UnloadedAction};

impl App {
    /// Act on a screen input while the card over an unloaded page has focus;
    /// what the card does not take acts as on a page.
    pub(super) fn route_unloaded(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => out.push(AppCommand::Unloaded(UnloadedAction::Activate)),
            ScreenInput::Confirm(false) => {}
            ScreenInput::Nav(dx, _) => self.ui.unloaded.move_sel(dx),
            ScreenInput::Cancel
            | ScreenInput::ToggleOsk
            | ScreenInput::Hints
            | ScreenInput::Shoulder(_) => self.route_page(input, out),
        }
    }
}
