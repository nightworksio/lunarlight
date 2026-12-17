//! Looking along a line, in time that grows with the line and no faster.
//!
//! A line is untrusted input, and a rule that looks ahead from every place it
//! could start reads a line of nothing but such places once for each of them.
//! So whatever reads keys keeps to this:
//!
//! - a look **back** ends at the separator before it, so no two overlap;
//! - a look **ahead** that may answer "no value" ends where another start
//!   cannot be, or after [`LOOK`] bytes;
//! - what is longer than that **is** a value. It is read to its end and
//!   removed, and nothing starts within it again.
//!
//! Every look goes through [`run`], [`back`], [`window`], [`quoted`] or
//! [`balanced`], which is what lets a test count them.

use std::ops::Range;

/// The furthest a look may go and still find no value. No word, placeholder or
/// note about a value is as long.
pub(crate) const LOOK: usize = 128;

/// Whether `byte` is space within a line: a space or a tab. A line's end is
/// not, since every rule here reads one line.
pub(crate) fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// Counts what is looked at, in this crate's own tests.
pub(crate) fn looked(bytes: usize) {
    #[cfg(test)]
    crate::testing::LOOKED
        .with(|looked| looked.set(looked.get().saturating_add(bytes).saturating_add(1)));
    #[cfg(not(test))]
    let _ = bytes;
}

/// How many bytes at the start of `text` are `like` that.
pub(crate) fn run(text: &[u8], like: impl Fn(u8) -> bool) -> usize {
    let length = text
        .iter()
        .position(|byte| !like(*byte))
        .unwrap_or(text.len());
    looked(length);
    length
}

/// Where the bytes at the end of `text` that are `like` that begin.
pub(crate) fn back(text: &[u8], like: impl Fn(u8) -> bool) -> usize {
    let start = text
        .iter()
        .rposition(|byte| !like(*byte))
        .map_or(0, |last| last.saturating_add(1));
    looked(text.len().saturating_sub(start));
    start
}

/// As much of the start of `text` as a pattern may look at.
pub(crate) fn window(text: &[u8]) -> &[u8] {
    let window = text.get(..LOOK).unwrap_or(text);
    looked(window.len());
    window
}

/// What is between the quotes `text` begins with, or after the first where no
/// other follows.
///
/// In JSON within a string every quote has backslashes before it, and one that
/// is part of a value has more, at any depth. So the first quote says what the
/// others are measured by.
pub(crate) fn quoted(text: &[u8]) -> Option<Range<usize>> {
    let level = run(text, |byte| byte == b'\\');
    let quote = *text
        .get(level)
        .filter(|byte| matches!(byte, b'"' | b'\''))?;
    let start = level.saturating_add(1);
    let mut escapes = 0_usize;
    let mut end = text.len();
    for (at, byte) in text.iter().enumerate().skip(start) {
        if *byte == b'\\' {
            escapes = escapes.saturating_add(1);
        } else if *byte == quote && closes(escapes, level) {
            end = at.saturating_sub(escapes.min(level));
            break;
        } else {
            escapes = 0;
        }
    }
    let content = start..end;
    looked(content.len());
    (!content.is_empty()).then_some(content)
}

/// Whether a quote with `escapes` before it is one of those that stand around a
/// value at `level`, or around the string that value is written in.
fn closes(escapes: usize, level: usize) -> bool {
    escapes
        .checked_sub(level)
        .is_none_or(|more| more.checked_rem(level.saturating_add(1).saturating_mul(2)) == Some(0))
}

/// Where the list or the object `text` begins with ends, or all of `text` where
/// it does not, and whether its bracket closes it there. Where the string it
/// is written in ends first, or `text` does, it does not.
///
/// One look at each byte and two numbers to remember, so how deep it goes costs
/// nothing. A bracket in a string does not count.
///
/// `level` is how many escapes the quotes of the strings in it have, as the
/// quote of its key says. Where nothing says, the first quote does, but a
/// list that does not close before the string around it does has none, and
/// the quote that ends that string would be taken for one.
pub(crate) fn balanced(text: &[u8], mut level: Option<usize>) -> (usize, bool) {
    let mut depth = 0_usize;
    let mut escapes = 0_usize;
    let mut within = None;
    let mut end = text.len();
    let mut closed = false;
    for (at, byte) in text.iter().enumerate() {
        match byte {
            b'\\' => {
                escapes = escapes.saturating_add(1);
                continue;
            }
            b'"' | b'\'' if within.is_none_or(|quote| quote == byte) => {
                let level = *level.get_or_insert(escapes);
                if *byte == b'"' && escapes < level {
                    // The string that all of this is in ends here.
                    end = at.saturating_sub(escapes);
                    break;
                }
                if closes(escapes, level) && escapes >= level {
                    within = within.is_none().then_some(byte);
                }
            }
            b'[' | b'{' if within.is_none() => depth = depth.saturating_add(1),
            b']' | b'}' if within.is_none() => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = at.saturating_add(1);
                    closed = true;
                    break;
                }
            }
            _ => {}
        }
        escapes = 0;
    }
    looked(end);
    (end, closed)
}

#[cfg(test)]
mod tests;
