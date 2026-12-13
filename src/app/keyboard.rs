//! Raising a keyboard for the text field that holds focus: the on-screen one
//! (`[osk] auto_show`), and on Android the system's.

use super::{App, AppCommand};
use crate::overlay::osk::auto_show::{self, AutoShow};
use crate::overlay::osk::OskCommand;
use crate::ui::Focus;
use std::time::Instant;

/// What the keyboards carry from one pass to the next.
pub(super) struct Keyboard {
    /// When the on-screen keyboard rises by itself.
    auto_show: AutoShow,
    /// Whether the last pass asked for the system keyboard.
    #[cfg(target_os = "android")]
    system_up: bool,
}

impl Keyboard {
    pub(super) fn new() -> Self {
        Self {
            auto_show: AutoShow::new(),
            #[cfg(target_os = "android")]
            system_up: false,
        }
    }
}

impl App {
    /// Raise or drop the keyboards after the pass's input and UI, once focus
    /// has settled.
    pub(super) fn sync_keyboards(&mut self, out: &mut Vec<AppCommand>) {
        if self.config.osk.auto_show {
            self.auto_show_osk(out);
        }
        // Android raises the system soft keyboard to match focus; desktop
        // leaves SDL's always-on text input alone and uses the OSK.
        #[cfg(target_os = "android")]
        self.sync_system_keyboard();
    }

    /// Open the on-screen keyboard for a text field just focused or tapped again,
    /// unless a physical keyboard or mouse reached it.
    fn auto_show_osk(&mut self, out: &mut Vec<AppCommand>) {
        let focus = self.ui.focus();
        let frame = auto_show::Frame {
            tapped: self.event_handler.take_tap(),
            chrome: self.ui.wants_keyboard(),
            page: self.browser.text_input_wants_keyboard(),
            osk_open: focus == Focus::Osk,
            home: focus == Focus::Home,
            // A physical keyboard types already; Android raises its own instead.
            needed: !self.event_handler.hardware_input()
                && !(cfg!(target_os = "android") && self.config.controls.system_keyboard),
            now: Instant::now(),
        };
        let outcome = self.keyboard.auto_show.read(&frame);
        if outcome.settling {
            self.ui.request_repaint();
        }
        if outcome.show {
            self.ui.osk(OskCommand::Show, &self.browser, out);
        }
    }

    /// Raise the system keyboard while a text field holds focus; one the system
    /// closed (Back) takes that focus with it.
    #[cfg(target_os = "android")]
    fn sync_system_keyboard(&mut self) {
        use crate::platform::window;
        // Re-raising it would swallow every Back.
        if self.keyboard.system_up && !window::text_input_active() {
            self.ui.drop_keyboard_focus();
            self.browser.dismiss_text_input();
        }
        // Not under the OSK: SDL's text view then takes the stick's motion events.
        let osk_up = self.ui.focus() == Focus::Osk;
        let want = self.config.controls.system_keyboard
            && !osk_up
            && (self.ui.wants_keyboard() || self.browser.text_input_focused());
        window::set_text_input(want);
        self.keyboard.system_up = want;
    }
}
