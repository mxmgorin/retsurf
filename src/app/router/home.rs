//! Input on the Home overlay.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, HomeAction};
use crate::overlay::osk::OskCommand;

impl App {
    /// Act on a screen input while Home has focus.
    pub(super) fn route_home(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            // A opens the OSK to type into the search field, or opens the
            // focused bookmark (see [`App::home_confirm`]).
            ScreenInput::Confirm(true) => self.home_confirm(out),
            // B on Home goes back like a normal page.
            ScreenInput::Cancel => self.page_back(),
            ScreenInput::ToggleOsk => {
                // The keyboard takes over — leave hint mode.
                self.ui.hints.hide();
                // On a Home tile X removes its bookmark instead.
                let at = self
                    .ui
                    .home
                    .tile()
                    .and_then(|tile| self.ui.home_bookmark_at(tile));
                if let Some(at) = at {
                    self.remove_bookmark(at);
                    return;
                }
                // X types into the search field, or into the address bar when
                // the page shows none.
                match self.config.home.search.shown() {
                    true => self.ui.home.focus_search(),
                    false => self.ui.focus_address_bar(&self.browser),
                }
                self.ui.osk(OskCommand::Show, &self.browser, out);
            }
            ScreenInput::Nav(dx, dy) => self.ui.home_move(dx, dy),
            // Y opens a tile's options.
            ScreenInput::Hints => {
                if let Some(tile) = self.ui.home.tile() {
                    self.open_options(tile);
                }
            }
            // L1/R1 cycle the grid's filter.
            ScreenInput::Shoulder(delta) => self.home_action(&HomeAction::StepFilter(delta), out),
            ScreenInput::Confirm(false) => {}
        }
    }
}
