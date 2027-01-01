//! Where a scalar, a line and the indentation of one start and end in a text.

use lunarlight_lines::{Ends, first_end};
use saphyr_parser::ScalarStyle;

use crate::read::own;

/// Whether the event of a collection from `start` to `end` opens one in
/// brackets. Such an event goes on past its bracket, and past the white
/// space and the comment after it. A block collection's is empty, or ends
/// at its first entry after an anchor, which may start with a bracket of
/// its own, as the item of `- [a]` does.
pub(super) fn opens_flow(text: &str, start: usize, end: usize) -> bool {
    let at = own(text, start);
    end > at
        && text
            .get(at..)
            .is_some_and(|rest| rest.starts_with(['[', '{']))
}

/// Where the scalar of `style` whose event is from `start` to `end` ends
/// itself: a block with its last line that holds anything, and a quoted one
/// past its closing quote, where the parser's goes on over the comment after
/// it.
pub(super) fn scalar_end(text: &str, start: usize, end: usize, style: ScalarStyle) -> usize {
    match style {
        ScalarStyle::Literal | ScalarStyle::Folded => trimmed(text, end),
        ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => {
            closing(text, start).unwrap_or(end)
        }
        ScalarStyle::Plain => end,
    }
}

/// Where the quoted scalar whose properties start at byte `start` ends:
/// past its closing quote. A `'` is written twice inside single quotes, and
/// `\` escapes the character after it inside double quotes.
pub(super) fn closing(text: &str, start: usize) -> Option<usize> {
    let at = own(text, start);
    let own = text.get(at..)?;
    let quote = own.chars().next()?;
    let mut characters = own.char_indices().skip(1);
    while let Some((offset, character)) = characters.next() {
        match (quote, character) {
            ('\'', '\'') if own.get(offset.saturating_add(1)..)?.starts_with('\'') => {
                characters.next();
            }
            ('"', '\\') => {
                characters.next();
            }
            (_, closing) if closing == quote => {
                return Some(at.saturating_add(offset).saturating_add(1));
            }
            _ => {}
        }
    }
    None
}

/// The column of byte `at`: how many bytes stand before it on its line,
/// past a byte order mark that starts the line, which is no part of it to
/// the parser.
pub(super) fn column(text: &str, at: usize) -> usize {
    let own = text.get(line_start(text, at)..at).unwrap_or_default();
    own.trim_start_matches('\u{feff}').len()
}

/// Where the line that byte `at` is on starts.
pub(super) fn line_start(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or_default();
    before
        .rfind(['\n', '\r'])
        .map_or(0, |at| at.saturating_add(1))
}

/// Where the line that byte `at` is on ends: at its line end, or at the end
/// of the text.
pub(super) fn line_stop(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    at.saturating_add(rest.find(['\n', '\r']).unwrap_or(rest.len()))
}

/// The column of the `-` that the line of byte `start` holds just before
/// it, past white space alone: that of the item a scalar at `start` is.
pub(super) fn dash(text: &str, start: usize) -> Option<usize> {
    let before = text.get(..start)?.trim_end_matches([' ', '\t']);
    before
        .ends_with('-')
        .then(|| column(text, before.len().saturating_sub(1)))
}

/// `end` moved back over the white space and the line breaks before it.
pub(super) fn trimmed(text: &str, end: usize) -> usize {
    let before = text.get(..end).unwrap_or_default();
    before.trim_end_matches([' ', '\t', '\n', '\r']).len()
}

/// A scalar's `end` moved back over the indentation of its line, where
/// something is written after it on that line: to the start of the line.
///
/// Spaces before a scalar's end are always the indentation of a line: a
/// block scalar's span runs on past its last character, over line breaks and
/// onto the next line's indentation, which is spaces alone, and a value
/// written as nothing stands where the next thing is written, which the
/// walker tells from a line of the value's own mapping before it asks.
/// Every other scalar ends on a character of its own, and stays where it is.
pub(super) fn unindented(text: &str, end: usize) -> usize {
    let written = text
        .get(end..)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|next| !matches!(next, ' ' | '\t' | '\n' | '\r'));
    if written {
        text.get(..end)
            .unwrap_or_default()
            .trim_end_matches(' ')
            .len()
    } else {
        end
    }
}

/// The line end of the text's first line, or `\n` for a text of one line.
pub(super) fn line_end(text: &str) -> &'static str {
    // YAML reads a lone `\r` as a line break, so it is one a text may be
    // written with.
    first_end(text, Ends::All).unwrap_or_default().text()
}

/// Where the line `end` is on ends, past its line end, or `end` itself
/// where a line starts there.
pub(super) fn after_line(text: &str, end: usize) -> usize {
    let before = text.get(..end).unwrap_or_default();
    if end == 0 || before.ends_with(['\n', '\r']) {
        return end;
    }
    let rest = text.get(end..).unwrap_or_default();
    match rest.find(['\n', '\r']) {
        Some(at) if rest.get(at..).is_some_and(|rest| rest.starts_with("\r\n")) => {
            end.saturating_add(at).saturating_add(2)
        }
        Some(at) => end.saturating_add(at).saturating_add(1),
        None => text.len(),
    }
}
