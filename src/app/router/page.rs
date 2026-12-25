//! Input on the bare page, hint mode's included.

use super::ScreenInput;
use crate::app::App;
use crate::app::command::{AppCommand, InputCommand};
use crate::browser::BrowserCommand;
use crate::overlay::hints;
use std::time::{Duration, Instant};

impl App {
    /// Act on a screen input while the page has focus.
    pub(super) fn route_page(&mut self, input: ScreenInput, out: &mut Vec<AppCommand>) {
        match input {
            ScreenInput::Confirm(pressed) => self.primary_action(pressed),
            // B is also the only way out of a page holding fullscreen.
            ScreenInput::Cancel => self.page_back(),
            ScreenInput::ToggleOsk => self.show_osk(out),
            // With no overlay open the handler forwards the arrows to the page.
            ScreenInput::Nav(..) => {}
            ScreenInput::Hints => {
                self.ui.hints_begin_collect();
                self.browser.collect_hints(self.config.link_hints.colors);
            }
            ScreenInput::Shoulder(delta) => self.step_history(delta),
        }
    }

    /// Leave fullscreen while the page holds it, else go back a page.
    pub(super) fn page_back(&mut self) {
        let command = match self.browser.is_fullscreen() {
            true => BrowserCommand::ExitFullscreen,
            false => BrowserCommand::Back,
        };
        self.browser.execute_command(&command, &self.config);
    }

    /// Go back a page for a negative `delta`, else forward.
    pub(super) fn step_history(&mut self, delta: i32) {
        let cmd = if delta < 0 {
            BrowserCommand::Back
        } else {
            BrowserCommand::Forward
        };
        self.browser.execute_command(&cmd, &self.config);
    }

    /// Offer hint mode an input intent and carry out what it asks; whether it
    /// took it.
    pub(super) fn hints_input(&mut self, command: &InputCommand) -> bool {
        let cx = hints::Context {
            hold: Duration::from_millis(self.config.controls.hold_ms),
            now: Instant::now(),
            area: (self.ui.browser_area_width(), self.ui.browser_area_height()),
            cursor: self.ui.cursor_browser_rel(),
        };
        match self.ui.hints.read(command, &cx) {
            hints::Reading::Pass => return false,
            hints::Reading::Taken => {}
            hints::Reading::Click((x, y)) => self.click_page(x, y),
            hints::Reading::OpenInBackground(url) => self.browser.open_tab_background(&url),
            hints::Reading::Scroll { dy, at: (x, y) } => {
                self.ui.scroll_page(&self.browser, 0.0, dy, x, y);
            }
        }
        true
    }

    /// Click the page at a browser-relative point: a synthetic mouse move + press +
    /// release, so JS click handlers fire like for a real click.
    fn click_page(&mut self, x: f32, y: f32) {
        for pressed in [true, false] {
            self.page_button(sdl2::mouse::MouseButton::Left, x, y, pressed);
        }
    }

    /// Press or release `button` on the page at a browser-relative point. A
    /// press also takes keyboard focus off the chrome's text fields.
    pub(super) fn page_button(
        &mut self,
        button: sdl2::mouse::MouseButton,
        x: f32,
        y: f32,
        pressed: bool,
    ) {
        // egui drops a field's focus only on a pointer press it sees itself.
        if pressed {
            self.ui.drop_keyboard_focus();
        }
        self.browser.mouse_move(x, y);
        self.browser.mouse_button(button, x, y, pressed);
    }

    /// The A button with no overlay up: click the page in Servo or the egui
    /// toolbar — whichever the cursor is currently over.
    fn primary_action(&mut self, pressed: bool) {
        self.ui.press_cursor(pressed);
        if self.ui.cursor_over_browser() {
            let (x, y) = self.ui.cursor_browser_rel();
            self.page_button(sdl2::mouse::MouseButton::Left, x, y, pressed);
        } else {
            self.ui.click_ui(pressed, &mut self.window);
        }
    }
}
