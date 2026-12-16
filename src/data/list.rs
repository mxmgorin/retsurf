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
    /// Whether an action row follows the entries.
    action: bool,
    on: Row,
}

/// A row a [`ListCursor`] can be on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Entry(usize),
    Action,
}

impl ListCursor {
    /// A cursor over entries alone.
    pub fn plain() -> Self {
        Self {
            action: false,
            on: Row::Entry(0),
        }
    }

    /// A cursor over entries and the action row after them.
    pub fn with_action() -> Self {
        Self {
            action: true,
            on: Row::Entry(0),
        }
    }

    /// The highlighted row of the `len` entries and the action row after them.
    pub fn selected(&self, len: usize) -> usize {
        match self.on {
            Row::Entry(at) => at,
            Row::Action => len,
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
        let rows = len + usize::from(self.action);
        self.select(wrap(self.selected(len), dy, rows), len);
    }

    /// Put the highlight on row `index`, counted as [`Self::selected`] does,
    /// clamped to the last.
    pub fn select(&mut self, index: usize, len: usize) {
        self.on = match index < len {
            true => Row::Entry(index),
            false if self.action => Row::Action,
            false => Row::Entry(len.saturating_sub(1)),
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
            Row::Action => None,
        }
    }

    /// Whether the action row is highlighted. Only meaningful on a non-empty
    /// list (the row isn't shown otherwise).
    pub fn on_action_row(&self, len: usize) -> bool {
        len != 0 && self.on == Row::Action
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
