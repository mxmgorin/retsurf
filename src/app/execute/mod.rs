//! Command dispatch: turning an [`AppCommand`] into effects on the browser, UI,
//! and config. The main loop ([`super::App::run`]) drains its command queue
//! through [`App::execute_command`]; the per-overlay action helpers it fans out
//! to (Hub / settings / Home / bookmarks) live here too. Input intents are
//! mapped earlier, in [`super::router`].

mod bookmarks;
pub(super) use bookmarks::SiteSeen;
mod game;
mod intro;

use super::{
    App, AppCommand, HomeAction, HubAction, InputCommand, PromptAction, SettingsAction,
    UpdateNoticeAction,
};
use crate::app::command::{ConfirmAction, DrawerAction, UnloadedAction};
use crate::browser::{BrowserCommand, PageValue, PageValues};
use crate::config::{AppConfig, HomeBookmarksConfig};
use crate::data::bookmarks::{Filter, Launch};
use crate::overlay::confirm::Ask;
use crate::overlay::drawer::{Drawer, Entry};
use crate::overlay::hub::{Screen, Section};
use crate::overlay::osk::{Edit, OskCommand};
use crate::overlay::settings::{Door, SettingsSection, Task};
use crate::overlay::unloaded;
use crate::overlay::update_notice::Choice;
use crate::ui::{Focus, Toast, bookmark_label};
use crate::update::UpdateState;
use egui_phosphor::bold;

impl App {
    pub(super) fn execute_command(&mut self, command: &AppCommand, out: &mut Vec<AppCommand>) {
        if self.kiosk && !command.in_kiosk() {
            return;
        }
        // Game Mode shrinks the vocabulary to its own, so a shortcut resolved
        // under one of its overlays cannot act on the browser behind it.
        let settings_up = self.ui.settings.visible() && command.keeps_the_page();
        if (self.browser.in_game_mode() || self.ui.game_screen())
            && !command.in_game_mode()
            && !settings_up
        {
            return;
        }
        // An overlay that owns the device keeps a shortcut off what it covers; the
        // settings keep their own, and Quick Tabs takes those on its tabs.
        let focus = self.ui.focus();
        let own = focus == Focus::Settings && matches!(command, AppCommand::Settings(_));
        let tabs = self.quick_tabs_active()
            && matches!(
                command,
                AppCommand::CloseTab | AppCommand::Hub(HubAction::NewTab)
            );
        if focus.takes_over() && !command.in_game_mode() && !own && !tabs {
            return;
        }
        match command {
            AppCommand::Shutdown => self.shutdown(),
            AppCommand::Persist => self.persist(),
            // On a window resize, size the browser to the new central area straight
            // away from the actual window (egui's reactive sizing can lag a frame).
            AppCommand::Resize => {
                self.sync_screen_geometry();
                self.ui.resize_browser(&self.window, &self.browser);
            }
            // The Home action leaves a running bookmark too: the home page is no place to run one.
            AppCommand::Browser(BrowserCommand::Home) => {
                self.end_launch(out);
                self.load(&BrowserCommand::Home, out);
            }
            AppCommand::Browser(BrowserCommand::Load) => self.load(&BrowserCommand::Load, out),
            AppCommand::Browser(command) => self.browser.execute_command(command, &self.config),
            AppCommand::Input(command) => self.route_input(command, out),
            AppCommand::Hub(action) => self.hub_action(action, out),
            AppCommand::ToggleBookmark => self.toggle_current_bookmark(),
            AppCommand::FocusAddressBar => self.focus_address_bar(out),
            AppCommand::CloseTab => self.close_tab(out),
            AppCommand::Drawer(action) => self.drawer_action(action, out),
            AppCommand::GameInputMaps(action) => self.input_maps_action(action, out),
            AppCommand::GameMapEdit(action) => self.map_edit_action(action, out),
            AppCommand::Prompt(action) => match action {
                PromptAction::Activate => self.ui.prompt.activate(),
                PromptAction::Cancel => self.ui.prompt.cancel(),
                PromptAction::ClickSlot(index) => {
                    self.ui.prompt.set_selected(*index);
                    self.ui.prompt.activate();
                }
            },
            AppCommand::Confirm(action) => self.confirm_action(*action, out),
            AppCommand::Settings(action) => self.settings_action(action, out),
            AppCommand::UpdateNotice(action) => self.update_notice_action(action, out),
            AppCommand::Unloaded(action) => self.unloaded_action(action),
            AppCommand::Intro(action) => self.intro_action(action, out),
            AppCommand::Home(action) => self.home_action(action, out),
            AppCommand::UseSearchEngine(i) => self.use_search_engine(*i),
        };

        // Commands drain after `ui.update` built the frame, so a UI change needs
        // a follow-up one. The analog tick's would spin the idle loop.
        if !matches!(
            command,
            AppCommand::Input(InputCommand::Analog(_))
                | AppCommand::Resize
                | AppCommand::Shutdown
                | AppCommand::Persist
        ) {
            self.ui.request_repaint();
        }
    }

