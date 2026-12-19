//! State of the Tabs screen of the full-screen list overlay: the open tabs a
//! space at a time, stepped on a space bar whose `+` opens a tab in a new
//! space, and the highlight among the shown space's tabs and the new-tab row
//! after them. The shown space is held by its id, so it stays as spaces before
//! it come and go; once it is gone the space to its left shows, the first for
//! the first.

use super::space_bar::SpaceStop;
use crate::browser::SpaceId;
use crate::data::list::{ListCursor, grid_step};

/// The Tabs screen: the space it shows and the highlight in it.
pub struct TabList {
    /// Each open tab's space, in tab order: a space's tabs side by side.
    spaces: Vec<SpaceId>,
    /// The space shown; `None` on the `+`.
    shown: Option<SpaceId>,
    /// The shown space's number, where its left neighbour is once it is gone.
    number: usize,
    /// The highlight among the shown space's tabs, then the new-tab row.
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
        self.number = self.stop().place(self.count());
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
                    self.show(SpaceStop::Space(left.min(self.count().saturating_sub(1))));
                }
            }
        }
        self.cursor.clamp(self.shown_tabs().len());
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

    /// How many spaces the bar shows before its `+`.
    pub fn count(&self) -> usize {
        self.order().len()
    }

    /// The stop shown on the bar.
    pub fn stop(&self) -> SpaceStop {
        let order = self.order();
        match self
            .shown
            .and_then(|shown| order.iter().position(|&s| s == shown))
        {
            Some(number) => SpaceStop::Space(number),
            None => SpaceStop::New,
        }
    }

    /// Show `stop`, the highlight on its first row.
    pub fn show(&mut self, stop: SpaceStop) {
        let count = self.count();
        self.shown = match stop {
            SpaceStop::Space(number) => self.order().get(number).copied(),
            SpaceStop::New => None,
        };
        self.number = stop.place(count);
        self.cursor.select(0, self.shown_tabs().len());
    }

    /// Show the stop `delta` places along the bar, past either end to the other.
    pub fn step(&mut self, delta: i32) {
        self.show(self.stop().step(delta, self.count()));
    }

    /// The shown space's tabs, by index among all; none on the `+`.
    pub fn shown_tabs(&self) -> Vec<usize> {
        let in_shown = |&(_, space): &(usize, &SpaceId)| Some(*space) == self.shown;
        let tabs = self.spaces.iter().enumerate().filter(in_shown);
        tabs.map(|(index, _)| index).collect()
    }

    /// The space a new tab opens in, by number: the one shown, or a new one
    /// past the last on the `+`.
    pub fn new_tab_space(&self) -> Option<usize> {
        match self.stop() {
            SpaceStop::Space(number) => Some(number),
            SpaceStop::New => None,
        }
    }

    /// The highlighted row: the shown tabs by place, then the new-tab row.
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
        let len = self.shown_tabs().len();
        let at = tab_grid_step(self.selected(), dx, dy, self.cols, len);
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
    /// the spaces through the `+`, which holds the new-tab row alone.
    #[test]
    fn it_shows_a_space_at_a_time() {
        let mut list = TabList::new();
        list.show_tab(2, spaces(&[7, 7, 9, 9]));
        assert_eq!((list.stop(), list.count()), (SpaceStop::Space(1), 2));
        assert_eq!(
            (list.shown_tabs(), list.selected_tab()),
            (vec![2, 3], Some(2))
        );
        list.step(1);
        assert_eq!(list.stop(), SpaceStop::New);
        assert_eq!((list.shown_tabs(), list.selected_tab()), (vec![], None));
        assert_eq!(list.new_tab_space(), None);
        list.step(1);
        assert_eq!(
            (list.stop(), list.selected_tab()),
            (SpaceStop::Space(0), Some(0))
        );
        assert_eq!(list.new_tab_space(), Some(0));
    }

    /// The shown space stays as one before it goes, and gives way to its left
    /// neighbour as it goes itself, or to the next for the first.
    #[test]
    fn the_shown_space_follows_its_id() {
        let mut list = TabList::new();
        list.show_tab(2, spaces(&[1, 2, 3]));
        list.set_spaces(spaces(&[2, 3]));
        assert_eq!(
            (list.stop(), list.shown_tabs()),
            (SpaceStop::Space(1), vec![1])
        );
        list.set_spaces(spaces(&[2]));
        assert_eq!(
            (list.stop(), list.shown_tabs()),
            (SpaceStop::Space(0), vec![0])
        );
        list.show_tab(0, spaces(&[1, 2]));
        list.set_spaces(spaces(&[2]));
        assert_eq!(
            (list.stop(), list.shown_tabs()),
            (SpaceStop::Space(0), vec![0])
        );
    }
}
