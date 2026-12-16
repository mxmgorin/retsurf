//! The Hub: a full-screen overlay over the page with Tabs / Bookmarks / History /
//! Downloads sections, opened from Quick Access's rows and the toolbar's chips.
//! It owns the overlay state (whether it's shown, which section is active) and the
//! Bookmarks, History, and Downloads stores. The central router ([`crate::app`])
//! maps gamepad / keyboard / mouse input to section switches, selection moves,
//! open, delete, and clear; [`crate::ui`] renders it.

use super::clear_row::ClearRow;
use crate::browser::HOME_URL;
use crate::config::{DownloadsConfig, HistoryConfig};
use crate::data::bookmarks::Bookmarks;
use crate::data::downloads::Downloads;
use crate::data::history::History;
use crate::data::page_icons;
use crate::data::session::TabInfo;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Tabs,
    Bookmarks,
    History,
    Downloads,
}

impl Section {
    /// Left-to-right order of the section bar.
    pub const ALL: [Section; 4] = [
        Section::Tabs,
        Section::Bookmarks,
        Section::History,
        Section::Downloads,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Tabs => "Tabs",
            Section::Bookmarks => "Bookmarks",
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
    section: Section,
    pub bookmarks: Bookmarks,
    history: History,
    pub downloads: Downloads,
    /// Highlighted row in the Tabs section. The tab list lives in the browser, so
    /// this index is clamped against `tab_count`, refreshed each frame the Hub is
    /// shown. The row at index `tab_count` is the "+ New tab" entry.
    tab_selected: usize,
    tab_count: usize,
    /// Columns the Tabs section is laid out in, recorded by the renderer each
    /// frame; one for a list.
    tab_cols: usize,
    /// History's and Downloads' clear row; one at a time is shown.
    clear_row: ClearRow,
}

impl Hub {
    pub fn new(
        history_cfg: &HistoryConfig,
        downloads_cfg: &DownloadsConfig,
        user_agent: String,
    ) -> Self {
        Self {
            visible: false,
            section: Section::Tabs,
            bookmarks: Bookmarks::load(),
            history: History::load(history_cfg),
            downloads: Downloads::load(downloads_cfg, user_agent),
            tab_selected: 0,
            tab_count: 0,
            tab_cols: 1,
            clear_row: ClearRow::default(),
        }
    }