    /// Apply a Hub action.
    fn hub_action(&mut self, action: &HubAction, out: &mut Vec<AppCommand>) {
        match action {
            // The gesture toggles the Hub; the toolbar button only ever opens it (it's
            // hidden behind the Hub once shown).
            HubAction::Open => {
                if self.ui.hub.visible {
                    self.ui.hub.close();
                } else {
                    self.open_hub();
                }
            }
            HubAction::Close => self.ui.hub.close(),
            HubAction::SetSection(section) => self.ui.hub.set_section(*section),
            HubAction::Select(index) => self.ui.hub.select(*index),
            HubAction::OpenSelected => self.hub_open_selected(out),
            HubAction::RemoveSelected => self.delete_hub_selection(),
            HubAction::Clear => self.ask_clear(),
            HubAction::OpenUrl(url) => self.open_url(url.clone(), out),
            HubAction::OpenDownload(at) => self.open_download(*at, out),
            HubAction::OpenBookmark(at) => self.open_bookmark(*at, out),
            HubAction::FilterBookmarks(filter) => self.ui.hub.bookmarks.set_filter(filter.clone()),
            HubAction::BookmarkOptions(at) => self.open_bookmark_options(*at),
            HubAction::ToggleBookmark(url) => self.toggle_bookmark(url),
            HubAction::RemoveAt(index) => match self.ui.hub.screen() {
                Screen::Bookmarks => self.remove_bookmark(*index),
                Screen::Hub | Screen::Tabs => self.ui.hub.remove_at(*index),
            },
            HubAction::OpenTab(index) => self.open_tab_at(*index),
            HubAction::CloseTab(index) => self.close_tab_at(*index),
            HubAction::ShowSpace(stop) => self.ui.hub.tabs.show(*stop),
            HubAction::NewTab => match self.quick_tabs_active() {
                true => self.new_tab_from_drawer(),
                false => self.hub_new_tab(),
            },
        }
    }

    /// Ask before clearing the shown Hub section, when it has anything to clear.
    fn ask_clear(&mut self) {
        if let Some(ask) = self.ui.hub.clear_ask() {
            self.ui.confirm.open(ask);
        }
    }

    /// Answer the confirmation popup: an accepted question runs what it asks.
    fn confirm_action(&mut self, action: ConfirmAction, out: &mut Vec<AppCommand>) {
        let Some(ask) = self.ui.confirm.close() else {
            return;
        };
        match action {
            ConfirmAction::Accept => self.run_confirmed(ask, out),
            // Asked once for these values; a change to them asks again.
            ConfirmAction::Dismiss if matches!(ask, Ask::ReloadPage { .. }) => {
                self.reload_declined = Some(PageValues::of(&self.config));
            }
            ConfirmAction::Dismiss => {}
        }
    }

    /// Ask to reload the shown page when it runs settings other than those in
    /// force, unless asked already for these.
    pub(super) fn ask_reload(&mut self) {
        let stale = self.browser.stale_page_values();
        let declined = self.reload_declined.as_ref() == Some(&PageValues::of(&self.config));
        if stale.is_empty() || declined || self.browser.on_home_page() {
            return;
        }
        let game = self.browser.in_game_mode();
        self.ui.confirm.open(Ask::ReloadPage { stale, game });
    }

