//! Bookmarks in the app: opening one as it asks, its Quick Access options, and
//! the setting overrides of the bookmark whose site the active tab is on.
//!
//! A launched bookmark stays its tab's site wherever the tab navigates; any other
//! tab takes the bookmark its URL matches. While a site applies, its overrides
//! live in the config and the global values of [`overlay::SITE_KEYS`] are kept
//! aside, so [`App::save_config`] can split them back apart.
//!
//! The site switches before a load of ours starts, once a page's own navigation
//! commits (reloading when the user agent or forced dark changed under it), and
//! on a tab switch without a reload.

use super::super::{App, AppCommand};
use crate::config::{AppConfig, HomeSort, js_preset, overlay};
use crate::data::bookmarks::{Filter, Launch};
use crate::data::tags;
use crate::overlay::confirm::Ask;
use crate::overlay::drawer::{Drawer, Entry, HomeTile, OptionsRow, OptionsText};
use crate::overlay::osk::OskCommand;
use crate::overlay::settings::{self, Kind};
use crate::ui::{TAG_ICON, Toast, bookmark_label};
use egui_phosphor::bold;

/// The inputs the active tab's site is picked from; while none changes, neither
/// can the site.
#[derive(PartialEq)]
pub(in crate::app) struct SiteSeen {
    tab: usize,
    launched: Option<String>,
    url: String,
    bookmarks: usize,
}

impl App {
    /// Open the bookmark at `at` as it asks: navigate, or run it as an app or
    /// a game. A game enters Game Mode before the page loads, which sizes its
    /// canvas once.
    pub(in crate::app) fn open_bookmark(&mut self, at: usize, out: &mut Vec<AppCommand>) {
        let Some(url) = self.start_bookmark(at, out) else {
            return;
        };
        // A runtime of an earlier visit would keep its old preset.
        let fresh = self.browser.launched().is_some()
            && self.config.performance.js_preset != js_preset::AUTO;
        match fresh && self.browser.reopen_active(&url) {
            true => {
                self.browser.set_active_zoom(self.config.browser.page_zoom);
                self.ui.hub.close();
            }
            false => self.open_url(url, out),
        }
    }

    /// Reopen the shown page in a fresh webview, so it runs the JS preset of
    /// now.
    pub(super) fn reopen_page(&mut self) {
        let url = self.browser.state().site_url().to_string();
        if !self.browser.reopen_active(&url) {
            return;
        }
        self.browser.set_active_zoom(self.config.browser.page_zoom);
        let label = js_preset::label(&self.config.performance.js_preset);
        self.ui.toast(Toast::new(
            bold::LIGHTNING,
            format!("Reopened with {label} JS"),
        ));
    }

    /// Set the active tab up to run the bookmark at `at`, short of loading it;
    /// returns its URL to load.
    pub(in crate::app) fn start_bookmark(
        &mut self,
        at: usize,
        out: &mut Vec<AppCommand>,
    ) -> Option<String> {
        let bookmark = self.ui.hub.bookmarks.all().get(at)?;
        let (id, url, launch) = (bookmark.id.clone(), bookmark.url.clone(), bookmark.launch);
        self.ui.hub.bookmarks.opened(&url);
        match launch {
            // A site takes the tab back, chrome and all.
            Launch::Site => self.end_launch(out),
            Launch::App | Launch::Game => self.browser.set_launched(Some(id)),
        }
        self.switch_site_for(&url, out);
        if launch == Launch::Game && !self.browser.in_game_mode() {
            self.enter_game_mode(out);
        }
        Some(url)
    }

    /// Whether the site shown opens its articles in reader view.
    pub(in crate::app) fn site_reader(&self) -> bool {
        self.site
            .applied()
            .and_then(|id| self.ui.hub.bookmarks.get(id))
            .is_some_and(|b| b.reader)
    }

    /// The bookmark whose settings apply to the active tab at `url`: the one
    /// it runs, else the one `url`'s site matches.
    fn site_for(&self, url: &str) -> Option<String> {
        self.browser
            .launched()
            .or_else(|| self.ui.hub.bookmarks.for_url(url).map(|b| b.id.clone()))
    }

    /// Switch to the site of `url` ahead of loading it in the active tab.
    pub(in crate::app) fn switch_site_for(&mut self, url: &str, out: &mut Vec<AppCommand>) {
        let site = self.site_for(url);
        self.switch_site(site, false, out);
    }

