//! Input on the intro's cards.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, IntroAction};

impl App {
    /// Act on a screen input while the intro has focus.
    pub(super) fn route_intro(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(true) => out.push(AppCommand::Intro(IntroAction::Next)),
            ScreenInput::Cancel => out.push(AppCommand::Intro(IntroAction::Back)),
            ScreenInput::ToggleOsk => out.push(AppCommand::Intro(IntroAction::Skip)),
            // Up/Down moves between rows, Left/Right steps the focused value.
            ScreenInput::Nav(dx, dy) => {
                if dy != 0 {
                    self.ui.intro.move_sel(dy);
                } else if dx != 0 {
                    out.push(AppCommand::Intro(IntroAction::Adjust(dx)));
                }
            }
            ScreenInput::Confirm(false) | ScreenInput::Hints | ScreenInput::Shoulder(_) => {}
        }
    }
}