    /// Do what an accepted `ask` asked.
    fn run_confirmed(&mut self, ask: Ask, out: &mut Vec<AppCommand>) {
        match ask {
            Ask::ClearHistory => self.ui.hub.clear(Section::History),
            Ask::ClearDownloads => self.ui.hub.clear(Section::Downloads),
            Ask::Quit => out.push(AppCommand::Shutdown),
            // Direct, not queued: the mode's command filter drops browser commands.
            Ask::ReloadGame => {
                self.ui.drawers.close();
                self.browser
                    .execute_command(&BrowserCommand::Reload, &self.config);
            }
            Ask::ResetSite { .. } => {
                self.reset_site(out);
                self.refresh_access();
            }
            Ask::RemoveBookmark { id, .. } => {
                if let Some(at) = self.ui.hub.bookmarks.position(&id) {
                    self.drop_bookmark(at);
                }
            }
            Ask::RemoveTag { tag, .. } => self.drop_tag(&tag),
            // A JS preset takes a fresh runtime; the rest, a reload.
            Ask::ReloadPage { stale, .. } if stale.contains(&PageValue::JsPreset) => {
                self.reopen_page();
            }
            Ask::ReloadPage { .. } => {
                self.browser
                    .execute_command(&BrowserCommand::Reload, &self.config);
            }
            Ask::ClearData => self.run_task(Task::ClearData),
            Ask::RestoreDefaults => self.run_task(Task::RestoreDefaults),
        }
    }

    /// Bring the keyboard up on the text it is to edit, selected whole so
    /// typing replaces it.
    pub(super) fn show_osk_selected(&mut self, out: &mut Vec<AppCommand>) {
        self.ui.osk(OskCommand::Show, &self.browser, out);
        self.ui
            .osk(OskCommand::Edit(Edit::SelectAll), &self.browser, out);
    }

    /// Open the Hub on the shown tab, taking its picture for the tab grid
    /// first.
    pub(super) fn open_hub(&mut self) {
        self.ui.hub_open();
    }

    /// Open the tabs screen on the shown tab's space.
    pub(super) fn open_tabs(&mut self) {
        self.browser.capture_thumbnail();
        let (tab, spaces) = (self.browser.active_tab(), self.browser.tab_spaces());
        self.ui.tabs_open(tab, spaces);
    }

    /// The browser tab the tabs screen's highlight points at, or `None` on its
    /// New tab row and other screens.
    fn selected_tab_index(&self) -> Option<usize> {
        self.ui.hub.selected_tab()
    }

    /// Close the tab highlighted in Quick Tabs or on the tabs screen, as X there
    /// does; elsewhere the shown one.
    fn close_tab(&mut self, out: &mut Vec<AppCommand>) {
        let (drawers, hub) = (&self.ui.drawers, &self.ui.hub);
        let hub_tabs = hub.screen() == Screen::Tabs;
        if self.quick_tabs_active() {
            if matches!(drawers.row(), Entry::Tab(_)) {
                out.push(AppCommand::Drawer(DrawerAction::Remove));
            }
        } else if self.ui.focus() == Focus::Hub && hub_tabs {
            self.delete_hub_selection();
        } else {
            self.close_shown_tab();
        }
    }

    /// Whether Quick Tabs has focus with no tab held, so the commands on tabs and
    /// spaces act on it.
    pub(in crate::app) fn quick_tabs_active(&self) -> bool {
        let drawers = &self.ui.drawers;
        self.ui.focus() == Focus::Drawer
            && drawers.drawer() == Drawer::QuickTabs
            && drawers.held().is_none()
    }

    fn close_shown_tab(&mut self) {
        self.close_tab_at(self.browser.active_tab());
        self.ui.toast(Toast::new(bold::X, "Tab closed"));
    }

    /// Focus the tab at `index` and close the Hub.
    fn open_tab_at(&mut self, index: usize) {
        self.browser.switch_to(index);
        self.ui.hub.close();
    }

    /// Close the tab at `index`, resync the Hub's row count, and reclaim what
    /// the torn-down document frees.
    pub(super) fn close_tab_at(&mut self, index: usize) {
        self.browser
            .close_tab(index, &self.config.browser.start_page);
        self.ui.hub.tabs.set_spaces(self.browser.tab_spaces());
        self.heap_trim.schedule();
    }

    /// Open a new tab on Home and close the overlay: on the tabs screen in
    /// the space shown, or on its `+` in a new one.
    fn hub_new_tab(&mut self) {
        if !self.ui.hub.visible || self.ui.hub.screen() != Screen::Tabs {
            self.new_tab();
            return;
        }
        let space = self.ui.hub.tabs.new_tab_space();
        let start = self.config.browser.start_page.clone();
        self.browser.open_tab_in(&start, space);
        self.ui.hub.close();
    }

