//! State of the Tabs screen of the full-screen list overlay: the open tabs a
//! space at a time, stepped on a space bar, and the highlight among the shown
//! space's tabs and the new-tab row after them, whose New space opens a tab in
//! a new space while there is room. The shown space is held by its id, so it
//! stays as spaces before it come and go; once it is gone the space to its left
//! shows, the first for the first.

use crate::browser::{MAX_SPACES, SpaceId};
use crate::data::list::{ListCursor, grid_step, wrap};

/// The label of the row that opens a new tab.
pub const NEW_TAB: &str = "New tab";
/// The label of the row that opens a tab in a new space.
pub const NEW_SPACE: &str = "New space";

/// New space's place on the new-tab row, after New tab.
const NEW_SPACE_AT: usize = 1;

/// Whether a bar of `count` spaces shows: a lone space has none to step to.
pub fn shows_bar(count: usize) -> bool {
    count > 1
}

/// Whether `count` spaces leave room for a new one.
pub fn has_room(count: usize) -> bool {
    count < MAX_SPACES
}

/// The Tabs screen: the space it shows and the highlight in it.
pub struct TabList {
    /// Each open tab's space, in tab order: a space's tabs side by side.
    spaces: Vec<SpaceId>,
    /// The space shown; `None` with no tabs.
    shown: Option<SpaceId>,
    /// The shown space's number, where its left neighbour is once it is gone.
    number: usize,
    /// The highlight among the shown space's tabs, then the new-tab row's
    /// actions: New tab, and New space while there is room.
    cursor: ListCursor,
    /// Columns the tabs are laid out in, recorded by the renderer each frame;
    /// one for a list.
    cols: usize,
}

impl TabList {
    pub fn new() -> Self {
        Self {
            spaces: Vec::new(),
            shown: None,
            number: 0,
            cursor: ListCursor::with_action(),
            cols: 1,
        }
    }

    /// Show the space of the tab at `tab` among tabs in `spaces`, the
    /// highlight on it.
    pub fn show_tab(&mut self, tab: usize, spaces: Vec<SpaceId>) {
        self.spaces = spaces;
        self.shown = self.spaces.get(tab).copied();
        self.number = self.shown_number();
        self.share_new_row();
        let tabs = self.shown_tabs();
        let at = tabs.iter().position(|&index| index == tab).unwrap_or(0);
        self.cursor.select(at, tabs.len());
    }

    /// Take in the tabs' spaces anew; the highlight stays in range.
    pub fn set_spaces(&mut self, spaces: Vec<SpaceId>) {
        self.spaces = spaces;
        if let Some(shown) = self.shown {
            match self.order().iter().position(|&space| space == shown) {
                Some(number) => self.number = number,
                None => {
                    let left = self.number.saturating_sub(1);
                    self.show(left.min(self.count().saturating_sub(1)));
                }
            }
        }
        self.share_new_row();
        self.cursor.clamp(self.shown_tabs().len());
    }

    /// Give the new-tab row its New space while there is room for one.
    fn share_new_row(&mut self) {
        self.cursor.set_actions(self.new_row_actions());
    }

    /// How many actions the new-tab row holds: New tab, and New space while
    /// there is room for one.
    pub fn new_row_actions(&self) -> usize {
        1 + usize::from(has_room(self.count()))
    }

    /// The spaces in the bar's order.
    fn order(&self) -> Vec<SpaceId> {
        let mut order: Vec<SpaceId> = Vec::new();
        for &space in &self.spaces {
            if order.last() != Some(&space) {
                order.push(space);
            }
        }
        order
    }

    /// How many spaces the bar shows.
    pub fn count(&self) -> usize {
        self.order().len()
    }

    /// Whether the space bar shows: only with more than one space.
    pub fn shows_bar(&self) -> bool {
        shows_bar(self.count())
    }

    /// The shown space's number on the bar, counted from 0.
    pub fn shown_number(&self) -> usize {
        let order = self.order();
        self.shown
            .and_then(|shown| order.iter().position(|&s| s == shown))
            .unwrap_or(0)
    }

    /// Show the space numbered `number`, the highlight on its first row.
    pub fn show(&mut self, number: usize) {
        self.shown = self.order().get(number).copied();
        self.number = number;
        self.cursor.select(0, self.shown_tabs().len());
    }

    /// Show the space `delta` places along the bar, past either end to the other.
    pub fn step(&mut self, delta: i32) {
        self.show(wrap(self.shown_number(), delta, self.count()));
    }

    /// The shown space's tabs, by index among all.
    pub fn shown_tabs(&self) -> Vec<usize> {
        let in_shown = |&(_, space): &(usize, &SpaceId)| Some(*space) == self.shown;
        let tabs = self.spaces.iter().enumerate().filter(in_shown);
        tabs.map(|(index, _)| index).collect()
    }

