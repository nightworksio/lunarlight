//! The lines by which one text differs from another, as the shortest list
//! of lines left out and put in.
//!
//! This is Myers' algorithm, from "An O(ND) Difference Algorithm and Its
//! Variations": the texts are a grid, a line they share is a step along a
//! diagonal that costs nothing, and the list sought is the path from one
//! corner to the other with the fewest steps off a diagonal. It is found
//! by how far each diagonal is reached with no such step, with one, with
//! two, and so on, until the far corner is reached.
//!
//! A line is compared as a number, the same number for the same line, so a
//! step costs the same however long the lines are.

use std::ops::Range;

/// Lines of the base that a side has others in place of: `base` are left
/// out, and `side` are put in where they were. Either may be empty, never
/// both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    /// The lines of the base, counted from 0.
    pub(crate) base: Range<usize>,
    /// The lines of the side, counted from 0.
    pub(crate) side: Range<usize>,
}

/// Every run of lines by which `side` differs from `base`, first to last,
/// with at least one shared line between two of them, or `None` where the
/// shortest list of lines left out and put in is longer than `most`.
///
/// Of several shortest lists it is always the same one, so the same texts
/// differ by the same runs in every implementation.
pub(crate) fn changes(base: &[usize], side: &[usize], most: usize) -> Option<Vec<Change>> {
    // The lines both start with and both end with are in no change, and
    // leaving them out leaves the shortest list as long as it was.
    let start = shared(base.iter().zip(side));
    let base_rest = base.get(start..).unwrap_or_default();
    let side_rest = side.get(start..).unwrap_or_default();
    let end = shared(base_rest.iter().rev().zip(side_rest.iter().rev()));
    let base_middle = without_end(base_rest, end);
    let side_middle = without_end(side_rest, end);
    let rows = reached(base_middle, side_middle, most)?;
    let edits = edits(base_middle.len(), side_middle.len(), &rows);
    Some(grouped(&edits, start))
}

/// How many of `pairs` are of the same line, from the first on.
fn shared<'a>(pairs: impl Iterator<Item = (&'a usize, &'a usize)>) -> usize {
    pairs.take_while(|(base, side)| base == side).count()
}

/// `lines` without its last `end`.
fn without_end(lines: &[usize], end: usize) -> &[usize] {
    lines
        .get(..lines.len().saturating_sub(end))
        .unwrap_or_default()
}

/// How far each diagonal is reached, for each number of steps below the
/// number the far corner takes: row `d` holds, for each of its `d + 1`
/// diagonals, the lines of `base` passed on the path that gets furthest
/// along it with `d` steps. `None` where the far corner takes more than
/// `most`.
///
/// Diagonal `i` of row `d` is where `2 * i - d` more lines of `base` than
/// of `side` are passed, so the lines of `side` passed there are the lines
/// of `base`, plus `d`, less `2 * i`.
fn reached(base: &[usize], side: &[usize], most: usize) -> Option<Vec<Vec<usize>>> {
    let corner = |passed: usize, beside: usize| passed == base.len() && beside == side.len();
    let mut rows = Vec::new();
    let first = slid(base, side, 0, 0);
    if corner(first, first) {
        return Some(rows);
    }
    let mut before = vec![first];
    // No list is longer than every line of both, so the far corner is
    // reached within that many steps wherever `most` allows as many.
    let longest = base.len().saturating_add(side.len());
    for steps in 1..=longest.min(most) {
        let mut row = Vec::with_capacity(steps.saturating_add(1));
        let mut done = false;
        for diagonal in 0..=steps {
            let (from, _) = stepped(&before, diagonal);
            let passed = slid(base, side, from, beside(from, steps, diagonal));
            done = done || corner(passed, beside(passed, steps, diagonal));
            row.push(passed);
        }
        rows.push(std::mem::replace(&mut before, row));
        if done {
            return Some(rows);
        }
    }
    None
}

/// The lines of the side passed where `passed` lines of the base are, on
/// diagonal `diagonal` of the row of `steps` steps.
const fn beside(passed: usize, steps: usize, diagonal: usize) -> usize {
    passed
        .saturating_add(steps)
        .saturating_sub(diagonal.saturating_mul(2))
}

/// Where a path that has passed `passed` lines of `base` and `beside` of
/// `side` comes to along its diagonal: past every line the two share from
/// there on.
fn slid(base: &[usize], side: &[usize], passed: usize, beside: usize) -> usize {
    let ahead = base.get(passed..).unwrap_or_default();
    let other = side.get(beside..).unwrap_or_default();
    passed.saturating_add(shared(ahead.iter().zip(other)))
}

/// Where diagonal `diagonal` of a row starts, from the row `before` it,
/// and whether it comes there by a line put in rather than one left out.
///
/// It comes from the diagonal on either side of it: from the one above by
/// a line put in, where that one has passed more lines of the base, and
/// otherwise from the one below by a line left out, which passes one more.
fn stepped(before: &[usize], diagonal: usize) -> (usize, bool) {
    let below = diagonal
        .checked_sub(1)
        .and_then(|below| before.get(below))
        .copied();
    match (below, before.get(diagonal).copied()) {
        (Some(below), Some(above)) if below < above => (above, true),
        (Some(below), _) => (below.saturating_add(1), false),
        (None, above) => (above.unwrap_or_default(), true),
    }
}

/// One step off a diagonal: a line of the base left out, or a line of the
/// side put in, by how many lines of each are passed before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edit {
    base: usize,
    side: usize,
    put: bool,
}

/// The steps of the path `rows` found to the far corner, where `base` and
/// `side` lines are passed, last to first: the path is walked back from
/// the corner, each row saying where the step into it came from.
fn edits(base: usize, side: usize, rows: &[Vec<usize>]) -> Vec<Edit> {
    let (mut passed, mut beside_it) = (base, side);
    let mut edits = Vec::with_capacity(rows.len());
    for (row, before) in rows.iter().enumerate().rev() {
        let steps = row.saturating_add(1);
        let diagonal = passed.saturating_add(steps).saturating_sub(beside_it) / 2;
        let (from, put) = stepped(before, diagonal);
        let from_beside = beside(from, steps, diagonal);
        // The step ends at `from`: one put in passes a line of the side
        // to get there, and one left out a line of the base.
        (passed, beside_it) = if put {
            (from, from_beside.saturating_sub(1))
        } else {
            (from.saturating_sub(1), from_beside)
        };
        edits.push(Edit {
            base: passed,
            side: beside_it,
            put,
        });
    }
    edits
}

/// `edits`, which are last to first, as changes first to last, each `start`
/// lines further on: steps with no shared line between them are one
/// change.
///
/// A path passes as many lines of the side as of the base between two
/// steps, the lines the two share. So a step starts where the one before it
/// ended in the side wherever it does in the base, and the base alone tells
/// whether a shared line is between them.
fn grouped(edits: &[Edit], start: usize) -> Vec<Change> {
    let mut changes: Vec<Change> = Vec::new();
    for edit in edits.iter().rev() {
        let base = edit.base.saturating_add(start);
        let side = edit.side.saturating_add(start);
        let base_end = base.saturating_add(usize::from(!edit.put));
        let side_end = side.saturating_add(usize::from(edit.put));
        match changes.last_mut() {
            Some(last) if last.base.end == base => {
                last.base.end = base_end;
                last.side.end = side_end;
            }
            _ => changes.push(Change {
                base: base..base_end,
                side: side..side_end,
            }),
        }
    }
    changes
}

#[cfg(test)]
mod tests;