    /// Open a new tab at the start page and close the Hub.
    fn new_tab(&mut self) {
        let start = self.config.browser.start_page.clone();
        self.browser.open_tab(&start);
        self.ui.hub.close();
    }

    /// Bookmark the current page, or remove its bookmark; never the start
    /// page, and never the bookmark the tab runs.
    pub(super) fn toggle_current_bookmark(&mut self) {
        let url = self.browser.state().shown_url().to_string();
        if url.is_empty() || url == crate::browser::HOME_URL {
            return;
        }
        if self.browser.launched().is_some() && self.ui.hub.is_bookmarked(&url) {
            self.ui
                .toast(Toast::new(bold::BOOKMARK_SIMPLE, "Already in bookmarks"));
            return;
        }
        self.toggle_bookmark(&url);
    }

    /// The store index of the current page's bookmark, unless the tab runs it.
    fn current_bookmark(&self) -> Option<usize> {
        if self.browser.launched().is_some() {
            return None;
        }
        let state = self.browser.state();
        let url = state.shown_url();
        self.ui
            .hub
            .bookmarks
            .all()
            .iter()
            .position(|b| b.url == url)
    }

    /// Bookmark `url` under its open tab's title, or remove its bookmark.
    fn toggle_bookmark(&mut self, url: &str) {
        let bookmarks = &self.ui.hub.bookmarks;
        if let Some(index) = bookmarks.all().iter().position(|b| b.url == url) {
            self.remove_bookmark(index);
            return;
        }
        let title = self
            .browser
            .tabs()
            .into_iter()
            .find(|tab| tab.url == url)
            .map(|tab| tab.title)
            .unwrap_or_default();
        let name = crate::data::bookmarks::name_from_title(&title, url);
        // A page bookmarked in Game Mode is a game.
        let launch = match self.browser.in_game_mode() {
            true => Launch::Game,
            false => Launch::Site,
        };
        self.ui.hub.bookmarks.add(url, name, launch);
        self.ui
            .toast(Toast::new(bold::BOOKMARK_SIMPLE, "Bookmark added"));
    }

    /// Remove the bookmark at `index`; one with more than its address asks
    /// first.
    pub(super) fn remove_bookmark(&mut self, index: usize) {
        let Some(bookmark) = self.ui.hub.bookmarks.all().get(index) else {
            return;
        };
        if bookmark.has_settings() {
            let id = bookmark.id.clone();
            let name = bookmark_label(bookmark);
            self.ui.confirm.open(Ask::RemoveBookmark { id, name });
            return;
        }
        self.drop_bookmark(index);
    }

    /// Remove the bookmark at `index` at once, closing a drawer that showed it.
    fn drop_bookmark(&mut self, index: usize) {
        self.ui.drawers.close();
        self.ui.hub.bookmarks.remove(index);
        self.ui
            .toast(Toast::new(bold::BOOKMARK_SIMPLE, "Bookmark removed"));
    }

    /// Open the highlighted Hub entry (the **A** button / Enter). In Tabs this
    /// switches to the tab (or opens a new one on the "+ New tab" row); in the URL
    /// sections it loads the entry. Closes the Hub either way.
    pub(super) fn hub_open_selected(&mut self, out: &mut Vec<AppCommand>) {
        if self.ui.hub.screen() == Screen::Bookmarks {
            if let Some(at) = self.ui.hub.bookmarks.selected_index() {
                self.open_bookmark(at, out);
            }
        } else if self.ui.hub.screen() == Screen::Tabs {
            match self.selected_tab_index() {
                Some(index) => self.open_tab_at(index),
                None => self.hub_new_tab(),
            }
        } else if self.ui.hub.clear_selected() {
            self.ask_clear();
        } else if self.ui.hub.section() == Section::Downloads {
            // A on an active/failed download has nothing to open — keep the Hub
            // up so the user can watch the progress; other sections close.
            if let Some(at) = self.ui.hub.downloads.selected_entry() {
                self.open_download(at, out);
            }
        } else if let Some(url) = self.ui.hub.selected_url() {
            self.open_url(url, out);
        } else {
            self.ui.hub.close();
        }
    }