    /// Switch to the active tab's site if what it is picked from changed: for a new
    /// tab without a reload, for a navigation of the same tab with one where needed.
    pub(in crate::app) fn sync_site(&mut self, out: &mut Vec<AppCommand>) {
        let seen = SiteSeen {
            tab: self.browser.active_tab(),
            launched: self.browser.launched(),
            url: self.browser.state().site_url().to_string(),
            bookmarks: self.ui.hub.bookmarks.all().len(),
        };
        if self.site_seen.as_ref() == Some(&seen) {
            return;
        }
        let same_tab = self.site_seen.as_ref().is_some_and(|s| s.tab == seen.tab);
        let site = self.site_for(&seen.url);
        self.site_seen = Some(seen);
        self.switch_site(site, same_tab, out);
    }

    /// Put `site`'s overrides in force over the global values and apply them live;
    /// nothing for the site already in force. `reload`: reload the shown tab if
    /// its page no longer matches.
    pub(in crate::app) fn switch_site(
        &mut self,
        site: Option<String>,
        reload: bool,
        out: &mut Vec<AppCommand>,
    ) {
        if site.as_deref() == self.site.applied() {
            return;
        }
        self.put_site(site, reload, out);
    }

    /// [`Self::switch_site`], even to the site already in force.
    fn put_site(&mut self, site: Option<String>, reload: bool, out: &mut Vec<AppCommand>) {
        // Unwritten changes belong to the site being left.
        if self.config_dirty {
            self.save_config();
        }
        let zoom = self.config.browser.page_zoom;
        let own = site
            .as_deref()
            .and_then(|id| self.ui.hub.bookmarks.get(id))
            .map(|b| &b.settings);
        self.config = self.site.switch(&self.config, site, own);
        self.browser.adopt_site(&self.config, reload);
        if self.config.browser.page_zoom != zoom {
            self.browser.set_active_zoom(self.config.browser.page_zoom);
        }
        self.apply_live(out);
    }

    /// Drop the overrides of the site shown, back to the global values.
    pub(in crate::app) fn reset_site(&mut self, out: &mut Vec<AppCommand>) {
        let Some(id) = self.site.applied().map(str::to_string) else {
            return;
        };
        // Unwritten changes are saved first: the switch below would write them
        // back into the bookmark just reset.
        if self.config_dirty {
            self.save_config();
        }
        self.ui.hub.bookmarks.set_settings(&id, toml::Table::new());
        if let Some(at) = self.ui.hub.bookmarks.position(&id) {
            self.ui.hub.bookmarks.set_reader(at, false);
        }
        self.put_site(Some(id), true, out);
        // A reload for the settings already leaves reader view.
        if !self.browser.state().is_loading() {
            self.browser.set_reader(false);
        }
        self.ui.toast(Toast::new(
            bold::ARROW_COUNTER_CLOCKWISE,
            "Site settings reset",
        ));
    }

    /// The config without the shown site's overrides; `None` while no site's
    /// bookmark applies.
    pub(super) fn global_config(&self) -> Option<AppConfig> {
        self.site.global(&self.config)
    }

    /// Step a settings row's global value by `dx`, keeping what the shown site
    /// holds as its own over it, and apply the result live.
    pub(super) fn step_global(&mut self, kind: &Kind, dx: i32, out: &mut Vec<AppCommand>) {
        let mut global = self.global_config().unwrap_or_else(|| self.config.clone());
        settings::step(kind, &mut global, dx);
        let config = self.site.set_global(&self.config, global);
        self.apply_config(config, out);
    }

    /// How many settings the shown site holds as its own, its reader view
    /// included.
    pub(super) fn site_overrides(&self) -> usize {
        let Some(own) = self.site.own(&self.config) else {
            return 0;
        };
        overlay::leaves(&own) + usize::from(self.site_reader())
    }

    /// Re-read Quick Access's values, the bookmark's, and which the shown site
    /// holds as its own.
    pub(super) fn refresh_access(&mut self) {
        let overrides = self.site_overrides();
        self.ui.drawers.set_overrides(overrides);
        self.ui.drawers.refresh(&self.config);
        self.refresh_options();
    }

    /// Persist the config. While a site's overrides stand in, the
    /// [`overlay::SITE_KEYS`] values that differ from the global ones go to its
    /// bookmark and `config.toml` keeps the global ones.
    pub(in crate::app) fn save_config(&mut self) {
        self.config_dirty = false;
        let (Some(id), Some(own), Some(global)) = (
            self.site.applied(),
            self.site.own(&self.config),
            self.site.global(&self.config),
        ) else {
            self.config.save();
            return;
        };
        self.ui.hub.bookmarks.set_settings(id, own);
        global.save();
    }

