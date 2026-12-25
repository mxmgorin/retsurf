//! The full-screen list overlay over the page, on one of its screens: Activity,
//! with History / Downloads sections, or the open tabs a space at a time
//! ([`super::tab_list`]); the screens share its controls. Opened from Quick
//! Access's rows and the toolbar's chips. It owns the overlay state (whether
//! it's shown, which screen and section are active) and the Bookmarks, History,
//! and Downloads stores. The central router ([`crate::app`]) maps gamepad /
//! keyboard / mouse input to section switches, selection moves, open, delete,
//! and clear; [`crate::ui`] renders it.

use super::confirm::Ask;
use super::tab_list::TabList;
use crate::browser::{HOME_URL, SpaceId, Unloaded};
use crate::config::{DownloadsConfig, HistoryConfig};
use crate::data::bookmarks::Bookmarks;
use crate::data::downloads::Downloads;
use crate::data::history::History;
use crate::data::page_icons;
use crate::data::session::TabInfo;
use std::collections::HashSet;

/// Which screen the overlay shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The history and the downloads, a section for each.
    Activity,
    /// The open tabs, a section per space.
    Tabs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    History,
    Downloads,
}

impl Section {
    /// Left-to-right order of the section bar.
    pub const ALL: [Section; 2] = [Section::History, Section::Downloads];

    pub fn label(self) -> &'static str {
        match self {
            Section::History => "History",
            Section::Downloads => "Downloads",
        }
    }

    fn index(self) -> usize {
        Section::ALL
            .iter()
            .position(|s| *s == self)
            .expect("ALL lists every section")
    }
}

pub struct Hub {
    pub visible: bool,
    screen: Screen,
    /// The Hub's section, kept while the tabs show.
    section: Section,
    pub bookmarks: Bookmarks,
    history: History,
    pub downloads: Downloads,
    /// The tabs screen; the tabs live in the browser, so their spaces are
    /// refreshed each frame the overlay is shown.
    pub tabs: TabList,
}

impl Hub {
    pub fn new(
        history_cfg: &HistoryConfig,
        downloads_cfg: &DownloadsConfig,
        user_agent: String,
    ) -> Self {
        Self {
            visible: false,
            screen: Screen::Activity,
            section: Section::History,
            bookmarks: Bookmarks::load(),
            history: History::load(history_cfg),
            downloads: Downloads::load(downloads_cfg, user_agent),
            tabs: TabList::new(),
        }
    }

    /// Show the Hub, resetting every section's highlight to the top.
    pub fn open(&mut self) {
        self.visible = true;
        self.screen = Screen::Activity;
        self.history.reset();
        self.downloads.reset();
    }

    /// Show the tabs on the space of the tab at `tab`, among tabs in `spaces`,
    /// the highlight on it.
    pub fn open_tabs(&mut self, tab: usize, spaces: Vec<SpaceId>) {
        self.visible = true;
        self.screen = Screen::Tabs;
        self.tabs.show_tab(tab, spaces);
    }

    pub fn close(&mut self) {
        self.visible = false;
        // History recording defers its disk write; persist on close so a quick
        // browse-then-quit still saves (see [`crate::data::history::History::flush`]).
        self.history.flush();
    }