    /// Delete the highlighted Hub entry (the **X** button / Delete). In Tabs this
    /// closes the tab; in the URL sections it removes the bookmark / history entry.
    pub(super) fn delete_hub_selection(&mut self) {
        match self.ui.hub.screen() {
            Screen::Bookmarks => {
                if let Some(index) = self.ui.hub.bookmarks.selected_index() {
                    self.remove_bookmark(index);
                }
            }
            Screen::Tabs => {
                if let Some(index) = self.selected_tab_index() {
                    self.close_tab_at(index);
                }
            }
            Screen::Hub => self.ui.hub.remove_selected(),
        }
    }

    /// The selected entry's second action: bookmark it in History or Tabs,
    /// fetch a failed download again, or open a bookmark's options.
    pub(super) fn hub_y_action(&mut self) {
        match self.ui.hub.screen() {
            Screen::Bookmarks => {
                if let Some(at) = self.ui.hub.bookmarks.selected_index() {
                    self.open_bookmark_options(at);
                }
                return;
            }
            Screen::Tabs => {
                let tab = self
                    .selected_tab_index()
                    .and_then(|index| self.browser.tabs().into_iter().nth(index));
                if let Some(tab) = tab.filter(|tab| self.ui.hub.can_toggle_bookmark(tab)) {
                    self.toggle_bookmark(&tab.url);
                }
                return;
            }
            Screen::Hub => {}
        }
        match self.ui.hub.section() {
            Section::History => {
                if let Some(url) = self.ui.hub.selected_url() {
                    self.toggle_bookmark(&url);
                }
            }
            Section::Downloads => {
                let downloads = &self.ui.hub.downloads;
                let Some(at) = downloads.selected_entry() else {
                    return;
                };
                let Some(url) = downloads.failed_url(at).map(str::to_owned) else {
                    return;
                };
                if self.browser.download(&url) {
                    self.ui.hub.downloads.remove(at);
                }
            }
        }
    }

    /// Apply a settings-overlay action (see [`crate::overlay::settings`]).
    fn settings_action(&mut self, action: &SettingsAction, out: &mut Vec<AppCommand>) {
        match action {
            // Re-triggering the gesture while it is open closes it, like the Hub.
            SettingsAction::Open => {
                if self.ui.settings.visible() {
                    self.settings_close(out);
                } else {
                    self.open_settings(None);
                }
            }
            SettingsAction::Close => self.settings_close(out),
            SettingsAction::SetSection(section) => self.ui.settings.set_section(*section),
            SettingsAction::Select(index) => self.ui.settings.set_selected(*index),
            SettingsAction::Activate => self.settings_confirm(out),
            SettingsAction::Adjust(dx) => self.ui.settings.adjust(*dx),
            // A link on the About section: save & close like a normal exit, then load
            // it in the focused tab (open_url also tidies the Hub, harmless here).
            SettingsAction::OpenLink(url) => {
                self.settings_close(out);
                self.open_url(url.clone(), out);
            }
            // Binding capture (the binding list): the gesture performed, bound
            // to the listening action. The raw input comes from the event loop.
            SettingsAction::CaptureBinding { gesture, keyboard } => {
                self.ui.settings.apply_capture(gesture.clone(), *keyboard);
            }
            SettingsAction::CaptureCancel => self.ui.settings.cancel_capture(),
            SettingsAction::EngineText(text) => {
                if self.ui.settings.engine_text(text) {
                    self.ui.osk(OskCommand::Show, &self.browser, out);
                }
            }
            // Self-update: a graceful shutdown, so the launcher's pm_finish runs
            // and re-execs the freshly swapped binary.
            SettingsAction::CheckUpdate => {
                // A channel edited in this visit is still only in the overlay draft
                // (`apply_config` runs on close), so adopt it before checking.
                if let Some(update) = self.ui.settings.pending_update().cloned() {
                    self.ui.update.set_config(&update);
                }
                self.ui.update.check(&self.event_sender);
            }
            SettingsAction::InstallUpdate => self.ui.update.install(&self.event_sender),
            SettingsAction::QuitForUpdate => {
                self.settings_close(out);
                self.shutdown();
            }
        }
    }

