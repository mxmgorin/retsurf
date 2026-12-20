//! [`AppUi`]'s overlay coordinators: the [`Focus`] precedence the router matches
//! on, OSK input routing, and the per-overlay passthroughs (Hub, settings,
//! Home, hints) the router and app drive.

use super::{AppUi, OskField, settings};
use crate::{
    app::command::{AppCommand, SettingsAction},
    browser::{AppBrowser, PageValues, SpaceId},
    config::{AppConfig, OskStyle, PadLayout},
    overlay::hints::{Hint, HintLabels},
    overlay::osk::{OskCommand, OskTarget, PadInput, Reading},
};
use egui_sdl2::egui;

/// Which surface owns contextual input (Confirm, Cancel, overlay `Nav`): one
/// precedence order over the visibility flags, so routing never re-combines
/// `*_visible()` checks. The OSK outranks the modal prompt, being typed through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    /// The on-screen keyboard — above everything, including the modal prompt.
    Osk,
    /// A modal page prompt (select picker / JS dialog) with no keyboard over it.
    Prompt,
    /// The confirmation popup, over whatever opened it.
    Confirm,
    /// The intro's cards, up until finished or skipped.
    Intro,
    /// The startup notice of a newer build.
    UpdateNotice,
    /// A drawer, beside the page or the still-running game, or over the
    /// bookmarks to set one.
    Drawer,
    /// The full-screen lists: the Hub or the bookmarks.
    Hub,
    /// Its map list and one map's rows, opened from it.
    GameInputMaps,
    /// Its map editor, opened from a map.
    GameMapEdit,
    /// The full-screen settings overlay (the on-screen keyboard can open over it
    /// to type into a text field, hence it ranks below `Osk`).
    Settings,
    /// Link-hint navigation.
    Hints,
    /// The Home overlay (active tab is on `retsurf:home`).
    Home,
    /// The card over a page unloaded to free memory (active tab is on
    /// `retsurf:unloaded`).
    Unloaded,
    /// No overlay: input goes to the page or the toolbar.
    Page,
}

impl Focus {
    /// One of Game Mode's own screens: the map list, the map editor.
    /// Exhaustive so a new variant must place itself.
    pub fn is_game_screen(self) -> bool {
        match self {
            Focus::GameInputMaps | Focus::GameMapEdit => true,
            Focus::Drawer
            | Focus::Osk
            | Focus::Prompt
            | Focus::Confirm
            | Focus::Intro
            | Focus::UpdateNotice
            | Focus::Hub
            | Focus::Settings
            | Focus::Hints
            | Focus::Home
            | Focus::Unloaded
            | Focus::Page => false,
        }
    }

    /// Overlays that own the device outright, so a browser-level shortcut — tab
    /// switching, reload, back/forward — must not fire underneath them.
    pub fn takes_over(self) -> bool {
        match self {
            Focus::Settings
            | Focus::Confirm
            | Focus::Intro
            | Focus::UpdateNotice
            | Focus::Drawer
            | Focus::GameInputMaps
            | Focus::GameMapEdit => true,
            Focus::Osk
            | Focus::Prompt
            | Focus::Hub
            | Focus::Hints
            | Focus::Home
            | Focus::Unloaded
            | Focus::Page => false,
        }
    }

    /// Overlays that let through only the actions that fire in the settings
    /// (see [`Action::fires_in_settings`]). Exhaustive so a new variant must
    /// place itself.
    ///
    /// [`Action::fires_in_settings`]: crate::event::bindings::Action::fires_in_settings
    pub fn settings_actions_only(self) -> bool {
        match self {
            Focus::Settings | Focus::Intro => true,
            Focus::Osk
            | Focus::Prompt
            | Focus::Confirm
            | Focus::UpdateNotice
            | Focus::Hub
            | Focus::Drawer
            | Focus::GameInputMaps
            | Focus::GameMapEdit
            | Focus::Hints
            | Focus::Home
            | Focus::Unloaded
            | Focus::Page => false,
        }
    }
}

/// Where typed input lands while the keyboard is up — one ladder (see
/// [`AppUi::osk_destination`]), so the routing and the caret parking that both
/// hang off it cannot drift.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OskDest {
    Prompt,
    Settings,
    Capture,
    GameName,
    OptionsText,
    LayerName,
    SearchEngine,
    Home,
    AddressBar,
    Page,
}

