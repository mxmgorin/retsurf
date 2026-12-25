//! Shared list-highlight arithmetic: the one spelling of a clamped selection
//! step and of a wrapping one, and the stores' [`ListCursor`] built on the second.

/// Step `selected` by `dy` within a `len`-row list, clamped to its ends
/// (0 when the list is empty).
pub fn step(selected: usize, dy: i32, len: usize) -> usize {
    (selected as i32 + dy).clamp(0, (len as i32 - 1).max(0)) as usize
}

/// Step `selected` by `dy` within a `len`-row list, past either end to the
/// other (0 when the list is empty).
pub fn wrap(selected: usize, dy: i32, len: usize) -> usize {
    match len {
        0 => 0,
        _ => (selected as i32 + dy).rem_euclid(len as i32) as usize,
    }
}

/// Step `selected` across a `len`-item grid of `cols` columns: `dx` to the
/// next item in reading order, `dy` a whole row; a step off the grid stays put.
pub fn grid_step(selected: usize, dx: i32, dy: i32, cols: usize, len: usize) -> usize {
    let to = selected as i32 + dx + dy * cols.max(1) as i32;
    match (0..len as i32).contains(&to) {
        true => to as usize,
        false => selected,
    }
}

/// Highlighted row in a Hub section: an entry, or the action row pinned after
/// the entries. The entry count is passed per call: the owning store holds the
/// data.
pub struct ListCursor {
    /// How many actions share the row after the entries, side by side.
    actions: usize,
    on: Row,
}

/// A row a [`ListCursor`] can be on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Entry(usize),
    /// An action of the action row, by its place there.
    Action(usize),
}

impl ListCursor {
    /// A cursor over entries and the action row after them.
    pub fn with_action() -> Self {
        Self {
            actions: 1,
            on: Row::Entry(0),
        }
    }

    /// The highlighted row of the `len` entries and the action row after them,
    /// each action counted as a row of its own.
    pub fn selected(&self, len: usize) -> usize {
        match self.on {
            Row::Entry(at) => at,
            Row::Action(at) => len + at,
        }
    }

    /// Share the action row among `actions`; the highlight stays on it.
    pub fn set_actions(&mut self, actions: usize) {
        self.actions = actions.max(1);
        if let Row::Action(at) = self.on {
            self.on = Row::Action(at.min(self.actions - 1));
        }
    }

    /// The highlighted action, by its place on the action row.
    pub fn action(&self) -> Option<usize> {
        match self.on {
            Row::Action(at) => Some(at),
            Row::Entry(_) => None,
        }
    }

    /// Whether the highlight is on an action row of more than one action.
    pub fn on_shared_row(&self) -> bool {
        matches!(self.on, Row::Action(_)) && self.actions > 1
    }

    /// Move the highlight `dx` actions along the action row, past either end
    /// to the other; returns whether it was on a row of more than one.
    pub fn move_across(&mut self, dx: i32) -> bool {
        match self.on {
            Row::Action(at) if self.actions > 1 => {
                self.on = Row::Action(wrap(at, dx, self.actions));
                true
            }
            _ => false,
        }
    }

    /// Reset the highlight to the first entry.
    pub fn reset(&mut self) {
        self.on = Row::Entry(0);
    }

    /// Move the highlight by `dy` rows over the `len` entries and the action row,
    /// past either end to the other. No-op on an empty list.
    pub fn move_sel(&mut self, dy: i32, len: usize) {
        if len == 0 {
            return;
        }
        // The action row is one line, entered on its first action.
        let line = match self.on {
            Row::Entry(at) => at,
            Row::Action(_) => len,
        };
        self.select(wrap(line, dy, len + 1), len);
    }

    /// Put the highlight on row `index`, counted as [`Self::selected`] does,
    /// clamped to the last.
    pub fn select(&mut self, index: usize, len: usize) {
        self.on = match index < len {
            true => Row::Entry(index),
            false => Row::Action((index - len).min(self.actions - 1)),
        };
    }

    /// Keep the highlight on an entry after the list shrank to `len` entries;
    /// on the action row it stays.
    pub fn clamp(&mut self, len: usize) {
        if let Row::Entry(at) = self.on {
            self.on = Row::Entry(at.min(len.saturating_sub(1)));
        }
    }

    /// Index into the entries of the highlighted row; `None` on the action row.
    pub fn entry_index(&self) -> Option<usize> {
        match self.on {
            Row::Entry(at) => Some(at),
            Row::Action(_) => None,
        }
    }

    /// Whether the action row is highlighted. Only meaningful on a non-empty
    /// list (the row isn't shown otherwise).
    pub fn on_action_row(&self, len: usize) -> bool {
        len != 0 && matches!(self.on, Row::Action(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rows of three, the second partial: items 0..5.
    const LEN: usize = 5;
    const COLS: usize = 3;

    #[test]
    fn grid_step_moves_by_rows_and_crosses_row_ends_sideways() {
        assert_eq!(grid_step(1, 0, 1, COLS, LEN), 4);
        assert_eq!(grid_step(4, 0, -1, COLS, LEN), 1);
        assert_eq!(grid_step(2, 1, 0, COLS, LEN), 3);
        assert_eq!(grid_step(3, -1, 0, COLS, LEN), 2);
    }

    #[test]
    fn the_cursor_wraps_through_its_action_row() {
        let mut cursor = ListCursor::with_action();
        cursor.move_sel(-1, LEN);
        assert_eq!((cursor.entry_index(), cursor.selected(LEN)), (None, LEN));
        cursor.move_sel(-1, LEN);
        assert_eq!(cursor.entry_index(), Some(LEN - 1));
        cursor.move_sel(2, LEN);
        assert_eq!(cursor.entry_index(), Some(0));
    }

    #[test]
    fn the_cursor_crosses_a_shared_action_row() {
        let mut cursor = ListCursor::with_action();
        cursor.set_actions(2);
        cursor.move_sel(-1, LEN);
        assert_eq!(cursor.action(), Some(0));
        assert!(cursor.move_across(1));
        assert_eq!((cursor.action(), cursor.selected(LEN)), (Some(1), LEN + 1));
        assert!(cursor.move_across(1));
        assert_eq!(cursor.action(), Some(0));
        assert!(cursor.move_across(-1));
        cursor.move_sel(-1, LEN);
        assert_eq!(cursor.entry_index(), Some(LEN - 1));
        cursor.select(LEN + 1, LEN);
        cursor.set_actions(1);
        assert_eq!(cursor.action(), Some(0));
        assert!(!cursor.move_across(1));
    }

    /// A shrinking list keeps the highlight on an entry, or on the action row.
    #[test]
    fn the_cursor_keeps_its_row_kind() {
        let mut cursor = ListCursor::with_action();
        cursor.select(LEN - 1, LEN);
        cursor.clamp(LEN - 1);
        assert_eq!(cursor.entry_index(), Some(LEN - 2));
        cursor.select(LEN, LEN);
        cursor.clamp(LEN - 1);
        assert!(cursor.on_action_row(LEN - 1));
    }

    #[test]
    fn grid_step_off_the_grid_stays_put() {
        assert_eq!(grid_step(2, 0, 1, COLS, LEN), 2, "no item under it");
        assert_eq!(grid_step(1, 0, -1, COLS, LEN), 1);
        assert_eq!(grid_step(0, -1, 0, COLS, LEN), 0);
        assert_eq!(grid_step(4, 1, 0, COLS, LEN), 4);
    }
}