    /// A / Enter on the focused settings row, by its kind; a value steps forward
    /// (Left/Right does the rest).
    pub(super) fn settings_confirm(&mut self, out: &mut Vec<AppCommand>) {
        if self.ui.settings.is_info_section() {
            // About section: A activates the focused row (update action or a link);
            // the resulting SettingsAction routes back through settings_action.
            if let Some(action) = self.ui.about_activate() {
                out.push(AppCommand::Settings(action));
            }
        } else if self.ui.settings.bindings_open() {
            self.ui.settings.controls_activate();
        } else if self.ui.settings.engines_open() {
            if self.ui.settings.engines_activate() {
                self.show_osk_selected(out);
            }
        } else if let Some(door) = self.ui.settings.open_door() {
            if door == Door::InputMaps {
                self.open_input_maps();
            }
        } else if let Some(task) = self.ui.settings.selected_task() {
            match task.ask() {
                Some(ask) => self.ui.confirm.open(ask),
                None => self.run_task(task),
            }
        } else if self.ui.settings.selected_is_text() {
            self.ui.osk(OskCommand::Show, &self.browser, out);
        } else {
            self.ui.settings.adjust(1);
        }
    }

    /// Run a Settings action row's task.
    fn run_task(&mut self, task: Task) {
        match task {
            Task::ClearData => self.clear_browsing_data(),
            Task::RestoreDefaults => self.restore_defaults(),
            Task::Logs => {
                if let Err(e) = crate::logging::reveal() {
                    log::warn!("could not show the logs: {e}");
                    self.ui.toast(Toast::warn("Could not open the logs"));
                }
            }
        }
    }

    /// Press an update notice button; Install and Retry keep the card up to follow the
    /// work they start.
    fn update_notice_action(&mut self, action: &UpdateNoticeAction, out: &mut Vec<AppCommand>) {
        let state = self.ui.update.snapshot();
        let choice = match action {
            UpdateNoticeAction::Activate => self.ui.update_notice.selected(&state),
            UpdateNoticeAction::Choose(choice) => *choice,
            UpdateNoticeAction::Cancel => Choice::Later,
        };
        self.ui.update_notice.focus(choice);
        match choice {
            Choice::Install => self.ui.update.install(&self.event_sender),
            Choice::Retry => self.ui.update.check(&self.event_sender),
            Choice::Open => {
                self.ui.update_notice.close();
                if let UpdateState::Available {
                    page: Some(page), ..
                } = state
                {
                    self.open_url(page, out);
                }
            }
            Choice::Quit => self.shutdown(),
            Choice::Later | Choice::Hide => self.ui.update_notice.close(),
        }
    }

    /// Press a button on the card over an unloaded page.
    fn unloaded_action(&mut self, action: &UnloadedAction) {
        if !self.ui.unloaded.visible() {
            return;
        }
        let choice = match action {
            UnloadedAction::Activate => self.ui.unloaded.selected(),
            UnloadedAction::Choose(choice) => *choice,
        };
        self.ui.unloaded.focus(choice);
        match choice {
            unloaded::Choice::TryAgain => {
                self.browser.retry_unloaded(&self.config);
            }
            unloaded::Choice::Settings => self.open_settings(Some(SettingsSection::System)),
            unloaded::Choice::Close => self.close_shown_tab(),
        }
    }

    /// Wipe the browsing data: history, the icons only it referenced, the
    /// finished downloads, the saved session and the open tabs, plus Servo's
    /// cookies, web storage and HTTP cache. Bookmarks and the settings stay.
    fn clear_browsing_data(&mut self) {
        self.ui.hub.history_mut().clear();
        crate::data::page_icons::prune(&self.ui.hub.icon_hosts(false));
        self.ui.hub.downloads.clear_finished();
        self.session.discard();
        self.browser.clear_site_data();
        self.browser.reset_tabs(&self.config.browser.start_page);
        self.ui
            .toast(Toast::new(bold::CHECK, "Browsing data cleared"));
        log::info!("cleared browsing data");
    }

    /// Settings and bindings (overlay drafts, saved on close) back to how they
    /// ship; bookmarks, history and tabs stay.
    fn restore_defaults(&mut self) {
        self.ui.settings.restore_defaults();
        // The global site values go back too, or the save would write the
        // defaults into the shown site's bookmark as overrides of the old ones.
        self.site.restore_defaults();
        self.ui.toast(Toast::new(bold::CHECK, "Defaults restored"));
        log::info!("restored default settings and bindings");
    }