impl AppUi {
    /// The current input owner — see [`Focus`] for the precedence.
    #[inline]
    pub fn focus(&self) -> Focus {
        if self.osk.visible {
            Focus::Osk
        } else {
            self.focus_below_osk()
        }
    }

    /// The precedence below the keyboard — what the OSK would type into, and
    /// what [`Self::focus`] returns once it is down.
    fn focus_below_osk(&self) -> Focus {
        if self.prompt.visible() {
            Focus::Prompt
        } else if self.confirm.visible() {
            Focus::Confirm
        } else if self.intro.visible() {
            Focus::Intro
        } else if self.update_notice.visible() {
            Focus::UpdateNotice
        } else if self.drawers.visible {
            Focus::Drawer
        } else if self.hub.visible {
            Focus::Hub
        } else if self.input_maps.visible() {
            Focus::GameInputMaps
        } else if self.map_edit.visible() {
            Focus::GameMapEdit
        } else if self.settings.visible() {
            Focus::Settings
        } else if self.hints.visible {
            Focus::Hints
        } else if self.home_active {
            Focus::Home
        } else if self.unloaded.visible() {
            Focus::Unloaded
        } else {
            Focus::Page
        }
    }

    /// Where the keyboard types, derived from the focus underneath it. The
    /// sub-branches are what the plain focus cannot say: a prompt without a
    /// text field, a settings row that is not text, a picker or a rename.
    fn osk_destination(&self) -> OskDest {
        match self.focus_below_osk() {
            Focus::Prompt if self.prompt.has_text_field() => OskDest::Prompt,
            // The map editor turned the keyboard into a key picker.
            Focus::GameMapEdit if self.map_edit.picking().is_some() => OskDest::Capture,
            // A map being renamed or copied: the keyboard types its name.
            Focus::GameInputMaps if self.input_maps.naming().is_some() => OskDest::GameName,
            // A bookmark being renamed or tagged from its options.
            Focus::Drawer if self.drawers.naming().is_some() => OskDest::OptionsText,
            // A layer being added or renamed in the map editor.
            Focus::GameMapEdit if self.map_edit.naming().is_some() => OskDest::LayerName,
            Focus::Settings if self.settings.engine_typing() => OskDest::SearchEngine,
            Focus::Settings if self.settings.selected_is_text() => OskDest::Settings,
            // On Home, typed text goes to its own search field, not
            // the address bar (which only ever shows `retsurf:home` there).
            Focus::Home if self.home_config.search.shown() => OskDest::Home,
            _ if self.address_bar_editing() => OskDest::AddressBar,
            _ => OskDest::Page,
        }
    }

    /// Apply an [`OskCommand`] to the on-screen keyboard, routing typed input
    /// by [`Self::osk_destination`].
    pub fn osk(&mut self, cmd: OskCommand, browser: &AppBrowser, commands: &mut Vec<AppCommand>) {
        self.osk.set_picking(self.map_edit.picking().is_some());
        let target = match self.osk_destination() {
            OskDest::Prompt => OskTarget::Prompt(self.prompt.input_mut()),
            // Typing lands in the draft (the OSK only opens over a text row —
            // see `App::settings_confirm`).
            OskDest::Settings => {
                OskTarget::Settings(self.settings.selected_text_mut().expect("text row"))
            }
            OskDest::Capture => OskTarget::Capture(self.map_edit.picked_mut()),
            OskDest::GameName => {
                OskTarget::GameName(self.input_maps.naming_text_mut().expect("naming"))
            }
            OskDest::OptionsText => OskTarget::OptionsText(
                self.drawers
                    .naming_text_mut()
                    .expect("OptionsText is routed only while the menu names a bookmark"),
            ),
            OskDest::LayerName => OskTarget::LayerName(
                self.map_edit
                    .naming_text_mut()
                    .expect("LayerName is routed only while the editor names a layer"),
            ),
            OskDest::SearchEngine => OskTarget::SearchEngine(
                self.settings
                    .engine_text_mut()
                    .expect("SearchEngine is routed only while the engine list types"),
            ),
            OskDest::Home => OskTarget::Home(self.home.input_mut()),
            OskDest::AddressBar => OskTarget::AddressBar,
            OskDest::Page => OskTarget::Page,
        };
        let to_page = matches!(target, OskTarget::Page);
        let shown = self.osk.visible;
        if matches!(cmd, OskCommand::Show) {
            self.osk_on_address_bar = matches!(target, OskTarget::AddressBar);
        }
        self.osk.handle(cmd, target, browser, commands);
        // Only the page can scroll a covered field out; the lift is applied once
        // the keyboard's height is known (see `update`).
        if to_page && matches!(cmd, OskCommand::Show) {
            self.osk_lift_pending = true;
        }
        // A map's name is committed by Enter, which writes a file; putting
        // the keyboard away is how that is called off.
        let dismissed = shown && !self.osk.visible && !self.osk.submitted();
        if matches!(cmd, OskCommand::Hide) || dismissed {
            self.input_maps.take_naming();
            self.map_edit.take_naming();
            self.settings.drop_engine_typing();
            self.drawers.take_naming();
        }
    }

