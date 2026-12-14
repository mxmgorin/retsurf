//! Input on Game Mode's map editor.

use super::ScreenInput;
use crate::app::command::{AppCommand, GameMapEditAction};
use crate::app::App;

impl App {
    /// Act on a screen input while the map editor has focus.
    pub(super) fn route_map_edit(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            // A opens the focused row's list, then takes what it lands on.
            ScreenInput::Confirm(true) => {
                out.push(AppCommand::GameMapEdit(GameMapEditAction::Activate))
            }
            // B saves what changed and goes back to the map it edited.
            ScreenInput::Cancel => out.push(AppCommand::GameMapEdit(GameMapEditAction::Close)),
            // X unbinds the focused source, which is what takes its row away.
            ScreenInput::ToggleOsk => out.push(AppCommand::GameMapEdit(GameMapEditAction::Remove)),
            ScreenInput::Nav(dx, dy) => {
                if dy != 0 {
                    self.ui.map_edit.move_sel(dy);
                } else if dx != 0 {
                    out.push(AppCommand::GameMapEdit(GameMapEditAction::Adjust(dx)));
                }
            }
            // No sections to switch here — and page navigation under one of
            // Game Mode's screens would leave the game.
            ScreenInput::Shoulder(_) => {}
            ScreenInput::Confirm(false) | ScreenInput::Hints => {}
        }
    }
}