    /// Close the settings overlay: adopt its edited drafts
    /// — the config and the gamepad bindings, each saved and re-applied live.
    pub(super) fn settings_close(&mut self, out: &mut Vec<AppCommand>) {
        let Some((config, bindings)) = self.ui.settings_close() else {
            return;
        };
        self.apply_config(config, out);
        self.ask_reload();
        if let Some(store) = bindings {
            self.apply_bindings(store, out);
        }
    }

    /// Adopt edited bindings from the settings overlay: persist them, then
    /// rebuild both devices' tables in the running handler. Only called when the
    /// controls changed, so a config-only edit leaves `bindings.toml` alone.
    fn apply_bindings(&mut self, store: inputbind::Store, out: &mut Vec<AppCommand>) {
        crate::event::bindings::save(&store);
        // The pad drops what it holds, so a click still open closes here.
        self.event_handler.set_bindings(&store, out);
    }

    /// Adopt an edited config from the settings overlay: persist it, then
    /// re-apply the parts the running app can change without a restart. The rest
    /// take effect on the next launch, and their rows are flagged with `*`.
    fn apply_config(&mut self, config: AppConfig, out: &mut Vec<AppCommand>) {
        let zoom = self.config.browser.page_zoom;
        self.config = config;
        self.save_config();
        self.apply_live(out);
        if self.config.browser.page_zoom != zoom {
            self.browser.set_active_zoom(self.config.browser.page_zoom);
        }
    }

    /// Push the config into everything that holds a copy of it.
    pub(super) fn apply_live(&mut self, out: &mut Vec<AppCommand>) {
        // Restoring the defaults can move the pad map under a live Game
        // Mode, so push it the same way the map screens do.
        self.adopt_input_map(out);
        let view = &self.config.game_mode.view;
        let (scaling, texture_limit) = match self.game_applied {
            true => (view.scaling, view.texture_limit),
            false => (
                crate::config::Scaling::None,
                crate::config::TextureLimit::Full,
            ),
        };
        self.browser.set_game_scaling(scaling);
        self.browser
            .set_game_textures(texture_limit, view.texture_filter);
        self.browser.set_game_patches(self.config.game_mode.patches);
        // The router reads cursor/scroll speeds from the config each frame, but
        // the gamepad state machine and the UI cache a few values to push in.
        self.event_handler
            .set_gamepad_config(self.config.controls.clone());
        self.ui
            .set_cursor_linger(self.config.interface.cursor_linger_ms);
        self.ui.set_ui_scale(self.config.interface.scale);
        self.ui
            .set_toolbar_position(self.config.interface.toolbar_position);
        self.ui.set_shader(&self.config.game_mode.view.shader);
        self.ui
            .set_shader_resolution(self.config.game_mode.view.shader_resolution);
        self.ui.set_game_cursor(self.config.game_mode.view.cursor);
        self.ui
            .set_toolbar_autohide(self.config.interface.toolbar_autohide);
        self.ui.hints.show_codes = self.config.controls.hint_codes;
        self.ui
            .set_page_icons(self.config.interface.page_icons.shown());
        self.ui.set_button_hints(self.config.interface.button_hints);
        self.ui.set_tab_layout(self.config.interface.tab_layout);
        self.ui.set_space_style(self.config.interface.space_style);
        self.ui.set_theme(&self.config.interface);
        self.ui.set_home(&self.config.home);
        self.ui.set_search_engines(&self.config.browser);
        self.ui.set_osk_style(self.config.osk.style);
        self.ui.set_pad_layout(self.config.controls.pad_layout);
        self.ui.hub.history_mut().set_config(&self.config.history);
        self.ui.set_memory_use(self.config.debug.memory_use);
        crate::logging::set_level(self.config.debug.log_level);
        self.ui.update.set_config(&self.config.update);
        self.browser.apply_config(&self.config);
        self.ui.hub.downloads.user_agent =
            crate::browser::effective_user_agent(&self.config.browser);
        // Off drops the stored session now, not on the next launch.
        if !self.config.browser.restore_tabs {
            self.session.discard();
        }
        self.cpu_boost
            .set_enabled(self.config.performance.cpu_boost_on_load);
        // The frame cap takes effect on the very next frame, which is what makes
        // it worth tuning by hand on a device.
        self.window.set_max_fps(self.config.performance.max_fps);
    }