    pub fn set_osk_style(&mut self, style: OskStyle) {
        self.osk.set_style(style);
    }

    pub fn set_pad_layout(&mut self, layout: PadLayout) {
        self.pad_layout = layout;
        self.osk.set_pad_layout(layout);
    }

    pub fn osk_clipped(&self) -> (f32, f32) {
        self.osk.clipped()
    }

    /// Whether the keyboard has focus and a button `input` means something to it.
    pub fn osk_takes(&mut self, input: PadInput) -> bool {
        self.osk.set_picking(self.map_edit.picking().is_some());
        self.focus() == Focus::Osk && self.osk.takes(input)
    }

    /// Offer the keyboard a pad input; whether it took it.
    pub fn osk_input(
        &mut self,
        input: PadInput,
        browser: &AppBrowser,
        commands: &mut Vec<AppCommand>,
    ) -> bool {
        self.osk.set_picking(self.map_edit.picking().is_some());
        match self.osk.read(input) {
            Reading::Pass => false,
            // The analog tick asks for no repaint of its own.
            Reading::Drawn(changed) => {
                if changed {
                    self.request_repaint();
                }
                true
            }
            Reading::Command(cmd) => {
                self.osk(cmd, browser, commands);
                true
            }
        }
    }

    /// The egui text field the OSK types into — [`Self::osk_destination`] with
    /// the no-egui-caret cases collapsed to `None` (the page, a settings row's
    /// painted text, the picker and the rename the OSK draws itself).
    pub(super) fn osk_target_field(&self) -> OskField {
        if !self.osk.visible {
            return OskField::None;
        }
        match self.osk_destination() {
            OskDest::Prompt => OskField::Prompt,
            OskDest::Home => OskField::Home,
            OskDest::AddressBar => OskField::AddressBar,
            OskDest::OptionsText
            | OskDest::GameName
            | OskDest::LayerName
            | OskDest::SearchEngine => OskField::Row,
            OskDest::Settings | OskDest::Capture | OskDest::Page => OskField::None,
        }
    }

    /// Open the Hub. It takes over the stick and A, so the other user overlays
    /// close — input focus and draw order can never disagree.
    #[inline]
    pub fn hub_open(&mut self) {
        self.osk.hide();
        self.hints.hide();
        self.hub.open();
    }

    /// Open the tabs screen on the space of the tab at `tab`, among tabs in
    /// `spaces`; it takes over as the Hub does.
    #[inline]
    pub fn tabs_open(&mut self, tab: usize, spaces: Vec<SpaceId>) {
        self.osk.hide();
        self.hints.hide();
        self.hub.open_tabs(tab, spaces);
    }

    /// Open the bookmarks screen, which takes over as the Hub does.
    #[inline]
    pub fn bookmarks_open(&mut self) {
        self.osk.hide();
        self.hints.hide();
        self.hub.open_bookmarks();
    }

    /// Open the settings overlay, seeding its draft from the live config. Like
    /// the Hub it takes over the stick and A, so the other user overlays close.
    #[inline]
    pub fn settings_open(&mut self, config: &AppConfig, page: Option<PageValues>) {
        self.osk.hide();
        self.hints.hide();
        self.hub.close();
        self.settings.open(config);
        self.settings.set_page(page);
    }

    /// Close the settings overlay, handing back its edited config and bindings
    /// drafts so the app can save them and re-apply what changes live. `None`
    /// when it was not open.
    #[inline]
    pub fn settings_close(&mut self) -> Option<(AppConfig, Option<inputbind::Store>)> {
        self.settings.close()
    }

