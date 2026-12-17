//! Input on a drawer.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, DrawerAction};

impl App {
    /// Act on a screen input while a drawer has focus.
    pub(super) fn route_drawer(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => out.push(AppCommand::Drawer(DrawerAction::Activate)),
            // B resumes the game; leaving Game Mode is a row of its own.
            ScreenInput::Cancel => self.close_drawer(),
            // X sets a site's own value back to the global one, or closes a tab.
            ScreenInput::ToggleOsk => out.push(AppCommand::Drawer(DrawerAction::Remove)),
            ScreenInput::Nav(dx, dy) => {
                if dy != 0 {
                    self.ui.drawers.move_sel(dy);
                } else if dx != 0 && !self.ui.drawers.move_across(dx) {
                    out.push(AppCommand::Drawer(DrawerAction::Adjust(dx)));
                }
            }
            ScreenInput::Shoulder(delta) => self.ui.drawers.switch_section(delta),
            ScreenInput::Confirm(false) | ScreenInput::Hints => {}
        }
    }
}
