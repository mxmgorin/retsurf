//! The row that clears a list for good, so it acts on a second press: the first
//! only arms it, and any move off the row disarms it. Rendering lives in
//! [`crate::ui`].

/// A clear row's state: whether a first press armed it.
#[derive(Default)]
pub struct ClearRow {
    armed: bool,
}

impl ClearRow {
    /// Whether a first press armed the row.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// A press on the row: arms it, or disarms it and returns `true` when it
    /// already was.
    pub fn press(&mut self) -> bool {
        self.armed = !self.armed;
        !self.armed
    }

    /// Drops a first press.
    pub fn disarm(&mut self) {
        self.armed = false;
    }

    /// What A does on the row, while there is something to clear.
    pub fn verb(&self) -> &'static str {
        match self.armed {
            true => "confirm",
            false => "clear",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One press must never clear anything: it only arms the row.
    #[test]
    fn the_second_press_clears() {
        let mut row = ClearRow::default();
        assert!(!row.press());
        assert_eq!((row.armed(), row.verb()), (true, "confirm"));
        assert!(row.press());
        assert_eq!((row.armed(), row.verb()), (false, "clear"));
    }

    #[test]
    fn a_move_off_the_row_disarms_it() {
        let mut row = ClearRow::default();
        row.press();
        row.disarm();
        assert!(!row.press());
    }
}