    /// Move the settings selection by `dy` rows. On the About section the update block's
    /// row count depends on the live update state (a release-notes link appears when
    /// an update is available), so it's resolved here and handed to the nav.
    #[inline]
    pub fn settings_move(&mut self, dy: i32) {
        let update_rows = settings::update_row_count(&self.update.snapshot());
        self.settings.move_sel(dy, update_rows);
    }

    /// A on the focused About-tab row: in the update block, the primary action
    /// (row 0) or the release-notes link (row 1); past it, the static link at
    /// `sel - update_rows`. `None` when the row has nothing to do (work running).
    pub fn about_activate(&self) -> Option<SettingsAction> {
        let sel = self.settings.selected();
        let state = self.update.snapshot();
        let update_rows = settings::update_row_count(&state);
        if sel < update_rows {
            if sel == 0 {
                settings::update_command(&state)
            } else {
                settings::release_link(&state).map(SettingsAction::OpenLink)
            }
        } else {
            crate::overlay::settings::about_info()
                .focusable()
                .nth(sel - update_rows)
                .map(|link| SettingsAction::OpenLink(link.url.to_string()))
        }
    }

    /// The event handler notes which device produced the latest input, so hint
    /// mode can pick its code alphabet (typed letters vs gamepad combos) when it
    /// opens. `true` = keyboard.
    #[inline]
    pub fn note_input_keyboard(&mut self, keyboard: bool) {
        self.last_input_keyboard = keyboard;
    }

    /// Mirror whether the active tab is on Home (each frame); entry
    /// resets the overlay to an empty search field. Returns whether it changed —
    /// without a follow-up repaint the idle loop never paints the fresh overlay.
    #[inline]
    pub fn set_home_active(&mut self, active: bool) -> bool {
        let changed = active != self.home_active;
        if active && !self.home_active {
            self.home.reset();
        }
        self.home_active = active;
        changed
    }

    /// Move the Home selection by one dominant-axis step across the
    /// bookmark grid.
    #[inline]
    pub fn home_move(&mut self, dx: i32, dy: i32) {
        let count = self.home_visible().len();
        self.home.move_sel(dx, dy, count);
    }

    /// Hint mode opened: a collection round was started in the browser. The code
    /// alphabet follows the device that triggered it (typed letters from the
    /// keyboard, button combos from the pad) — fixed for the whole session.
    #[inline]
    pub fn hints_begin_collect(&mut self) {
        let labels = if self.last_input_keyboard {
            HintLabels::Keyboard
        } else {
            HintLabels::Gamepad
        };
        self.hints.begin_collect(labels);
    }

    /// Fresh clickable rects from the page. Selection lands near the previous
    /// one (a post-scroll refresh) or near the gamepad cursor (mode entry).
    pub fn hints_apply(&mut self, rects: Vec<Hint>) {
        let near = self.hints.anchor(self.cursor_browser_rel());
        // Combo codes are ordered from the viewport top-center (browser-relative),
        // so the nearest-to-top hints get the shortest codes.
        let top_center = (self.webview_rect.width() / 2.0, 0.0);
        self.hints.show(rects, near, top_center);
    }

    /// Focuses the address bar with its text selected, so typing replaces it.
    pub fn focus_address_bar(&self, browser: &AppBrowser) {
        super::toolbar::begin_edit(&self.egui_ctx, &mut browser.get_state_mut());
    }

    /// Whether the latest input came from the keyboard rather than a pad.
    pub fn last_input_keyboard(&self) -> bool {
        self.last_input_keyboard
    }

    /// Whether the address-bar text field currently holds keyboard focus (also
    /// guards plain-key keyboard shortcuts in the event handler).
    pub fn address_bar_focused(&self) -> bool {
        self.field_focused(super::ids::LOCATION)
    }

    /// Whether the address bar is being typed into, by keyboard or OSK.
    pub(super) fn address_bar_editing(&self) -> bool {
        self.address_bar_focused() || (self.osk.visible && self.osk_on_address_bar)
    }

    /// Whether Home's search field holds egui keyboard focus (a desktop
    /// click into it). While it does, arrow keys edit text rather than moving the
    /// Home selection, and plain-key shortcuts are muted.
    pub fn home_field_editing(&self) -> bool {
        self.field_focused(super::ids::HOME_SEARCH)
    }

    /// Whether the chrome text field `id` holds egui keyboard focus.
    fn field_focused(&self, id: &str) -> bool {
        self.egui_ctx.memory(|m| m.has_focus(egui::Id::new(id)))
    }
}
