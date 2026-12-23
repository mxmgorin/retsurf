//! Game Mode's transitions. The active tab's [`TabMode`] says whether the mode
//! is on; what it switches browser-wide (the game's scaling and textures, its
//! maps, the overlays it closes) follows that tab in [`App::sync_game_mode`],
//! so a tab change no transition saw, such as the memory guard closing the
//! game, cannot leave it behind.

use super::{App, AppCommand};
use crate::browser::TabMode;
use crate::config::{Scaling, TextureFilter, TextureLimit};
use crate::event::bindings::{self, Action};
use crate::overlay::drawer::Drawer;
use crate::overlay::osk::OskCommand;

/// Android's Back as the entry hint names it; every Android device has one.
const ANDROID_BACK: &str = "back";

impl App {
    /// Enter Game Mode on the active tab.
    pub(in crate::app) fn enter_game_mode(&mut self, out: &mut Vec<AppCommand>) {
        self.browser.set_mode(TabMode::Game);
        self.sync_game_mode(out);
    }

    /// Leave Game Mode on the active tab.
    pub(in crate::app) fn leave_game_mode(&mut self, out: &mut Vec<AppCommand>) {
        // Only here: a sync that drops the mode may follow a toast of its own.
        self.ui.leave_game_mode();
        self.browser.set_mode(TabMode::Page);
        self.sync_game_mode(out);
    }

    /// Switch Game Mode's browser-wide effects on or off to match the active tab.
    pub(super) fn sync_game_mode(&mut self, out: &mut Vec<AppCommand>) {
        let on = self.browser.in_game_mode();
        if on == self.game_applied {
            return;
        }
        self.game_applied = on;
        match on {
            true => self.apply_game_mode(out),
            false => self.drop_game_mode(),
        }
        log::info!("game mode: {on}");
    }

    /// Switch the mode's effects on, closing whatever overlay is up: the point
    /// is that the page owns the input, and an overlay would still hold it.
    fn apply_game_mode(&mut self, out: &mut Vec<AppCommand>) {
        // The mode has nothing to route through without its maps, and this is
        // the one path in.
        self.game_mode();
        // Read at entry, not at startup: a pad can be plugged in later, and the
        // gestures named have to be the ones the tables actually hold.
        let keys: Vec<(String, Drawer)> = match cfg!(target_os = "android") && !self.kiosk {
            true => vec![(ANDROID_BACK.to_string(), Drawer::QuickAccess)],
            false => bindings::game_mode_key_gestures(Action::QuickAccess)
                .into_iter()
                .take(1)
                .map(|gesture| (gesture, Drawer::QuickAccess))
                .collect(),
        };
        let hint = crate::ui::game_mode_hint(
            &self.event_handler.game_drawer_gestures(),
            &keys,
            self.event_handler.hardware_input(),
        );
        self.ui.enter_game_mode(hint);
        self.browser
            .set_game_scaling(self.config.game_mode.view.scaling);
        let view = &self.config.game_mode.view;
        self.browser
            .set_game_textures(view.texture_limit, view.texture_filter);
        self.ui.osk(OskCommand::Hide, &self.browser, out);
        self.ui.hub.close();
        self.ui.hints.hide();
        if self.ui.settings.visible() {
            self.settings_close(out);
        }
    }

    /// Switch the mode's effects off, closing the panel.
    fn drop_game_mode(&mut self) {
        self.ui.drawers.close();
        self.browser.set_game_scaling(Scaling::None);
        self.browser
            .set_game_textures(TextureLimit::Full, TextureFilter::default());
        // A pad the map asked for exists only while the map runs.
        self.browser.drop_mapped_pad();
    }
}
