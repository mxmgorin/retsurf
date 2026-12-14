//! Input on the Hub.

use super::ScreenInput;
use crate::app::command::AppCommand;
use crate::app::App;

impl App {
    /// Act on a screen input while the Hub has focus.
    pub(super) fn route_hub(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => self.hub_open_selected(out),
            ScreenInput::Cancel => self.ui.hub.close(),
            // X deletes the highlighted entry (closes a tab in the Tabs section).
            ScreenInput::ToggleOsk => self.delete_hub_selection(),
            ScreenInput::Nav(dx, dy) => self.ui.hub.nav(dx, dy),
            ScreenInput::Hints => self.hub_y_action(),
            ScreenInput::Shoulder(delta) => self.ui.hub.switch_section(delta),
            ScreenInput::Confirm(false) => {}
        }
    }
}
