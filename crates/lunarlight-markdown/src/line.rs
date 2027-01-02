//! What a line of Markdown starts with, read without the parser: the
//! markers that may open a container, and an underline that underlines
//! nothing, which the parser stops the process on.
//!
//! The guards of [`parse`](crate::parse) read lines with these before the
//! parser runs, and the HTML reader reads the Markdown it writes with them,
//! so neither needs the parser to read a line.

mod underline;

pub(crate) use underline::underline;

/// Whether `text` has an underline that may underline nothing before text
/// with an underline of its own, read with no footnotes, which is when the
/// most lines may be one: a text that [`parse`](crate::parse) refuses as
/// [`Kind::LooseUnderline`](crate::Kind::LooseUnderline) whatever the
/// parser reads it as.
#[cfg(feature = "html")]
pub(crate) fn loose(text: &str) -> bool {
    underline(text, false).is_err()
}

/// What may start a line before its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A space or a tab.
    Space,
    /// The `>` of a block quote.
    Quote,
    /// The marker of a list item.
    Item,
    /// `[^label]:`, which opens a footnote's definition.
    Note,
}

/// The marker or the space at the start of `rest`, if it is either: how
/// many bytes it is, and what it is. A footnote's definition is one only
/// where `notes` says the parser reads them.
pub(crate) fn opener(rest: &[u8], notes: bool) -> Option<(usize, Mark)> {
    // A list marker is followed by a space, a tab or the line's end.
    let spaced = |at: usize| rest.get(at).is_none_or(u8::is_ascii_whitespace);
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let (length, mark) = match rest.first()? {
        b' ' | b'\t' => (1, Mark::Space),
        b'>' => (1, Mark::Quote),
        b'-' | b'*' | b'+' if spaced(1) => (1, Mark::Item),
        b'0'..=b'9'
            if digits <= 9
                && matches!(rest.get(digits), Some(b'.' | b')'))
                && spaced(digits.saturating_add(1)) =>
        {
            (digits.saturating_add(1), Mark::Item)
        }
        b'[' if notes && rest.get(1) == Some(&b'^') => (note(rest)?.saturating_add(2), Mark::Note),
        _ => return None,
    };
    Some((length, mark))
}

/// Where the label of `[^label]:` at the start of `rest` ends: at the
/// first `]` that no backslash escapes, where a `:` follows it. The mark
/// runs on past the `]:`, so it is never empty and a reader that steps
/// over it always moves.
///
/// The parser asks more of a label, that it holds no space for one. What
/// it takes as one is taken as one here, which is what the guards need: a
/// line may be read as opening more than it does, and never less.
fn note(rest: &[u8]) -> Option<usize> {
    let mut escaped = false;
    for (at, byte) in rest.iter().enumerate().skip(2) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b']' => return (rest.get(at.saturating_add(1)) == Some(&b':')).then_some(at),
            _ => {}
        }
    }
    None
}

/// The longest label the parser reads, a link's or a footnote's, in bytes.
pub(crate) const MOST_LABEL_BYTES: usize = 999;

/// Whether the parser reads `label` as a footnote's: one byte or more, at
/// most [`MOST_LABEL_BYTES`], and no space, tab or `[` but one a backslash keeps.
pub(crate) fn label(label: &[u8]) -> bool {
    let mut at = 0_usize;
    while let Some(&byte) = label.get(at) {
        match byte {
            b' ' | b'\t' | b'[' => return false,
            b'\\' if matches!(label.get(at.saturating_add(1)), Some(b'[' | b'\\' | b']')) => {
                at = at.saturating_add(2);
            }
            _ => at = at.saturating_add(1),
        }
    }
    (1..=MOST_LABEL_BYTES).contains(&label.len())
}

/// A line's text, without its indent and its `>`s and without the spaces and
/// tabs it ends in.
pub(crate) fn body(content: &str) -> &str {
    content
        .trim_start_matches([' ', '\t', '>'])
        .trim_end_matches([' ', '\t'])
}

/// Whether `written` is nothing but `=` or nothing but `-`, and at least
/// one: what a heading's underline is, between its indent and the spaces
/// it ends in.
pub(crate) fn ruled(written: &str) -> bool {
    ["=", "-"]
        .into_iter()
        .any(|mark| !written.is_empty() && written.trim_start_matches(mark).is_empty())
}

/// Whether a line, or what is left of one, holds nothing but spaces and
/// tabs.
#[cfg(feature = "parse")]
pub(crate) fn blank(line: impl AsRef<[u8]>) -> bool {
    line.as_ref()
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'))
}

/// Whether `rest`, what a line holds after its indent and its markers,
/// opens an ATX heading: one to six `#`, then a space, a tab or the line's
/// end.
#[cfg(feature = "parse")]
pub(crate) fn atx(rest: &[u8]) -> bool {
    let hashes = rest.iter().take_while(|byte| **byte == b'#').count();
    (1..=6).contains(&hashes) && matches!(rest.get(hashes), None | Some(b' ' | b'\t'))
}

/// Where the closing `#`s of an ATX heading `written` are, if it has
/// them: the `#`s it ends in, before any spaces and tabs, after a space or
/// a tab, with more of the heading than its indent before them. A `#` a
/// backslash keeps, or one with no space before it, is the heading's text.
#[cfg(feature = "parse")]
pub(crate) fn closing(written: &str) -> Option<std::ops::Range<usize>> {
    let trimmed = written.trim_end_matches([' ', '\t']);
    let before = trimmed.trim_end_matches('#');
    let opened = !before.trim_start_matches([' ', '\t']).is_empty();
    // `trimmed` ends in neither, so `before` ends in one only where it
    // is shorter, by the `#`s.
    (before.ends_with([' ', '\t']) && opened).then_some(before.len()..trimmed.len())
}

/// Whether `rest`, what a line holds after its indent and its markers, is
/// a thematic break: three or more of one of `*`, `-` and `_`, with
/// nothing but spaces and tabs beside them.
#[cfg(feature = "parse")]
pub(crate) fn thematic(rest: &[u8]) -> bool {
    let Some(&mark) = rest
        .first()
        .filter(|byte| matches!(byte, b'*' | b'-' | b'_'))
    else {
        return false;
    };
    let marks = rest.iter().fold(0_usize, |marks, byte| {
        marks.saturating_add(usize::from(*byte == mark))
    });
    marks >= 3
        && rest
            .iter()
            .all(|byte| *byte == mark || matches!(byte, b' ' | b'\t'))
}

#[cfg(test)]
mod tests;
