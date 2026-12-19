//! A bar of spaces over a list of tabs: each space by its number, then the `+`
//! past the last that opens a tab in a new one.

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
}

/// A space's name: its number, counted from 1.
pub fn space_label(number: usize) -> String {
    (number + 1).to_string()
}