    /// Stop running the bookmark: out of Game Mode, the global `[game_mode]`
    /// back, and the tab on Home, which frees the page.
    pub(super) fn exit_launch(&mut self, out: &mut Vec<AppCommand>) {
        self.ui.drawers.close();
        self.end_launch(out);
        self.open_url(crate::browser::HOME_URL.to_string(), out);
    }

    /// Stop running the bookmark the tab runs, if any, where it is: out of
    /// Game Mode, its overrides kept until the tab's next site applies.
    pub(super) fn end_launch(&mut self, out: &mut Vec<AppCommand>) {
        if self.browser.launched().is_none() {
            return;
        }
        if self.browser.in_game_mode() {
            self.leave_game_mode(out);
        }
        self.browser.set_launched(None);
    }

    /// Run the shown tab the way `launch` opens the bookmark at `at`, where it
    /// is, and reopen Quick Access over it.
    fn run_tab_as(&mut self, at: usize, launch: Launch, out: &mut Vec<AppCommand>) {
        let game = launch == Launch::Game;
        if self.browser.in_game_mode() && !game {
            self.leave_game_mode(out);
        }
        let id = self.ui.hub.bookmarks.all()[at].id.clone();
        self.browser
            .set_launched((launch != Launch::Site).then_some(id));
        if game && !self.browser.in_game_mode() {
            self.enter_game_mode(out);
        }
        // A site no longer launched may match another bookmark.
        self.sync_site(out);
        self.open_drawer(Drawer::QuickAccess);
    }

    /// Open Quick Access on the Home tile at `tile`, the grid's own
    /// index; `false` when the grid has no such tile.
    pub(in crate::app) fn open_options(&mut self, tile: usize) -> bool {
        let Some(at) = self.ui.home_bookmark_at(tile) else {
            return false;
        };
        self.ui.home.select_tile(tile);
        self.open_home_access(Some(at));
        true
    }

    /// Open Quick Access on the options of the bookmark at `at` alone; the moves
    /// stay with Home's grid, which holds the order.
    pub(in crate::app) fn open_bookmark_options(&mut self, at: usize) {
        let Some(bookmark) = self.ui.hub.bookmarks.all().get(at) else {
            return;
        };
        let tile = HomeTile {
            id: bookmark.id.clone(),
            manual: false,
            game: bookmark.launch == Launch::Game,
            tags: self.offered_tags(&bookmark.id),
        };
        self.ui.drawers.open_options(tile, &self.config);
        self.refresh_options();
    }

    /// Open Quick Access over Home: the rows of the bookmark at
    /// `at`, when one is given, then the page's own, with their values.
    pub(in crate::app) fn open_home_access(&mut self, at: Option<usize>) {
        let tile = at.map(|at| self.home_tile(at));
        let launched = self.browser.launched().and(self.site_name());
        self.ui
            .drawers
            .open_home(tile, launched.as_deref(), &self.config);
        self.refresh_options();
    }

    /// The shown name of the bookmark whose settings apply, empty for one since
    /// removed; `None` while none applies.
    pub(super) fn site_name(&self) -> Option<String> {
        let id = self.site.applied()?;
        Some(
            self.ui
                .hub
                .bookmarks
                .get(id)
                .map_or_else(String::new, bookmark_label),
        )
    }

    /// The bookmark at `at` as the tile Quick Access leads with.
    fn home_tile(&self, at: usize) -> HomeTile {
        let bookmark = &self.ui.hub.bookmarks.all()[at];
        HomeTile {
            id: bookmark.id.clone(),
            manual: self.config.home.bookmarks.sort == HomeSort::Manual,
            game: bookmark.launch == Launch::Game,
            tags: self.offered_tags(&bookmark.id),
        }
    }

    /// The tags the list of tags offers on bookmark `id`: those it offers on
    /// it already, in place, then the rest, the most carried first.
    fn offered_tags(&self, id: &str) -> Vec<String> {
        let offered = match self.ui.drawers.bookmark_id() == Some(id) {
            true => self.ui.drawers.tags(),
            false => &[],
        };
        let all = self.ui.hub.bookmarks.all().iter().map(|b| &b.tags);
        let rest: Vec<String> = (tags::counts(all).into_iter())
            .map(|(tag, _)| tag.to_string())
            .collect();
        tags::merged(offered, &rest)
    }

