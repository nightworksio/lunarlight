//! A text whose syntax is not known, read leniently: what any syntax reads
//! in it as a placeholder, and its tags, and never a refusal.

use super::scan::{after, byte, char_end, run, slice};
use super::{MOST_BYTES, Placeholder, Style};
use crate::{MarkupKind, Span};

/// The most refusals [`lenient`](super::lenient) takes from one syntax
/// before it reads no more of the text in it. Each costs a reading of what
/// is before it and what is after it, so the bound keeps the work in
/// proportion to the text; a text a syntax refuses this often is written
/// in another.
pub const MOST_REFUSALS: usize = 16;

/// What a lenient reading finds in a text: a placeholder of a syntax, or a
/// tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Mark {
    /// A placeholder, as the first syntax of [`Style::ALL`] that reads one
    /// at its span reads it.
    Placeholder {
        /// The syntax that reads it.
        style: Style,
        /// The placeholder, as that syntax reads it.
        placeholder: Placeholder,
    },
    /// A tag of HTML or XML, or one of i18next's numbered `<1>`.
    Tag(Tag),
}

impl Mark {
    /// The bytes it is written in.
    #[must_use]
    pub const fn span(&self) -> &Span {
        match self {
            Self::Placeholder { placeholder, .. } => &placeholder.span,
            Self::Tag(tag) => &tag.span,
        }
    }
}

/// A tag of a text: `<b>`, `<a href="…">`, `</b>`, `<br/>` and i18next's
/// `<1>`, `</1>` and `<1/>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag {
    /// The bytes it is written in, its `<` and `>` among them.
    pub span: Span,
    /// Its name, as it is written: `b` of both `<b>` and `</b>`.
    pub name: String,
    /// Whether it opens, closes or stands alone, as MF2's markup does.
    pub kind: MarkupKind,
}

/// The marks of `text`, as [`lenient`](super::lenient) says.
pub(super) fn read(text: &str) -> Vec<Mark> {
    let text = text
        .get(..text.floor_char_boundary(MOST_BYTES))
        .unwrap_or_default();
    let mut marks = Vec::new();
    for style in Style::ALL {
        let found = leniently(style, text).into_iter();
        marks.extend(found.map(|placeholder| Mark::Placeholder { style, placeholder }));
    }
    marks.extend(tags(text).into_iter().map(Mark::Tag));
    settled(marks)
}

/// The placeholders `style` reads in `text`, past its refusals: where it
/// refuses, it reads what is before the place it refuses at, and then the
/// text from the character after that place on, as if the text started
/// there, until it has refused [`MOST_REFUSALS`] times. Each part it reads
/// is shorter than the one it refused.
fn leniently(style: Style, text: &str) -> Vec<Placeholder> {
    let mut found = Vec::new();
    let mut refusals = 0_usize;
    // What is still to be read, the first part on top, so that the
    // placeholders are found in the order of the text.
    let mut parts: Vec<Span> = Vec::new();
    parts.push(0..text.len());
    while let Some(part) = parts.pop() {
        let read = style.find(slice(text, part.clone()));
        match read {
            Ok(placeholders) => {
                found.extend(
                    placeholders
                        .into_iter()
                        .map(|placeholder| moved(placeholder, part.start)),
                );
            }
            Err(error) if refusals < MOST_REFUSALS => {
                refusals = after(refusals, 1);
                let read = slice(text, part.clone());
                // ICU's and MF2's readers refuse what the text does not
                // close at its end, so the last brace, which opened it, is
                // taken as the place.
                let at = match error.span().start {
                    at if at < read.len() => at,
                    _ => match read.rfind('{') {
                        Some(brace) => brace,
                        None => continue,
                    },
                };
                // Either part may be empty, which is read as nothing.
                let past = char_end(read, at);
                parts.push(after(part.start, past)..part.end);
                parts.push(part.start..after(part.start, at));
            }
            Err(_) => {}
        }
    }
    found
}

/// `placeholder`, read in a part of the text that starts at `offset`, with
/// its span in the whole text.
fn moved(mut placeholder: Placeholder, offset: usize) -> Placeholder {
    placeholder.span = after(offset, placeholder.span.start)..after(offset, placeholder.span.end);
    placeholder
}

/// `marks` without those that overlap another: the one that starts first
/// stands, the longest of those that start together, and of those of one
/// span the first found.
fn settled(mut marks: Vec<Mark>) -> Vec<Mark> {
    // A sort that keeps the order of what is equal keeps the first found.
    marks.sort_by_key(|mark| (mark.span().start, std::cmp::Reverse(mark.span().end)));
    let mut end = 0;
    marks.retain(|mark| {
        let apart = mark.span().start >= end;
        if apart {
            end = mark.span().end;
        }
        apart
    });
    marks
}

/// The tags of `text`. A tag ends at the first `>` after its name, and
/// holds no `<`, so that each byte is looked at once or twice.
fn tags(text: &str) -> Vec<Tag> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(offset) = slice(text, at..text.len()).find('<') {
        let start = after(at, offset);
        match tag(text, start) {
            Some(tag) => {
                at = tag.span.end;
                found.push(tag);
            }
            None => at = after(start, 1),
        }
    }
    found
}

/// The tag whose `<` is at `start`, where one is. Its name is a letter and
/// then letters, digits, `-`, `_`, `.` and `:`, or digits alone, as
/// i18next numbers the elements of a translation; after a name of letters
/// space may stand, and attributes after it.
fn tag(text: &str, start: usize) -> Option<Tag> {
    let closes = byte(text, after(start, 1)) == Some(b'/');
    let name_start = after(start, after(1, usize::from(closes)));
    let first = byte(text, name_start)?;
    let numbered = first.is_ascii_digit();
    let name_end = if numbered {
        run(text, name_start, |next| next.is_ascii_digit())
    } else if first.is_ascii_alphabetic() {
        run(text, name_start, |next| {
            next.is_ascii_alphanumeric() || matches!(next, b'-' | b'_' | b'.' | b':')
        })
    } else {
        return None;
    };
    let rest = slice(text, name_end..text.len());
    let close = rest.find(['<', '>'])?;
    if byte(rest, close) != Some(b'>') {
        return None;
    }
    let inside = slice(rest, 0..close);
    let alone = inside.trim_end().ends_with('/');
    let spaced = inside.starts_with([' ', '\t', '\n', '\r']);
    let kind = match (closes, alone) {
        (true, _) if inside.trim().is_empty() => MarkupKind::Close,
        (false, true) if inside == "/" || (spaced && !numbered) => MarkupKind::Standalone,
        (false, false) if inside.is_empty() || (spaced && !numbered) => MarkupKind::Open,
        _ => return None,
    };
    Some(Tag {
        span: start..after(name_end, after(close, 1)),
        name: slice(text, name_start..name_end).to_owned(),
        kind,
    })
}

#[cfg(test)]
mod tests;
