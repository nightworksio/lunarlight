//! What is begun and not written whole, which leaves the parser reading
//! from the wrong place.
//!
//! In MDX, an attribute's value that ends where a character reference could
//! go on. The parser reads the references in a value between quotes once it
//! has found the tag. Where a value ends in an `&` with a name or a number
//! after it and no `;`, as in `<a b="?c&d">`, it looks for the `;` past the
//! value's end, and stops the process. In text it reads the same as it is
//! written. Which quotes are a tag's is the parser's to say, so a value is
//! one here wherever a quote after a `=` opens it, in code as well.
//!
//! Without MDX, a `CDATA` section whose opening mark breaks off, as in
//! `<![CDA`. The parser keeps how much of the mark it read, and reads the
//! next character reference from as many bytes before its start, which may
//! be within a character: it then stops the process. In a code span or a
//! code block nothing is kept, but what is in one is the parser's to say
//! too. A backslash before the mark makes it none.

use markdown::Constructs;

use crate::links::escaped;
use crate::{Error, Kind};

/// What a `CDATA` section opens with after its `<![`.
const SECTION: &str = "CDATA[";

/// Refuses a text with either, as [`Kind::Unfinished`], where `constructs`
/// has the parser read it.
pub(super) fn unfinished(text: &str, constructs: &Constructs) -> Result<(), Error> {
    let found = if constructs.html_text {
        section(text)
    } else if constructs.mdx_jsx_flow || constructs.mdx_jsx_text {
        value(text, '"').or_else(|| value(text, '\''))
    } else {
        None
    };
    match found {
        Some(at) => Err(Error::new(Kind::Unfinished, text, at)),
        None => Ok(()),
    }
}

/// Where the first `<![` of `text` is that some of [`SECTION`] follows, and
/// not all of it, if one is.
fn section(text: &str) -> Option<usize> {
    let begun = |(at, mark): (usize, &str)| {
        let rest = text.as_bytes().get(at.saturating_add(mark.len())..)?;
        let read = SECTION
            .bytes()
            .zip(rest)
            .take_while(|(one, other)| one == *other);
        let partly = (1..SECTION.len()).contains(&read.count());
        (partly && !escaped(text.as_bytes(), at)).then_some(at)
    };
    text.match_indices("<![").find_map(begun)
}

/// Where the first reference with no `;` is that ends what may be an
/// attribute's value between two of `quote`, if one does.
///
/// What is between two quotes is looked at once.
fn value(text: &str, quote: char) -> Option<usize> {
    let mut opened = false;
    let mut from = 0;
    for (at, mark) in text.match_indices(quote) {
        let within = text.get(from..at).unwrap_or_default();
        if let (true, Some(length)) = (opened, open(within)) {
            return Some(at.saturating_sub(length));
        }
        opened = assigned(within);
        from = at.saturating_add(mark.len());
    }
    None
}

/// How long the reference with no `;` is that `value` ends in, its `&`
/// counted, if it ends in one: letters and digits after an `&` or an `&#`.
fn open(value: &str) -> Option<usize> {
    let before = value.trim_end_matches(|last: char| last.is_ascii_alphanumeric());
    let named = value.len() > before.len();
    let marked = before.strip_suffix('#').unwrap_or(before);
    let start = marked.strip_suffix('&').filter(|_| named)?;
    Some(value.len().saturating_sub(start.len()))
}

/// Whether `before`, what is before a quote, ends in a `=`, with nothing
/// after it but what may stand between the two: space, and the marks of the
/// block quotes a line after it is in.
fn assigned(before: &str) -> bool {
    let blank = |last: char| last.is_whitespace() || matches!(last, '>' | '\u{FEFF}');
    before.trim_end_matches(blank).ends_with('=')
}

#[cfg(test)]
mod tests;
