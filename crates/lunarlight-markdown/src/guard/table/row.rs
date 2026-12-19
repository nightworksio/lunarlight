//! The two rows that open a table: its header and its delimiter row, read
//! as the parser reads them, for how many cells each has.
//!
//! A line is a table's header only where the line after it is a delimiter
//! row with as many cells. Neither reading here asks how far a row is
//! indented, which the parser does, so a row may be taken here that the
//! parser would not take, and none the parser takes is missed.

/// How many cells `row` has as a table's header, if it can be one.
///
/// A `|` divides cells, one at the start or the end opens or closes none,
/// and a backslash keeps a `|` or a backslash after it within its cell.
/// A row of one `|` alone, or of nothing, is no header.
pub(super) fn header(row: &[u8]) -> Option<usize> {
    let mut at = spaces(row, 0);
    // Whether a cell may start at the next thing in the row.
    let mut open = row.get(at) != Some(&b'|');
    // How many things the row holds, a `|` or a run of text each, with
    // one more for a first cell that no `|` opens.
    let mut things = usize::from(open);
    let mut cells = 0_usize;
    while let Some(&byte) = row.get(at) {
        if matches!(byte, b' ' | b'\t') {
            at = at.saturating_add(1);
            continue;
        }
        things = things.saturating_add(1);
        if open {
            cells = cells.saturating_add(1);
            open = false;
        }
        if byte == b'|' {
            open = true;
            at = at.saturating_add(1);
        } else {
            at = text(row, at);
        }
    }
    (things > 1).then_some(cells)
}

/// Where the run of a cell's text that starts at `at` ends: at a space, a
/// tab or a `|` that no backslash keeps.
fn text(row: &[u8], mut at: usize) -> usize {
    while let Some(&byte) = row.get(at) {
        match byte {
            b' ' | b'\t' | b'|' => break,
            b'\\' if matches!(row.get(at.saturating_add(1)), Some(b'\\' | b'|')) => {
                at = at.saturating_add(2);
            }
            _ => at = at.saturating_add(1),
        }
    }
    at
}

/// How many cells `row` has as a table's delimiter row, if it is one.
///
/// Each cell is one or more `-`, with a `:` before them, after them or
/// both, and a `|` divides one from the next, at the row's start and end
/// too. A row with no `:` and no `|` is a thematic break or an underline
/// instead, so it is none.
pub(super) fn delimiter(row: &[u8]) -> Option<usize> {
    let mut at = spaces(row, 0);
    // Whether a `:` or a `|` was seen.
    let mut marked = false;
    let mut cells = 0_usize;
    if row.get(at) == Some(&b'|') {
        marked = true;
        at = spaces(row, at.saturating_add(1));
    } else if !matches!(row.get(at), Some(b'-' | b':')) {
        return None;
    }
    loop {
        // At a cell's value, or at the row's end after a `|`.
        if let Some(&byte) = row.get(at) {
            if byte == b':' {
                marked = true;
                at = at.saturating_add(1);
            }
            if row.get(at) != Some(&b'-') {
                return None;
            }
            cells = cells.saturating_add(1);
            while row.get(at) == Some(&b'-') {
                at = at.saturating_add(1);
            }
            if row.get(at) == Some(&b':') {
                marked = true;
                at = at.saturating_add(1);
            }
            at = spaces(row, at);
        }
        match row.get(at) {
            None => return marked.then_some(cells),
            Some(b'|') => {
                marked = true;
                at = spaces(row, at.saturating_add(1));
            }
            Some(_) => return None,
        }
    }
}

/// Where the spaces and tabs from `at` end.
fn spaces(row: &[u8], mut at: usize) -> usize {
    while matches!(row.get(at), Some(b' ' | b'\t')) {
        at = at.saturating_add(1);
    }
    at
}
