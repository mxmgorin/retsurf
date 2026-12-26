//! Where a tab goes and which one shows as tabs come and go, decided by plain
//! functions over the tabs' spaces, each space's tabs side by side, and their
//! recency stamps (see `Tab::shown`).

use super::MAX_SPACES;
use crate::data::list::wrap;
use std::cmp::Reverse;
use std::ops::Range;

/// Where a tab joins `space`: after its last tab, or at the end for a space
/// with none yet.
pub(super) fn insert_at<S: PartialEq>(spaces: &[S], space: &S) -> usize {
    spaces
        .iter()
        .rposition(|s| s == space)
        .map_or(spaces.len(), |at| at + 1)
}

/// The tabs of the space the tab at `at` is in.
pub(super) fn run_of<S: PartialEq>(spaces: &[S], at: usize) -> Range<usize> {
    let space = &spaces[at];
    let start = spaces[..at]
        .iter()
        .rposition(|s| s != space)
        .map_or(0, |i| i + 1);
    let end = spaces[at..]
        .iter()
        .position(|s| s != space)
        .map_or(spaces.len(), |i| at + i);
    start..end
}

/// Each tab's space number: the place of its space among them, from 0.
pub(super) fn space_numbers<S: PartialEq>(spaces: &[S]) -> Vec<usize> {
    let mut number = 0;
    (0..spaces.len())
        .map(|at| {
            if at > 0 && spaces[at] != spaces[at - 1] {
                number += 1;
            }
            number
        })
        .collect()
}

/// How many spaces `spaces` holds.
pub(super) fn space_count<S: PartialEq>(spaces: &[S]) -> usize {
    space_numbers(spaces).last().map_or(0, |last| last + 1)
}

/// The space numbered `number`, if there is one.
pub(super) fn nth_space<S: PartialEq + Copy>(spaces: &[S], number: usize) -> Option<S> {
    let numbers = space_numbers(spaces);
    let at = numbers.iter().position(|&n| n == number)?;
    Some(spaces[at])
}

/// The tab to show once the one at `closed` goes: the most recently shown or
/// opened of the rest of its space, else of the space to its left, else of the
/// one to its right; the nearest on a tie, right before left. An index into
/// the tabs left; `None` when none is left.
pub(super) fn focus_after_close<S: PartialEq>(
    stamps: &[u64],
    spaces: &[S],
    closed: usize,
) -> Option<usize> {
    let pick = |tabs: Range<usize>| {
        tabs.filter(|&i| i != closed)
            .max_by_key(|&i| (stamps[i], Reverse(i.abs_diff(closed)), i))
    };
    let run = run_of(spaces, closed);
    let left = run.start.checked_sub(1).map(|at| run_of(spaces, at));
    let right = (run.end < spaces.len()).then(|| run_of(spaces, run.end));
    let at = pick(run)
        .or_else(|| left.and_then(pick))
        .or_else(|| right.and_then(pick))?;
    Some(if at > closed { at - 1 } else { at })
}

/// The tab `delta` places along the space of the tab at `at`, past either end
/// to the other.
pub(super) fn step_in_space<S: PartialEq>(spaces: &[S], at: usize, delta: i32) -> usize {
    let run = run_of(spaces, at);
    run.start + wrap(at - run.start, delta, run.len())
}

/// The tab to show in the space `delta` places along from the one of the tab
/// at `at`, past either end to the other: its most recently shown or opened.
/// `None` with one space.
pub(super) fn step_space<S: PartialEq>(
    stamps: &[u64],
    spaces: &[S],
    at: usize,
    delta: i32,
) -> Option<usize> {
    let numbers = space_numbers(spaces);
    let count = numbers.last().map_or(0, |last| last + 1);
    if count < 2 {
        return None;
    }
    let to = wrap(numbers[at], delta, count);
    (0..spaces.len())
        .filter(|&i| numbers[i] == to)
        .max_by_key(|&i| (stamps[i], i))
}

/// Where a tab carried `delta` spaces along from the one of the tab at `at`
/// goes: a space by number, or `None` for a new one past the last. Spaces and
/// the new one go round, the new one skipped by a tab alone in its space,
/// which would only make its own again, and once [`MAX_SPACES`] are open.
pub(super) fn carry_to<S: PartialEq>(spaces: &[S], at: usize, delta: i32) -> Option<usize> {
    let numbers = space_numbers(spaces);
    let count = space_count(spaces);
    let alone = run_of(spaces, at).len() == 1;
    let places = count + usize::from(!alone && count < MAX_SPACES);
    let to = wrap(numbers[at], delta, places);
    (to < count).then_some(to)
}

