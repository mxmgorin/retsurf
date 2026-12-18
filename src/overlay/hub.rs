//! The full-screen list overlay over the page, on one of its screens: the Hub,
//! with Tabs / History / Downloads sections, or the bookmarks, a section per
//! filter; the screens share its controls. Opened from Quick Access's rows and
//! the toolbar's chips. It owns the overlay state (whether it's shown, which
//! screen and section are active) and the Bookmarks, History, and Downloads
//! stores. The central router ([`crate::app`])
//! maps gamepad / keyboard / mouse input to section switches, selection moves,
//! open, delete, and clear; [`crate::ui`] renders it.

use super::confirm::Ask;
use crate::browser::HOME_URL;
use crate::config::{DownloadsConfig, HistoryConfig};
use crate::data::bookmarks::Bookmarks;
use crate::data::downloads::Downloads;
use crate::data::history::History;
use crate::data::list::ListCursor;
use crate::data::page_icons;
use crate::data::session::TabInfo;
use std::collections::HashSet;

/// Which screen the overlay shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The Hub's sections.
    Hub,
    /// The bookmarks, a section per filter.
    Bookmarks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Tabs,
    History,
    Downloads,
}

impl Section {
    /// Left-to-right order of the section bar.
    pub const ALL: [Section; 3] = [Section::Tabs, Section::History, Section::Downloads];

    pub fn label(self) -> &'static str {
        match self {
            Section::Tabs => "Tabs",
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
    /// The Hub's section, kept while the bookmarks show.
    section: Section,
    pub bookmarks: Bookmarks,
    history: History,
    pub downloads: Downloads,
    /// Highlighted row in the Tabs section: a tab, or the New tab row after them.
    tabs: ListCursor,
    /// The tab list lives in the browser, so its length is refreshed each frame
    /// the Hub is shown.
    tab_count: usize,
    /// Columns the Tabs section is laid out in, recorded by the renderer each
    /// frame; one for a list.
    tab_cols: usize,
}

impl Hub {
    pub fn new(
        history_cfg: &HistoryConfig,
        downloads_cfg: &DownloadsConfig,
        user_agent: String,
    ) -> Self {
        Self {
            visible: false,
            screen: Screen::Hub,
            section: Section::Tabs,
            bookmarks: Bookmarks::load(),
            history: History::load(history_cfg),
            downloads: Downloads::load(downloads_cfg, user_agent),
            tabs: ListCursor::with_action(),
            tab_count: 0,
            tab_cols: 1,
        }
    }

    /// Show the Hub, resetting every section's highlight to the top, but Tabs'
    /// to the tab at `active_tab` of `tab_count`.
    pub fn open(&mut self, active_tab: usize, tab_count: usize) {
        self.visible = true;
        self.screen = Screen::Hub;
        self.history.reset();
        self.downloads.reset();
        self.tabs.select(active_tab, tab_count);
        self.tab_count = tab_count;
    }