    /// Put the caret where an address is typed, over the page or Home
    /// only; Home's search field stands in for the address bar there.
    fn focus_address_bar(&mut self, out: &mut Vec<AppCommand>) {
        // A launched bookmark has no address bar to type into.
        if self.browser.launched().is_some() {
            return;
        }
        match self.ui.focus() {
            Focus::Home if self.config.home.search.shown() => self.ui.home.focus_search(),
            Focus::Home | Focus::Unloaded | Focus::Page | Focus::Hints => {
                self.ui.hints.hide();
                self.ui.focus_address_bar(&self.browser);
            }
            _ => return,
        }
        if !self.ui.last_input_keyboard() {
            self.ui.osk(OskCommand::Show, &self.browser, out);
        }
    }

    /// Open Home's focused bookmark, or with its search field
    /// focused, the OSK to type into it.
    pub(super) fn home_confirm(&mut self, out: &mut Vec<AppCommand>) {
        match self.ui.home_focused_bookmark() {
            Some(at) => self.open_bookmark(at, out),
            None if self.ui.home.search_focused() => {
                self.ui.osk(OskCommand::Show, &self.browser, out)
            }
            None => {}
        }
    }

    /// Open a tile or its options, or change Home's filter or sort.
    pub(super) fn home_action(&mut self, action: &HomeAction, out: &mut Vec<AppCommand>) {
        match action {
            HomeAction::Options(tile) => {
                self.open_options(*tile);
            }
            HomeAction::Open(tile) => {
                if let Some(at) = self.ui.home_bookmark_at(*tile) {
                    self.open_bookmark(at, out);
                }
            }
            HomeAction::StepFilter(delta) => {
                let offered = self.ui.home_filters();
                let current = Filter::parse(&self.config.home.bookmarks.filter);
                let at = offered.iter().position(|f| *f == current).unwrap_or(0);
                let next = offered[crate::data::list::wrap(at, *delta, offered.len())].token();
                self.set_home_view(|view| view.filter = next);
            }
            HomeAction::SetFilter(token) => self.set_home_view(|view| view.filter = token.clone()),
        }
    }

    /// Search with engine `i` from now on: applied live, and written with the
    /// next flush.
    fn use_search_engine(&mut self, i: usize) {
        self.config.browser.use_search_engine(i);
        self.config_dirty = true;
        self.ui.set_search_engines(&self.config.browser);
    }

    /// Change how Home shows its bookmarks: applied live, and kept
    /// in `[home]`, written with the next flush.
    fn set_home_view(&mut self, change: impl FnOnce(&mut HomeBookmarksConfig)) {
        change(&mut self.config.home.bookmarks);
        self.config_dirty = true;
        self.ui.set_home(&self.config.home);
    }

    /// Open the finished download at `at` of the list: with the app the system
    /// picks for its kind where there is one, else in the focused tab.
    fn open_download(&mut self, at: usize, out: &mut Vec<AppCommand>) {
        let Some(path) = self.ui.hub.downloads.saved_path(at).map(str::to_string) else {
            return;
        };
        match crate::platform::open_with_system(&path) {
            Some(true) => self.ui.hub.close(),
            Some(false) => {
                let name = path.rsplit('/').next().unwrap_or(&path);
                self.ui.toast(Toast::warn(format!("No app opens {name}")));
            }
            None => {
                if let Some(url) = crate::data::downloads::file_url(&path) {
                    self.open_url(url, out);
                }
            }
        }
    }

    /// Load `url` in the focused tab and close the Hub.
    fn open_url(&mut self, url: String, out: &mut Vec<AppCommand>) {
        self.browser.get_state_mut().draft = Some(url);
        self.load(&BrowserCommand::Load, out);
        self.ui.hub.close();
    }

    /// Run a `command` that loads a page, its site's settings switched in first.
    fn load(&mut self, command: &BrowserCommand, out: &mut Vec<AppCommand>) {
        if let Some(url) = self.browser.load_target(command, &self.config) {
            self.switch_site_for(url.as_str(), out);
        }
        self.browser.execute_command(command, &self.config);
    }
}
