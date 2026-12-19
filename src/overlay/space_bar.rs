//! A bar of spaces over a list of tabs: each space by its number, then the `+`
//! past the last that opens a tab in a new one while there is room for one.

use crate::browser::MAX_SPACES;
use crate::data::list::wrap;

/// A stop on a space bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpaceStop {
    /// A space by its number, counted from 0.
    Space(usize),
    /// The `+` past the last space.
    New,
}

impl SpaceStop {
    /// The stop at `place` on a bar of `count` spaces.
    pub fn at(place: usize, count: usize) -> Self {
        match place < count {
            true => SpaceStop::Space(place),
            false => SpaceStop::New,
        }
    }

    /// Its place on a bar of `count` spaces.
    pub fn place(self, count: usize) -> usize {
        match self {
            SpaceStop::Space(number) => number.min(count),
            SpaceStop::New => count,
        }
    }

    /// The stop `delta` places along a bar of `count` spaces, past either end
    /// to the other.
    pub fn step(self, delta: i32, count: usize) -> Self {
        let stops = count + usize::from(has_plus(count));
        Self::at(wrap(self.place(count), delta, stops), count)
    }
}

/// Whether a bar of `count` spaces ends in the `+`: there is room for one more.
pub fn has_plus(count: usize) -> bool {
    count < MAX_SPACES
}

/// A space's name: its number, counted from 1.
pub fn space_label(number: usize) -> String {
    (number + 1).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_goes_round_through_the_plus() {
        let count = 2;
        let step = |stop: SpaceStop, delta| stop.step(delta, count);
        assert_eq!(step(SpaceStop::Space(1), 1), SpaceStop::New);
        assert_eq!(step(SpaceStop::New, 1), SpaceStop::Space(0));
        assert_eq!(step(SpaceStop::Space(0), -1), SpaceStop::New);
        assert_eq!(step(SpaceStop::New, -1), SpaceStop::Space(1));
    }

    #[test]
    fn a_full_bar_goes_round_without_the_plus() {
        let last = SpaceStop::Space(MAX_SPACES - 1);
        assert_eq!(last.step(1, MAX_SPACES), SpaceStop::Space(0));
        assert_eq!(SpaceStop::Space(0).step(-1, MAX_SPACES), last);
    }
}
