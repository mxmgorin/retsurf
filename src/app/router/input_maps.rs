//! Input on Game Mode's map list and one map's rows.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, GameInputMapsAction};

impl App {
    /// Act on a screen input while the map list has focus.
    pub(super) fn route_input_maps(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            // A opens a map, or takes the row it is on.
            ScreenInput::Confirm(true) => {
                out.push(AppCommand::GameInputMaps(GameInputMapsAction::Activate))
            }
            // B backs out one screen; the list hands back to what opened it.
            ScreenInput::Cancel => out.push(AppCommand::GameInputMaps(GameInputMapsAction::Close)),
            ScreenInput::Nav(_, dy) => self.ui.input_maps.move_sel(dy),
            // X is unused: the keyboard has a row of its own.
            ScreenInput::ToggleOsk => {}
            // No sections to switch here — and page navigation under one of
            // Game Mode's screens would leave the game.
            ScreenInput::Shoulder(_) => {}
            ScreenInput::Confirm(false) | ScreenInput::Hints => {}
        }
    }
}
