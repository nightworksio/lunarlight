use super::*;

/// The change of the lines `base` of the base into the lines `side` of the
/// side.
fn change(base: Range<usize>, side: Range<usize>) -> Change {
    Change { base, side }
}

#[test]
fn texts_that_are_the_same_differ_by_nothing_within_any_bound() {
    assert_eq!(changes(&[], &[], 0), Some(vec![]));
    assert_eq!(changes(&[1, 2, 3], &[1, 2, 3], 0), Some(vec![]));
}

#[test]
fn a_line_in_place_of_another_is_one_change_of_two_steps() {
    let replaced = vec![change(1..2, 1..2)];
    assert_eq!(changes(&[1, 2, 3], &[1, 4, 3], 2), Some(replaced.clone()));
    assert_eq!(changes(&[1, 2, 3], &[1, 4, 3], usize::MAX), Some(replaced));
    assert_eq!(changes(&[1, 2, 3], &[1, 4, 3], 1), None);
    assert_eq!(changes(&[1, 2, 3], &[1, 4, 3], 0), None);
}

#[test]
fn lines_put_in_and_left_out_are_where_they_are_in_each_text() {
    assert_eq!(changes(&[], &[7, 8], 2), Some(vec![change(0..0, 0..2)]));
    assert_eq!(changes(&[7, 8], &[], 2), Some(vec![change(0..2, 0..0)]));
    assert_eq!(changes(&[7, 8], &[], 1), None);
    assert_eq!(
        changes(&[1, 2], &[1, 2, 3], 1),
        Some(vec![change(2..2, 2..3)])
    );
    assert_eq!(
        changes(&[1, 2], &[0, 1, 2], 1),
        Some(vec![change(0..0, 0..1)])
    );
    assert_eq!(
        changes(&[1, 2, 3], &[1, 3], 1),
        Some(vec![change(1..2, 1..1)])
    );
    assert_eq!(
        changes(&[1, 2, 3], &[2, 3], 1),
        Some(vec![change(0..1, 0..0)])
    );
    assert_eq!(
        changes(&[1, 2, 3], &[1, 2], 1),
        Some(vec![change(2..3, 2..2)])
    );
}

#[test]
fn a_line_both_keep_parts_two_changes() {
    assert_eq!(
        changes(&[1, 2, 3, 4, 5], &[1, 9, 3, 8, 5], 4),
        Some(vec![change(1..2, 1..2), change(3..4, 3..4)])
    );
    assert_eq!(changes(&[1, 2, 3, 4, 5], &[1, 9, 3, 8, 5], 3), None);
    assert_eq!(
        changes(&[1, 2, 3, 4, 5], &[1, 9, 8, 5], 5),
        Some(vec![change(1..4, 1..3)])
    );
    assert_eq!(changes(&[1, 2, 3, 4, 5], &[1, 9, 8, 5], 4), None);
}

#[test]
fn the_lines_both_start_with_and_both_end_with_are_in_no_change() {
    // Of lines that repeat, the one left out or put in is the last.
    assert_eq!(changes(&[1, 1], &[1], 1), Some(vec![change(1..2, 1..1)]));
    assert_eq!(changes(&[1], &[1, 1], 1), Some(vec![change(1..1, 1..2)]));
    // The line both end with is the last of each, so the one like it
    // before it in the side is put in with the line before that.
    assert_eq!(
        changes(&[7, 1], &[8, 1, 1], 3),
        Some(vec![change(0..1, 0..2)])
    );
    assert_eq!(changes(&[7, 1], &[8, 1, 1], 2), None);
}

#[test]
fn lines_both_keep_between_two_changes_cost_no_step() {
    let apart = vec![change(0..1, 0..1), change(3..4, 3..4)];
    assert_eq!(changes(&[1, 2, 3, 4], &[5, 2, 3, 6], 4), Some(apart));
    assert_eq!(changes(&[1, 2, 3, 4], &[5, 2, 3, 6], 3), None);
}

/// The texts of Myers' paper, `ABCABBA` and `CBABAC`, differ by five
/// lines, and of the shortest lists it is the one the paper draws.
#[test]
fn of_several_shortest_lists_it_is_the_one_myers_draws() {
    let base = [1, 2, 3, 1, 2, 2, 1];
    let side = [3, 2, 1, 2, 1, 3];
    let drawn = vec![
        change(0..2, 0..0),
        change(3..3, 1..2),
        change(5..6, 4..4),
        change(7..7, 5..6),
    ];
    assert_eq!(changes(&base, &side, 5), Some(drawn));
    assert_eq!(changes(&base, &side, 4), None);
}

#[test]
fn a_step_comes_from_the_diagonal_that_is_further_along() {
    // The first diagonal of a row has none below it, and the last none
    // above it.
    assert_eq!(stepped(&[4], 0), (4, true));
    assert_eq!(stepped(&[4], 1), (5, false));
    // Between two, a line is put in only where the one above has passed
    // more lines of the base.
    assert_eq!(stepped(&[4, 5], 1), (5, true));
    assert_eq!(stepped(&[4, 4], 1), (5, false));
    assert_eq!(stepped(&[5, 4], 1), (6, false));
    // A row before the first has no diagonal, and the path starts at 0.
    assert_eq!(stepped(&[], 0), (0, true));
}

#[test]
fn the_lines_of_the_side_passed_are_told_by_the_diagonal() {
    assert_eq!(beside(3, 2, 0), 5);
    assert_eq!(beside(3, 2, 1), 3);
    assert_eq!(beside(3, 2, 2), 1);
    assert_eq!(beside(0, 1, 1), 0);
}

#[test]
fn steps_with_no_shared_line_between_them_are_one_change() {
    let put = |base, side| Edit {
        base,
        side,
        put: true,
    };
    let left_out = |base, side| Edit {
        base,
        side,
        put: false,
    };
    // Last to first: a line left out, then one put in where it was, and a
    // line put in two lines on.
    let edits = [put(3, 2), put(1, 0), left_out(0, 0)];
    assert_eq!(
        grouped(&edits, 10),
        vec![change(10..11, 10..11), change(13..13, 12..13)]
    );
    assert_eq!(grouped(&[], 10), vec![]);
}