    /// Show the bookmarks by the filter last shown, the highlight at the top.
    pub fn open_bookmarks(&mut self) {
        self.visible = true;
        self.screen = Screen::Bookmarks;
        self.bookmarks.select(0);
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

    /// The Hub's section on screen; `None` while the bookmarks show.
    fn shown_section(&self) -> Option<Section> {
        (self.screen == Screen::Hub).then_some(self.section)
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// Switch the active section by `delta`, past either end to the other: the
    /// Hub's, or the bookmarks' filter.
    pub fn switch_section(&mut self, delta: i32) {
        match self.screen {
            Screen::Hub => {
                let i = crate::data::list::wrap(self.section.index(), delta, Section::ALL.len());
                self.section = Section::ALL[i];
            }
            Screen::Bookmarks => self.bookmarks.step_filter(delta),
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
            Section::Tabs => None,
        }
    }

    /// One D-pad step: across a tab grid's columns, else sideways to the next
    /// section, and down a list's rows.
    pub fn nav(&mut self, dx: i32, dy: i32) {
        if self.tab_grid() {
            let at = tab_grid_step(self.tab_selected(), dx, dy, self.tab_cols, self.tab_count);
            self.tabs.select(at, self.tab_count);
        } else if dx != 0 {
            self.switch_section(dx);
        } else if dy != 0 {
            self.move_sel(dy);
        }
    }

    /// Record the Tabs section's column count from the renderer.
    pub fn set_tab_cols(&mut self, cols: usize) {
        self.tab_cols = cols.max(1);
    }

    /// Whether the Tabs section shows, laid out in columns, where Left/Right
    /// move across them.
    pub fn tab_grid(&self) -> bool {
        self.shown_section() == Some(Section::Tabs) && self.tab_cols > 1
    }

    /// Move the active section's selection by `dy` rows.
    pub fn move_sel(&mut self, dy: i32) {
        match self.shown_section() {
            None => self.bookmarks.move_sel(dy),
            Some(Section::History) => self.history.move_sel(dy),
            Some(Section::Downloads) => self.downloads.move_sel(dy),
            Some(Section::Tabs) => self.tabs.move_sel(dy, self.tab_count),
        }
    }

    /// Put the active section's highlight on row `index`, counted as
    /// [`Self::move_sel`] does.
    pub fn select(&mut self, index: usize) {
        match self.shown_section() {
            None => self.bookmarks.select(index),
            Some(Section::History) => self.history.select(index),
            Some(Section::Downloads) => self.downloads.select(index),
            Some(Section::Tabs) => self.tabs.select(index, self.tab_count),
        }
    }

    /// Highlighted row in the Tabs section: the tabs at `0..tab_count`, then
    /// the New tab row.
    pub fn tab_selected(&self) -> usize {
        self.tabs.selected(self.tab_count)
    }

    /// The tab the Tabs section's highlight is on; `None` on the New tab row.
    pub fn selected_tab(&self) -> Option<usize> {
        self.tabs.entry_index()
    }

    /// Whether the active section's leading clear row is highlighted — History's
    /// "Clear all" or Downloads' "Clear finished" (A then clears, mirroring how A
    /// on the Tabs "+ New tab" row opens a tab).
    pub fn clear_selected(&self) -> bool {
        match self.shown_section() {
            Some(Section::History) => self.history.clear_selected(),
            Some(Section::Downloads) => self.downloads.clear_selected(),
            Some(Section::Tabs) | None => false,
        }
    }

    /// Refresh the known tab count (the tab list lives in the browser), keeping the
    /// Tabs selection in range, on a tab or on the New tab row as it was. Called
    /// each frame the Hub is shown.
    pub fn set_tab_count(&mut self, count: usize) {
        self.tabs.clamp(count);
        self.tab_count = count;
    }

    /// URL of the highlighted History entry, if any.
    pub fn selected_url(&self) -> Option<String> {
        match self.shown_section() {
            Some(Section::History) => self.history.selected_url(),
            Some(Section::Downloads | Section::Tabs) | None => None,
        }
    }

    /// Remove the highlighted entry in the active section (Downloads: cancels the
    /// entry instead while it's still in flight). A no-op for Tabs and the
    /// bookmarks, whose removal the caller owns.
    pub fn remove_selected(&mut self) {
        match self.shown_section() {
            Some(Section::History) => self.history.remove_selected(),
            Some(Section::Downloads) => self.downloads.remove_selected(),
            Some(Section::Tabs) | None => {}
        }
    }

    /// Remove the entry at `index` in the active section; Tabs and the
    /// bookmarks as for [`Self::remove_selected`].
    pub fn remove_at(&mut self, index: usize) {
        match self.shown_section() {
            Some(Section::History) => self.history.remove(index),
            Some(Section::Downloads) => self.downloads.remove(index),
            Some(Section::Tabs) | None => {}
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
            Section::Tabs => {}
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
    /// page, and never the bookmark the tab runs.
    pub fn can_toggle_bookmark(&self, tab: &TabInfo) -> bool {
        let runs_it = tab.launched && self.is_bookmarked(&tab.url);
        !tab.url.is_empty() && tab.url != HOME_URL && !runs_it
    }

    /// Whether `url` is a saved bookmark (drives the toolbar bookmark icon).
    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.contains(url)
    }
}

/// Step the Tabs highlight by `dx`, `dy` over `tabs` in `cols` columns and the
/// New tab row under them (index `tabs`): Down from a card with none under it
/// and Up from the top row reach the row, which Up leaves for the last card and
/// Down for the first; a sideways step off the grid stays put.
fn tab_grid_step(selected: usize, dx: i32, dy: i32, cols: usize, tabs: usize) -> usize {
    match selected < tabs {
        false if dy < 0 => tabs.saturating_sub(1),
        false if dy > 0 => 0,
        false => selected,
        true if dy > 0 && selected + cols >= tabs => tabs,
        true if dy < 0 && selected < cols => tabs,
        true => crate::data::list::grid_step(selected, dx, dy, cols, tabs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_grid_wraps_through_the_new_tab_row() {
        let (cols, tabs) = (3, 5);
        let step = |at, dx, dy| tab_grid_step(at, dx, dy, cols, tabs);
        assert_eq!((step(5, 0, -1), step(5, 0, 1)), (4, 0));
        assert_eq!(step(5, 1, 0), 5);
        assert_eq!((step(3, 0, 1), step(2, 0, 1)), (5, 5));
        assert_eq!((step(0, 0, -1), step(2, 0, -1)), (5, 5));
        assert_eq!((step(1, 0, 1), step(4, 0, -1)), (4, 1));
        assert_eq!((step(0, 1, 0), step(4, 1, 0)), (1, 4));
        assert_eq!(tab_grid_step(0, 0, -1, cols, 0), 0);
    }
}