    /// Whether the new-tab row's New space is highlighted.
    pub fn new_space_selected(&self) -> bool {
        self.cursor.action() == Some(NEW_SPACE_AT)
    }

    /// The highlighted row: the shown tabs by place, then the new-tab row's
    /// actions.
    pub fn selected(&self) -> usize {
        self.cursor.selected(self.shown_tabs().len())
    }

    /// The highlighted tab, by index among all; `None` on the new-tab row.
    pub fn selected_tab(&self) -> Option<usize> {
        let at = self.cursor.entry_index()?;
        self.shown_tabs().get(at).copied()
    }

    /// Move the highlight by `dy` rows, past either end to the other.
    pub fn move_sel(&mut self, dy: i32) {
        self.cursor.move_sel(dy, self.shown_tabs().len());
    }

    /// Whether the highlight is on the new-tab row with New space beside New tab.
    pub fn on_shared_row(&self) -> bool {
        self.cursor.on_shared_row()
    }

    /// Move the highlight `dx` actions along the new-tab row; returns whether
    /// it was on that row with more than one.
    pub fn move_across(&mut self, dx: i32) -> bool {
        self.cursor.move_across(dx)
    }

    /// Put the highlight on row `index`, counted as [`Self::selected`] does.
    pub fn select(&mut self, index: usize) {
        self.cursor.select(index, self.shown_tabs().len());
    }

    /// Record the columns the renderer lays the tabs out in.
    pub fn set_cols(&mut self, cols: usize) {
        self.cols = cols.max(1);
    }

    /// Whether the tabs are laid out in columns, where Left/Right move across
    /// them.
    pub fn grid(&self) -> bool {
        self.cols > 1
    }

    /// One D-pad step over the grid and the new-tab row under it.
    pub fn grid_step(&mut self, dx: i32, dy: i32) {
        if dy == 0 && self.move_across(dx) {
            return;
        }
        let len = self.shown_tabs().len();
        let at = tab_grid_step(self.selected().min(len), dx, dy, self.cols, len);
        self.cursor.select(at, len);
    }
}

/// Step the highlight by `dx`, `dy` over `tabs` in `cols` columns and the New
/// tab row under them (index `tabs`): off the grid's bottom or top to the row,
/// from the row Up to the last card and Down to the first.
fn tab_grid_step(selected: usize, dx: i32, dy: i32, cols: usize, tabs: usize) -> usize {
    match selected < tabs {
        false if dy < 0 => tabs.saturating_sub(1),
        false if dy > 0 => 0,
        false => selected,
        true if dy > 0 && selected + cols >= tabs => tabs,
        true if dy < 0 && selected < cols => tabs,
        true => grid_step(selected, dx, dy, cols, tabs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Tabs in spaces by the ids `ids`.
    fn spaces(ids: &[u32]) -> Vec<SpaceId> {
        ids.iter().map(|&id| SpaceId::of(id)).collect()
    }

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

    /// It opens on the tab's space with the tab highlighted, and steps round
    /// the spaces.
    #[test]
    fn it_shows_a_space_at_a_time() {
        let mut list = TabList::new();
        list.show_tab(2, spaces(&[7, 7, 9, 9]));
        assert_eq!((list.shown_number(), list.count()), (1, 2));
        assert_eq!(
            (list.shown_tabs(), list.selected_tab()),
            (vec![2, 3], Some(2))
        );
        list.step(1);
        assert_eq!((list.shown_number(), list.selected_tab()), (0, Some(0)));
        list.step(-1);
        assert_eq!(list.shown_number(), 1);
    }

    /// The new-tab row holds New space beside New tab while there is room.
    #[test]
    fn new_space_shares_the_new_tab_row_while_there_is_room() {
        let mut list = TabList::new();
        list.show_tab(0, spaces(&[1, 2]));
        list.move_sel(-1);
        assert!(!list.new_space_selected());
        assert!(list.move_across(1));
        assert!(list.new_space_selected());
        assert_eq!(list.selected(), 2);
        let full: Vec<u32> = (0..MAX_SPACES as u32).collect();
        list.set_spaces(spaces(&full));
        assert!(!list.new_space_selected());
        assert!(!list.move_across(1));
    }

    /// The shown space stays as one before it goes, and gives way to its left
    /// neighbour as it goes itself, or to the next for the first.
    #[test]
    fn the_shown_space_follows_its_id() {
        let mut list = TabList::new();
        list.show_tab(2, spaces(&[1, 2, 3]));
        list.set_spaces(spaces(&[2, 3]));
        assert_eq!((list.shown_number(), list.shown_tabs()), (1, vec![1]));
        list.set_spaces(spaces(&[2]));
        assert_eq!((list.shown_number(), list.shown_tabs()), (0, vec![0]));
        list.show_tab(0, spaces(&[1, 2]));
        list.set_spaces(spaces(&[2]));
        assert_eq!((list.shown_number(), list.shown_tabs()), (0, vec![0]));
    }
}