    /// Show the Hub, resetting every section's highlight to the top, but Tabs'
    /// to the tab at `active_tab` of `tab_count`.
    pub fn open(&mut self, active_tab: usize, tab_count: usize) {
        self.visible = true;
        self.bookmarks.reset();
        self.history.reset();
        self.downloads.reset();
        self.tab_selected = active_tab;
        self.tab_count = tab_count;
        self.clear_row.disarm();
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

    pub fn section(&self) -> Section {
        self.section
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// Switch the active section by `delta` (clamped to the ends, no wrap).
    pub fn switch_section(&mut self, delta: i32) {
        let i = crate::data::list::step(self.section.index(), delta, Section::ALL.len());
        self.section = Section::ALL[i];
        self.clear_row.disarm();
    }

    /// Jump straight to a section.
    pub fn set_section(&mut self, section: Section) {
        self.section = section;
        self.clear_row.disarm();
    }

    /// History's and Downloads' clear row.
    pub fn clear_row(&self) -> &ClearRow {
        &self.clear_row
    }

    /// Activate the clear row: the first press arms, the second clears.
    pub fn clear_or_arm(&mut self) {
        if self.clear_row.press() {
            self.clear();
        }
    }

    /// One D-pad step: across a tab grid's columns, else sideways to the next
    /// section, and down a list's rows.
    pub fn nav(&mut self, dx: i32, dy: i32) {
        if self.section == Section::Tabs && self.tab_cols > 1 {
            self.clear_row.disarm();
            self.tab_selected =
                tab_grid_step(self.tab_selected, dx, dy, self.tab_cols, self.tab_count);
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

    /// Whether the Tabs section is laid out in columns, where Left/Right move
    /// across them.
    pub fn tab_grid(&self) -> bool {
        self.tab_cols > 1
    }

    /// Move the active section's selection by `dy` rows.
    pub fn move_sel(&mut self, dy: i32) {
        self.clear_row.disarm();
        match self.section {
            Section::Bookmarks => self.bookmarks.move_sel(dy),
            Section::History => self.history.move_sel(dy),
            Section::Downloads => self.downloads.move_sel(dy),
            // The tabs at `0..tab_count`, then the New tab row.
            Section::Tabs => {
                self.tab_selected =
                    crate::data::list::wrap(self.tab_selected, dy, self.tab_count + 1);
            }
        }
    }

    /// Put the active section's highlight on row `index`, counted as
    /// [`Self::move_sel`] does.
    pub fn select(&mut self, index: usize) {
        self.clear_row.disarm();
        match self.section {
            Section::Bookmarks => self.bookmarks.select(index),
            Section::History => self.history.select(index),
            Section::Downloads => self.downloads.select(index),
            Section::Tabs => self.tab_selected = index.min(self.tab_count),
        }
    }

    /// Highlighted row in the Tabs section: the tabs at `0..tab_count`, then
    /// the New tab row.
    pub fn tab_selected(&self) -> usize {
        self.tab_selected
    }

    /// The tab the Tabs section's highlight is on; `None` on the New tab row.
    pub fn selected_tab(&self) -> Option<usize> {
        (self.tab_selected < self.tab_count).then_some(self.tab_selected)
    }

    /// Whether the active section's leading clear row is highlighted — History's
    /// "Clear all" or Downloads' "Clear finished" (A then clears, mirroring how A
    /// on the Tabs "+ New tab" row opens a tab).
    pub fn clear_selected(&self) -> bool {
        match self.section {
            Section::History => self.history.clear_selected(),
            Section::Downloads => self.downloads.clear_selected(),
            Section::Tabs | Section::Bookmarks => false,
        }
    }

    /// Refresh the known tab count (the tab list lives in the browser), keeping the
    /// Tabs selection in range, on a tab or on the New tab row as it was. Called
    /// each frame the Hub is shown.
    pub fn set_tab_count(&mut self, count: usize) {
        self.tab_selected = recount(self.tab_selected, self.tab_count, count);
        self.tab_count = count;
    }

    /// URL of the highlighted entry in the active section, if any (Tabs: none;
    /// Downloads: the `file://` URL of a successfully finished entry).
    pub fn selected_url(&self) -> Option<String> {
        match self.section {
            Section::Bookmarks => self
                .bookmarks
                .selected_index()
                .map(|i| self.bookmarks.all()[i].url.clone()),
            Section::History => self.history.selected_url(),
            Section::Downloads | Section::Tabs => None,
        }
    }

    /// Remove the highlighted entry in the active section (Downloads: cancels the
    /// entry instead while it's still in flight). A no-op for Tabs and
    /// Bookmarks, whose removal the caller owns.
    pub fn remove_selected(&mut self) {
        match self.section {
            Section::History => self.history.remove_selected(),
            Section::Downloads => self.downloads.remove_selected(),
            Section::Tabs | Section::Bookmarks => {}
        }
    }

    /// Remove the entry at `index` in the active section; Tabs and Bookmarks
    /// as for [`Self::remove_selected`].
    pub fn remove_at(&mut self, index: usize) {
        match self.section {
            Section::History => self.history.remove(index),
            Section::Downloads => self.downloads.remove(index),
            Section::Tabs | Section::Bookmarks => {}
        }
    }

    /// Clear the active section's list: all history entries, or all finished
    /// downloads (active ones stay). Goes through [`Self::clear_or_arm`].
    fn clear(&mut self) {
        match self.section {
            Section::History => {
                self.history.clear();
                page_icons::prune(&self.icon_hosts(false));
            }
            Section::Downloads => self.downloads.clear_finished(),
            Section::Tabs | Section::Bookmarks => {}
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

/// The Tabs highlight at `selected` once `count` tabs replace `before`: on a
/// tab still, or on the New tab row after them.
fn recount(selected: usize, before: usize, count: usize) -> usize {
    match selected < before {
        true => selected.min(count.saturating_sub(1)),
        false => count,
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

    /// Closing a tab keeps the highlight on a tab, and opening one keeps it on
    /// the New tab row.
    #[test]
    fn the_tab_highlight_keeps_its_kind() {
        assert_eq!((recount(2, 3, 2), recount(0, 3, 2)), (1, 0));
        assert_eq!((recount(2, 2, 3), recount(3, 3, 2)), (3, 2));
        assert_eq!(recount(1, 3, 3), 1);
    }
}
