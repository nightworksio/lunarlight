//! The rows that were walked over with Shift, by their places.

use std::ops::Range;

/// The rows a person walked over with Shift and that stay chosen, by their
/// places, which hold until the rows change.
///
/// A walk from one end of a list to the other is two numbers here, where its
/// keys may be a million. No two walks touch: one that comes to another is
/// one with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Walks(Vec<Range<usize>>);

impl Walks {
    /// Adds the rows `walk`.
    pub(super) fn add(&mut self, walk: Range<usize>) {
        let mut whole = walk;
        self.0.retain(|other| {
            let apart = other.end < whole.start || whole.end < other.start;
            if !apart {
                whole = whole.start.min(other.start)..whole.end.max(other.end);
            }
            apart
        });
        self.0.push(whole);
    }

    /// Whether the row at `at` was walked over.
    pub(super) fn has(&self, at: usize) -> bool {
        self.0.iter().any(|walk| walk.contains(&at))
    }

    /// Every walk, none of which is held from here on.
    pub(super) fn take(&mut self) -> Vec<Range<usize>> {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{List, Role, Step};

    #[test]
    fn walks_that_touch_are_one() {
        let of = |walks: &[Range<usize>]| {
            let mut all = Walks::default();
            for walk in walks {
                all.add(walk.clone());
            }
            all.take()
        };
        assert_eq!(of(&[0..2, 3..5]), [0..2, 3..5]);
        assert_eq!(of(&[3..5, 0..2]), [3..5, 0..2]);
        assert_eq!(of(&[0..2, 2..5]), [Range { start: 0, end: 5 }]);
        assert_eq!(of(&[2..5, 0..2]), [Range { start: 0, end: 5 }]);
        assert_eq!(of(&[0..9, 2..5]), [Range { start: 0, end: 9 }]);
        assert_eq!(of(&[2..5, 0..9]), [Range { start: 0, end: 9 }]);
        assert_eq!(of(&[0..2, 8..9, 4..6, 1..5]), [8..9, 0..6]);
    }

    #[test]
    fn a_row_at_either_end_of_a_walk_is_in_it() {
        let mut walks = Walks::default();
        walks.add(2..4);
        let has = [1, 2, 3, 4].map(|at| walks.has(at));
        assert_eq!(has, [false, true, true, false]);
        assert_eq!(walks.take().len(), 1);
        assert!(!walks.has(2));
    }

    /// The next step after a walk over every row copies no key, and the rows
    /// are kept by their keys only as they change.
    #[test]
    fn a_walk_is_held_by_its_places_until_the_rows_change() {
        let keys = |text: &str| text.chars().map(String::from).collect::<Vec<_>>();
        let mut list = List::new("l", Role::Listbox, keys("abcd"), 10)
            .unwrap()
            .several();
        list.go("a");
        list.step_choosing(Step::Last, 25);
        list.step(Step::First, 25);
        assert_eq!(list.walks, Walks(vec![Range { start: 0, end: 4 }]));
        assert!(list.chosen.is_empty());
        list.change(keys("dca"), 0).unwrap();
        assert_eq!(list.walks, Walks::default());
        assert_eq!(list.chosen.len(), 4);
        assert_eq!(list.chosen(), ["d", "c", "a"]);
    }
}
