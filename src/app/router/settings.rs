//! Input on the settings overlay.

use super::ScreenInput;
use crate::app::command::AppCommand;
use crate::app::App;

impl App {
    /// Act on a screen input while the settings have focus.
    pub(super) fn route_settings(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            // A toggles / cycles / steps the focused field, or opens the OSK on a
            // text row (see `settings_confirm`).
            ScreenInput::Confirm(true) => self.settings_confirm(out),
            // B leaves a door's screen, else saves the draft and closes.
            ScreenInput::Cancel => {
                if !self.ui.settings.close_door() {
                    self.settings_close(out);
                }
            }
            // X is unused: rows edit with A and Left/Right.
            ScreenInput::ToggleOsk => {}
            // Up/Down moves between rows, Left/Right adjusts the focused value.
            ScreenInput::Nav(dx, dy) => {
                if dy != 0 {
                    self.ui.settings_move(dy);
                } else if dx != 0 {
                    self.ui.settings.adjust(dx);
                }
            }
            // L1/R1 switch the settings section (Left/Right edits values).
            ScreenInput::Shoulder(delta) => self.ui.settings.switch_section(delta),
            ScreenInput::Confirm(false) | ScreenInput::Hints => {}
        }
    }
}