    /// The tag the list of tags offers at `row`.
    fn offered_tag(&self, row: usize) -> Option<String> {
        self.ui.drawers.tag(row).map(str::to_string)
    }

    /// Point Home's filter at `to` where it shows tag `from`.
    fn follow_tag_filter(&mut self, from: &str, to: Filter) {
        if Filter::parse(&self.config.home.bookmarks.filter) == Filter::Tag(from.to_string()) {
            self.set_home_view(|view| view.filter = to.token());
        }
    }

    /// The index in the store of the bookmark the options are open on.
    fn options_bookmark(&self) -> Option<usize> {
        let id = self.ui.drawers.bookmark_id()?;
        self.ui.hub.bookmarks.position(id)
    }

    /// Show the bookmark's values beside their rows.
    pub(super) fn refresh_options(&mut self) {
        let Some(at) = self.options_bookmark() else {
            return;
        };
        let store = &self.ui.hub.bookmarks;
        let bookmark = &store.all()[at];
        let (tags, launch, reader) = (
            bookmark.tags.join(", "),
            bookmark.launch.label(),
            bookmark.reader,
        );
        let offered: Vec<(bool, usize)> = (self.ui.drawers.tags().iter())
            .map(|tag| (bookmark.has_tag(tag), store.carrying(tag)))
            .collect();
        let menu = &mut self.ui.drawers;
        menu.set_value(Entry::Options(OptionsRow::Tags), tags);
        menu.set_value(Entry::Options(OptionsRow::LaunchAs), launch.to_string());
        menu.set_flag(Entry::Options(OptionsRow::Reader), reader);
        for (row, (on, count)) in offered.into_iter().enumerate() {
            menu.set_flag(Entry::Tag(row), on);
            let count = match count {
                0 => String::new(),
                n => n.to_string(),
            };
            menu.set_value(Entry::Tag(row), count);
        }
    }

    /// Step a value row of the bookmark's options by `dx`. Over its site's page
    /// the tab follows at once.
    pub(super) fn step_options_row(&mut self, row: OptionsRow, dx: i32, out: &mut Vec<AppCommand>) {
        let Some(at) = self.options_bookmark() else {
            return;
        };
        let bookmark = &self.ui.hub.bookmarks.all()[at];
        let on_home = self.browser.on_home_page();
        match row {
            OptionsRow::LaunchAs => {
                let next = bookmark.launch.step(dx);
                self.ui.hub.bookmarks.set_launch(at, next);
                match on_home {
                    // The reader row comes and goes with the game.
                    true => {
                        self.focus_home_tile(at);
                        self.open_home_access(Some(at));
                    }
                    false => self.run_tab_as(at, next, out),
                }
                self.ui.drawers.select_entry(Entry::Options(row));
            }
            OptionsRow::Reader => {
                let reader = !bookmark.reader;
                self.ui.hub.bookmarks.set_reader(at, reader);
                if !on_home {
                    self.browser.set_reader(reader);
                }
                self.refresh_access();
            }
            OptionsRow::Rename
            | OptionsRow::Tags
            | OptionsRow::MoveLeft
            | OptionsRow::MoveRight
            | OptionsRow::Remove => {}
        }
    }

    /// Activate a row of the bookmark's options.
    pub(super) fn options_row(&mut self, row: OptionsRow, out: &mut Vec<AppCommand>) {
        let Some(at) = self.options_bookmark() else {
            self.ui.drawers.close();
            return;
        };
        let bookmark = &self.ui.hub.bookmarks.all()[at];
        match row {
            OptionsRow::LaunchAs | OptionsRow::Reader => self.step_options_row(row, 1, out),
            OptionsRow::Rename => {
                let name = bookmark_label(bookmark);
                self.ask_options_text(OptionsText::Name, name, out);
            }
            OptionsRow::Tags => {
                self.ui.drawers.show_tags();
                self.refresh_options();
            }
            OptionsRow::MoveLeft => self.move_bookmark(at, -1),
            OptionsRow::MoveRight => self.move_bookmark(at, 1),
            OptionsRow::Remove => self.remove_bookmark(at),
        }
    }

    /// Hand the keyboard `text` to edit for the bookmark's `what`.
    pub(super) fn ask_options_text(
        &mut self,
        what: OptionsText,
        text: String,
        out: &mut Vec<AppCommand>,
    ) {
        self.ui.drawers.start_naming(what, text);
        self.ui.osk(OskCommand::Show, &self.browser, out);
    }