/// The tab the limit unloads: of the `candidates`, the one shown or opened
/// longest ago, the first opened on a tie; `None` with no candidate.
pub(super) fn cap_victim(stamps: &[u64], candidates: &[bool]) -> Option<usize> {
    let (at, _) = stamps
        .iter()
        .enumerate()
        .filter(|&(i, _)| candidates[i])
        .min_by_key(|&(i, &stamp)| (stamp, i))?;
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One space throughout, for the rules that do not look at spaces.
    const ONE: [u8; 5] = [0; 5];

    #[test]
    fn a_tab_joins_the_end_of_its_space() {
        assert_eq!(insert_at(&[1, 1, 2, 2, 3], &2), 4);
        assert_eq!(insert_at(&[1, 1, 2], &1), 2);
        assert_eq!(insert_at(&[1, 2], &3), 2);
        assert_eq!(insert_at::<u8>(&[], &1), 0);
    }

    #[test]
    fn a_space_runs_side_by_side() {
        let spaces = [1, 1, 2, 2, 2, 3];
        assert_eq!(run_of(&spaces, 0), 0..2);
        assert_eq!(run_of(&spaces, 3), 2..5);
        assert_eq!(run_of(&spaces, 5), 5..6);
    }

    #[test]
    fn spaces_number_by_their_order() {
        let spaces = [7, 7, 3, 9, 9];
        assert_eq!(space_numbers(&spaces), [0, 0, 1, 2, 2]);
        assert_eq!(nth_space(&spaces, 1), Some(3));
        assert_eq!(nth_space(&spaces, 3), None);
    }

    #[test]
    fn a_close_shows_the_tab_shown_last() {
        assert_eq!(focus_after_close(&[5, 9, 7, 2], &ONE[..4], 1), Some(1));
        assert_eq!(focus_after_close(&[5, 9, 7, 2], &ONE[..4], 2), Some(1));
        assert_eq!(focus_after_close(&[9, 3], &ONE[..2], 0), Some(0));
        assert_eq!(focus_after_close(&[4], &ONE[..1], 0), None);
    }

    /// The closed tab's space keeps the focus while it has a tab; past its
    /// last, the space to its left takes it, or the one to its right for the
    /// first.
    #[test]
    fn a_close_stays_in_its_space() {
        let spaces = [1, 1, 2, 2];
        assert_eq!(focus_after_close(&[1, 2, 9, 3], &spaces, 1), Some(0));
        assert_eq!(focus_after_close(&[1, 9, 5, 3], &[1, 2, 2, 3], 3), Some(1));
        assert_eq!(focus_after_close(&[9, 2, 1], &[1, 2, 3], 2), Some(1));
        assert_eq!(focus_after_close(&[1, 5, 3], &[1, 2, 2], 0), Some(0));
    }

    /// Tabs never shown nor stamped fall back to the neighbour, right first.
    #[test]
    fn a_tie_goes_to_the_nearest_tab() {
        assert_eq!(focus_after_close(&[0, 0, 0, 0], &ONE[..4], 1), Some(1));
        assert_eq!(focus_after_close(&[0, 0, 0], &ONE[..3], 2), Some(1));
        assert_eq!(focus_after_close(&[0; 5], &ONE, 4), Some(3));
    }

    #[test]
    fn a_step_wraps_within_the_space() {
        let spaces = [1, 1, 2, 2, 2];
        assert_eq!(step_in_space(&spaces, 2, -1), 4);
        assert_eq!(step_in_space(&spaces, 4, 1), 2);
        assert_eq!(step_in_space(&spaces, 0, 1), 1);
        assert_eq!(step_in_space(&spaces, 1, 1), 0);
    }

    #[test]
    fn a_space_step_shows_its_last_shown_tab() {
        let spaces = [1, 1, 2, 2, 3];
        let stamps = [4, 6, 9, 2, 1];
        assert_eq!(step_space(&stamps, &spaces, 0, 1), Some(2));
        assert_eq!(step_space(&stamps, &spaces, 2, 1), Some(4));
        assert_eq!(step_space(&stamps, &spaces, 4, 1), Some(1));
        assert_eq!(step_space(&stamps, &spaces, 0, -1), Some(4));
        assert_eq!(step_space(&[1, 2], &[1, 1], 0, 1), None);
    }

    #[test]
    fn a_carried_tab_goes_round_the_spaces_and_a_new_one() {
        let spaces = [1, 1, 2];
        assert_eq!(carry_to(&spaces, 0, 1), Some(1));
        assert_eq!(carry_to(&spaces, 0, -1), None);
        assert_eq!(carry_to(&spaces, 0, 2), None);
        // Alone in its space, a tab has no new space to go to.
        assert_eq!(carry_to(&spaces, 2, 1), Some(0));
        assert_eq!(carry_to(&spaces, 2, -1), Some(0));
        assert_eq!(carry_to(&[1], 0, 1), Some(0));
    }

    #[test]
    fn a_carried_tab_makes_no_space_past_the_cap() {
        let mut spaces: Vec<usize> = (0..MAX_SPACES).collect();
        spaces.push(0);
        spaces.sort();
        assert_eq!(carry_to(&spaces, 0, -1), Some(MAX_SPACES - 1));
        assert_eq!(carry_to(&spaces, spaces.len() - 1, 1), Some(0));
    }

    #[test]
    fn the_limit_unloads_the_tab_used_longest_ago() {
        assert_eq!(cap_victim(&[5, 2, 7], &[true, true, false]), Some(1));
        assert_eq!(cap_victim(&[1, 8, 3], &[false, true, true]), Some(2));
        assert_eq!(cap_victim(&[0, 0, 4], &[true, true, false]), Some(0));
        assert_eq!(cap_victim(&[3], &[false]), None);
    }
}
