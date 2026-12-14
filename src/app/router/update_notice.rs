//! Input on the notice of a newer build.

use super::ScreenInput;
use crate::app::command::{AppCommand, UpdateNoticeAction};
use crate::app::App;

impl App {
    /// Act on a screen input while the update notice has focus.
    pub(super) fn route_update_notice(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => {
                out.push(AppCommand::UpdateNotice(UpdateNoticeAction::Activate))
            }
            ScreenInput::Cancel => out.push(AppCommand::UpdateNotice(UpdateNoticeAction::Cancel)),
            ScreenInput::Nav(dx, _) => {
                let state = self.ui.update.snapshot();
                self.ui.update_notice.move_sel(dx, &state);
            }
            ScreenInput::Confirm(false)
            | ScreenInput::ToggleOsk
            | ScreenInput::Hints
            | ScreenInput::Shoulder(_) => {}
        }
    }
}