    /// Persist any deferred history changes. Used by the app's periodic throttle
    /// and the shutdown path (where `Drop` doesn't run — see [`crate::app`]).
    pub fn flush_history(&mut self) {
        self.history.flush();
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The Hub's section, shown while the Hub is.
    pub fn section(&self) -> Section {
        self.section
    }

    /// The Hub's section on screen; `None` on another screen.
    fn shown_section(&self) -> Option<Section> {
        (self.screen == Screen::Activity).then_some(self.section)
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// Switch the active section by `delta`, past either end to the other: the
    /// Hub's or the tabs' space.
    pub fn switch_section(&mut self, delta: i32) {
        match self.screen {
            Screen::Activity => {
                let i = crate::data::list::wrap(self.section.index(), delta, Section::ALL.len());
                self.section = Section::ALL[i];
            }
            Screen::Tabs => self.tabs.step(delta),
        }
    }

    /// Jump straight to a section.
    pub fn set_section(&mut self, section: Section) {
        self.section = section;
    }

    /// What the shown section's clear row asks before clearing; `None` with
    /// nothing to clear.
    pub fn clear_ask(&self) -> Option<Ask> {
        match self.shown_section()? {
            Section::History => (!self.history.entries().is_empty()).then_some(Ask::ClearHistory),
            Section::Downloads => self.downloads.has_finished().then_some(Ask::ClearDownloads),
        }
    }

    /// One D-pad step: across a tab grid's columns or the new-tab row's
    /// actions, else sideways to the next section, and down a list's rows.
    pub fn nav(&mut self, dx: i32, dy: i32) {
        if self.tab_grid() {
            self.tabs.grid_step(dx, dy);
        } else if dx != 0 && !self.cross(dx) {
            self.switch_section(dx);
        } else if dy != 0 {
            self.move_sel(dy);
        }
    }

    /// Move the highlight `dx` actions along the new-tab row; returns whether
    /// it was on that row with more than one.
    fn cross(&mut self, dx: i32) -> bool {
        self.screen == Screen::Tabs && self.tabs.move_across(dx)
    }

    /// Whether the tabs show, laid out in columns, where Left/Right move
    /// across them.
    pub fn tab_grid(&self) -> bool {
        self.screen == Screen::Tabs && self.tabs.grid()
    }

    /// Whether Left/Right move across what is highlighted rather than step the
    /// section: a tab grid, or the new-tab row with New space on it.
    pub fn crosses(&self) -> bool {
        self.tab_grid() || (self.screen == Screen::Tabs && self.tabs.on_shared_row())
    }

    /// Move the active section's selection by `dy` rows.
    pub fn move_sel(&mut self, dy: i32) {
        match self.screen {
            Screen::Tabs => self.tabs.move_sel(dy),
            Screen::Activity => match self.section {
                Section::History => self.history.move_sel(dy),
                Section::Downloads => self.downloads.move_sel(dy),
            },
        }
    }

    /// Put the active section's highlight on row `index`, counted as
    /// [`Self::move_sel`] does.
    pub fn select(&mut self, index: usize) {
        match self.screen {
            Screen::Tabs => self.tabs.select(index),
            Screen::Activity => match self.section {
                Section::History => self.history.select(index),
                Section::Downloads => self.downloads.select(index),
            },
        }
    }

    /// The tab highlighted on the tabs screen; `None` elsewhere and on its
    /// new-tab row.
    pub fn selected_tab(&self) -> Option<usize> {
        (self.screen == Screen::Tabs)
            .then(|| self.tabs.selected_tab())
            .flatten()
    }

    /// Whether the active section's leading clear row is highlighted — History's
    /// "Clear all" or Downloads' "Clear finished" (A then clears, mirroring how A
    /// on the Tabs "+ New tab" row opens a tab).
    pub fn clear_selected(&self) -> bool {
        match self.shown_section() {
            Some(Section::History) => self.history.clear_selected(),
            Some(Section::Downloads) => self.downloads.clear_selected(),
            None => false,
        }
    }

    /// URL of the highlighted History entry, if any.
    pub fn selected_url(&self) -> Option<String> {
        match self.shown_section() {
            Some(Section::History) => self.history.selected_url(),
            Some(Section::Downloads) | None => None,
        }
    }

    /// Remove the highlighted entry in the active section (Downloads: cancels the
    /// entry instead while it's still in flight). A no-op for the tabs, whose
    /// removal the caller owns.
    pub fn remove_selected(&mut self) {
        match self.shown_section() {
            Some(Section::History) => self.history.remove_selected(),
            Some(Section::Downloads) => self.downloads.remove_selected(),
            None => {}
        }
    }

    /// Remove the entry at `index` in the active section; the tabs as for
    /// [`Self::remove_selected`].
    pub fn remove_at(&mut self, index: usize) {
        match self.shown_section() {
            Some(Section::History) => self.history.remove(index),
            Some(Section::Downloads) => self.downloads.remove(index),
            None => {}
        }
    }

    /// Clear `section`'s list: all history entries, or all finished downloads
    /// (active ones stay).
    pub fn clear(&mut self, section: Section) {
        match section {
            Section::History => {
                self.history.clear();
                page_icons::prune(&self.icon_hosts(false));
            }
            Section::Downloads => self.downloads.clear_finished(),
        }
    }

    /// Hosts whose icons the saved lists show: bookmarks, plus the history when
    /// `with_history`.
    pub fn icon_hosts(&self, with_history: bool) -> HashSet<String> {
        let history = self.history.entries().iter().map(|e| e.url.as_str());
        let history = history.take(if with_history { usize::MAX } else { 0 });
        self.bookmarks
            .all()
            .iter()
            .map(|b| b.url.as_str())
            .chain(history)
            .filter_map(page_icons::host_key)
            .collect()
    }

    /// Record a visited URL (no-op if history is disabled). Only marks the store
    /// dirty; the disk write is deferred (see [`Self::flush_history`]).
    pub fn record_history(&mut self, url: &str) {
        self.history.record(url);
    }

    /// Whether `tab`'s page can be bookmarked or unbookmarked: never the start
    /// page or a placeholder, and never the bookmark the tab runs.
    pub fn can_toggle_bookmark(&self, tab: &TabInfo) -> bool {
        let runs_it = tab.launched && self.is_bookmarked(&tab.url);
        let placeholder = Unloaded::parse(&tab.url).is_some();
        !tab.url.is_empty() && tab.url != HOME_URL && !placeholder && !runs_it
    }

    /// Whether `url` is a saved bookmark (drives the toolbar bookmark icon).
    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.contains(url)
    }
}
