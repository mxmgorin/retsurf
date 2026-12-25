//! A bar of spaces over a list of tabs, each space in its place.

use crate::browser::MAX_SPACES;

/// Whether `count` spaces leave room for a new one.
pub fn has_room(count: usize) -> bool {
    count < MAX_SPACES
}