    /// Apply `text` as what the bookmark's options asked for: its name, tags
    /// to put on it, or a tag's new spelling.
    pub(super) fn options_text(&mut self, text: &str) {
        let (Some(what), Some(at)) = (self.ui.drawers.take_naming(), self.options_bookmark())
        else {
            return;
        };
        match what {
            OptionsText::Name => self.ui.hub.bookmarks.rename(at, text.to_string()),
            OptionsText::NewTag => self.add_tags(at, tags::split(text)),
            OptionsText::Tag(row) => self.rename_tag(row, text),
        }
        self.refresh_options();
    }

    /// Put `added` on the bookmark at `at` and offer each in the list of tags,
    /// the highlight staying on the row that types more.
    fn add_tags(&mut self, at: usize, added: Vec<String>) {
        if added.is_empty() {
            return;
        }
        let store = &mut self.ui.hub.bookmarks;
        store.set_tags(at, tags::merged(&store.all()[at].tags, &added));
        let offered = tags::merged(self.ui.drawers.tags(), &added);
        self.ui.drawers.set_tags(offered);
        self.ui.drawers.select_entry(Entry::NewTag);
    }

    /// Respell the tag offered at `row` as `to` on every bookmark and in the
    /// list of tags, merging it into a tag spelled `to` already; Home's filter
    /// follows it.
    fn rename_tag(&mut self, row: usize, to: &str) {
        let Some(from) = self.offered_tag(row) else {
            return;
        };
        if to.is_empty() || to == from {
            return;
        }
        self.ui.hub.bookmarks.rename_tag(&from, to);
        self.follow_tag_filter(&from, Filter::Tag(to.to_string()));
        let offered = tags::renamed(self.ui.drawers.tags(), &from, to);
        let focus = offered.iter().position(|tag| tags::same(tag, to));
        self.ui.drawers.set_tags(offered);
        if let Some(focus) = focus {
            self.ui.drawers.select_entry(Entry::Tag(focus));
        }
    }

    /// Put the tag offered at `row` on the bookmark the options are open on,
    /// or take it off.
    pub(super) fn toggle_tag(&mut self, row: usize) {
        let (Some(at), Some(tag)) = (self.options_bookmark(), self.offered_tag(row)) else {
            return;
        };
        self.ui.hub.bookmarks.toggle_tag(at, &tag);
        self.refresh_options();
    }

    /// Hand the keyboard the tag offered at `row` to respell everywhere.
    pub(super) fn ask_tag_name(&mut self, row: usize, out: &mut Vec<AppCommand>) {
        if let Some(tag) = self.offered_tag(row) {
            self.ask_options_text(OptionsText::Tag(row), tag, out);
        }
    }

    /// Take the tag offered at `row` off every bookmark, asking first when any
    /// carries it.
    pub(super) fn remove_tag(&mut self, row: usize) {
        let Some(tag) = self.offered_tag(row) else {
            return;
        };
        match self.ui.hub.bookmarks.carrying(&tag) {
            0 => self.drop_tag(&tag),
            count => self.ui.confirm.open(Ask::RemoveTag { tag, count }),
        }
    }

    /// Take `tag` off every bookmark and out of the list of tags; Home's filter
    /// on it falls back to All.
    pub(super) fn drop_tag(&mut self, tag: &str) {
        self.ui.hub.bookmarks.remove_tag(tag);
        self.follow_tag_filter(tag, Filter::All);
        let offered = tags::without(self.ui.drawers.tags(), tag);
        self.ui.drawers.set_tags(offered);
        self.refresh_options();
        self.ui.toast(Toast::new(TAG_ICON, "Tag removed"));
    }

    /// Put the grid's focus on the bookmark at `at`, where the view shows it.
    fn focus_home_tile(&mut self, at: usize) {
        if let Some(tile) = self.ui.home_visible().iter().position(|&i| i == at) {
            self.ui.home.select_tile(tile);
        }
    }

    /// Swap the bookmark at `at` with its neighbour `delta` tiles along the
    /// grid, the selection going with it.
    fn move_bookmark(&mut self, at: usize, delta: i32) {
        let visible = self.ui.home_visible();
        let Some(tile) = visible.iter().position(|&i| i == at) else {
            return;
        };
        let Some(target) = tile.checked_add_signed(delta as isize) else {
            return;
        };
        let Some(&other) = visible.get(target) else {
            return;
        };
        self.ui.hub.bookmarks.swap(at, other);
        self.ui.home.select_tile(target);
    }
}
