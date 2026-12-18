//! Which tab a close leaves shown and which one the tab cap closes, decided
//! over the tabs' recency stamps (see `Tab::shown`) by plain functions.

use std::cmp::Reverse;

/// The tab to show once the one at `closed` goes: the most recently shown or
/// opened of the rest, the nearest on a tie, right before left; an index into
/// the tabs left. `None` when no tab is left.
pub(super) fn focus_after_close(stamps: &[u64], closed: usize) -> Option<usize> {
    let (at, _) = stamps
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != closed)
        .max_by_key(|&(i, &stamp)| (stamp, Reverse(i.abs_diff(closed)), i))?;
    Some(if at > closed { at - 1 } else { at })
}

/// The tab the cap closes: the one shown or opened longest ago other than
/// `active`, the first opened on a tie; `None` with no other tab.
pub(super) fn cap_victim(stamps: &[u64], active: usize) -> Option<usize> {
    let (at, _) = stamps
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != active)
        .min_by_key(|&(i, &stamp)| (stamp, i))?;
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_close_shows_the_tab_shown_last() {
        assert_eq!(focus_after_close(&[5, 9, 7, 2], 1), Some(1));
        assert_eq!(focus_after_close(&[5, 9, 7, 2], 2), Some(1));
        assert_eq!(focus_after_close(&[9, 3], 0), Some(0));
        assert_eq!(focus_after_close(&[4], 0), None);
    }

    #[test]
    fn the_cap_closes_the_tab_used_longest_ago() {
        assert_eq!(cap_victim(&[5, 2, 7], 2), Some(1));
        assert_eq!(cap_victim(&[1, 8, 3], 0), Some(2));
        assert_eq!(cap_victim(&[0, 0, 4], 2), Some(0));
        assert_eq!(cap_victim(&[3], 0), None);
    }

    /// Tabs never shown nor stamped fall back to the neighbour, right first.
    #[test]
    fn a_tie_goes_to_the_nearest_tab() {
        assert_eq!(focus_after_close(&[0, 0, 0, 0], 1), Some(1));
        assert_eq!(focus_after_close(&[0, 0, 0], 2), Some(1));
        assert_eq!(focus_after_close(&[0, 0, 0, 0, 0], 4), Some(3));
    }
}
