//! Input on a drawer.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, DrawerAction};
use crate::overlay::drawer::{Drawer, Entry};

impl App {
    /// Act on a screen input while a drawer has focus.
    pub(super) fn route_drawer(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        // A held tab takes the buttons until it is dropped or put back.
        if self.ui.drawers.held().is_some() {
            let action = match input {
                ScreenInput::Confirm(true) | ScreenInput::Hints => DrawerAction::Hold,
                ScreenInput::Cancel => DrawerAction::PutBack,
                ScreenInput::Nav(_, dy) if dy != 0 => DrawerAction::MoveHeld(dy),
                ScreenInput::Nav(dx, _) if dx != 0 => DrawerAction::CarryHeld(dx),
                ScreenInput::Shoulder(delta) => DrawerAction::CarryHeld(delta),
                _ => return,
            };
            out.push(AppCommand::Drawer(action));
            return;
        }
        match input {
            ScreenInput::Confirm(true) => out.push(AppCommand::Drawer(DrawerAction::Activate)),
            ScreenInput::Cancel if self.ui.drawers.nested().is_some() => {
                out.push(AppCommand::Drawer(DrawerAction::CloseNested))
            }
            // B resumes the game; leaving Game Mode is a row of its own.
            ScreenInput::Cancel => self.close_drawer(),
            // X sets a site's own value back to the global one, or closes a tab.
            ScreenInput::ToggleOsk => out.push(AppCommand::Drawer(DrawerAction::Remove)),
            ScreenInput::Nav(dx, dy) => {
                if dy != 0 {
                    self.ui.drawers.move_sel(dy);
                } else if dx != 0 && !self.ui.drawers.move_across(dx) {
                    match self.ui.drawers.drawer() {
                        // No values to step: sideways steps the space, as on the lists.
                        Drawer::QuickTabs => self.ui.drawers.switch_section(dx),
                        Drawer::QuickAccess => {
                            out.push(AppCommand::Drawer(DrawerAction::Adjust(dx)))
                        }
                    }
                }
            }
            ScreenInput::Shoulder(delta) => self.ui.drawers.switch_section(delta),
            // Y is the row's second action.
            ScreenInput::Hints => {
                let action = match self.ui.drawers.row() {
                    Entry::Tag(_) => DrawerAction::RenameTag,
                    _ => DrawerAction::Hold,
                };
                out.push(AppCommand::Drawer(action));
            }
            ScreenInput::Confirm(false) => {}
        }
    }
}
