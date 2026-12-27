//! The addresses a stylesheet names, read as CSS says (CSS Syntax Level 3),
//! and written anew.
//!
//! An address stands in quotes, in `url("…")` and after `@import`, or in a
//! `url(…)` without any, as whatever shrinks a stylesheet writes it. Either
//! may hold escapes, and neither is one inside a comment.

use std::fmt::Write as _;
use std::ops::Range;

/// `sheet`, which is at the path `at`, with each address of the app's own
/// written as `to` answers for its path, or left as it is where that answers
/// nothing.
///
/// An address is read against the path of its stylesheet, as a browser does,
/// and keeps the query and the fragment it has. A fragment alone, a `data:`
/// address and one of another origin are none of the app's, and `to` is not
/// asked of them.
pub(crate) fn rewritten(
    sheet: &str,
    at: &str,
    mut to: impl FnMut(&str) -> Option<String>,
) -> String {
    let mut written = String::with_capacity(sheet.len());
    let mut rest = sheet;
    // Each part has a byte at least.
    for _ in 0..sheet.len() {
        let part = Part::first(rest);
        let (before, after) = rest.split_at_checked(part.length).unwrap_or((rest, ""));
        let new = part.address.as_ref().and_then(|address| {
            let (path, more) = own(&address.said, at)?;
            let new = format!("{}{}", to(&path)?, escaped(more));
            let end = address.from.saturating_add(address.length);
            Some([before.get(..address.from)?, &new, before.get(end..)?].concat())
        });
        written.push_str(new.as_deref().unwrap_or(before));
        rest = after;
    }
    written
}

/// Whether `sheet`, which is at the path `at`, names the file at `path`.
pub(crate) fn names(sheet: &str, at: &str, path: &str) -> bool {
    let mut found = false;
    rewritten(sheet, at, |named| {
        found |= named == path;
        None
    });
    found
}

/// `page` with the text of each of its `<style>` elements as
/// [`rewritten`] makes it, at the root, as a page of many paths names a file
/// from there.
pub(crate) fn restyled(page: &str, mut to: impl FnMut(&str) -> Option<String>) -> String {
    let mut written = String::with_capacity(page.len());
    let mut done = 0;
    for at in texts(page, "style") {
        let end = at.end;
        if let (Some(before), Some(sheet)) = (page.get(done..at.start), page.get(at)) {
            written.push_str(before);
            written.push_str(&rewritten(sheet, "/", &mut to));
            done = end;
        }
    }
    written.push_str(page.get(done..).unwrap_or_default());
    written
}

/// Where the text of each `element` of `page` is, one whose text holds no
/// element: a `style` or a `script`. It begins with the `>` of the tag before
/// it, and goes on to the end of the page where nothing closes it.
pub(crate) fn texts(page: &str, element: &str) -> Vec<Range<usize>> {
    let lower = page.to_ascii_lowercase();
    let (opening, closing) = (format!("<{element}"), format!("</{element}"));
    let mut texts: Vec<Range<usize>> = Vec::new();
    for (tag, _) in lower.match_indices(&opening) {
        // One inside the text of the one before is no element.
        if texts.last().is_some_and(|before| before.contains(&tag)) {
            continue;
        }
        let after = |from: usize, end: &str| {
            let found = lower.get(from..)?.find(end)?;
            Some(from.saturating_add(found))
        };
        let Some(open) = after(tag, ">") else {
            continue;
        };
        texts.push(open..after(open, &closing).unwrap_or(page.len()));
    }
    texts
}

/// A part of a stylesheet: how many bytes it has, and the address it holds.
struct Part {
    length: usize,
    address: Option<Address>,
}

/// An address as it is written in its part: from which byte and in how many,
/// and what it says once its escapes are read.
struct Address {
    from: usize,
    length: usize,
    said: String,
}

impl Part {
    /// A part of `length` bytes that holds no address.
    const fn bare(length: usize) -> Self {
        Self {
            length,
            address: None,
        }
    }

    /// The first part of `rest`: a comment, a text in quotes, a name with the
    /// address after it where it is `url(`, or one character.
    fn first(rest: &str) -> Self {
        let Some(first) = rest.chars().next() else {
            return Self::bare(0);
        };
        if let Some(comment) = rest.strip_prefix("/*") {
            let end = comment.find("*/").map(|end| end.saturating_add(2));
            let inner = end.unwrap_or(comment.len());
            return Self::bare(inner.saturating_add(2));
        }
        if matches!(first, '"' | '\'') {
            let quoted = rest.get(1..).and_then(|text| quoted(text, first));
            return quoted.map_or(Self::bare(1), |(said, length)| Self {
                length: length.saturating_add(2),
                address: Some(Address {
                    from: 1,
                    length,
                    said,
                }),
            });
        }
        if !in_name(first) {
            return Self::bare(first.len_utf8());
        }
        let name = named(rest);
        let is_url = rest
            .get(..name)
            .is_some_and(|it| it.eq_ignore_ascii_case("url"));
        let inner = rest.get(name..).and_then(|after| after.strip_prefix('('));
        match inner.filter(|_| is_url).and_then(unquoted) {
            Some((spaces, said, length, whole)) => Self {
                length: name.saturating_add(1).saturating_add(whole),
                address: Some(Address {
                    from: name.saturating_add(1).saturating_add(spaces),
                    length,
                    said,
                }),
            },
            None => Self::bare(name),
        }
    }
}

/// Whether `character` is of a name, or begins an escape, which is of one.
fn in_name(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, '-' | '_' | '\\')
        || !character.is_ascii()
}

/// How many bytes the name `text` begins with has. What an escape in it says
/// is not read, so a function whose name is written with one is no `url`.
fn named(text: &str) -> usize {
    let mut skipped = 0;
    for (at, character) in text.char_indices() {
        if at < skipped {
            continue;
        }
        if !in_name(character) {
            return at;
        }
        if character == '\\' {
            let after = at.saturating_add(1);
            skipped = after.saturating_add(escape(text.get(after..).unwrap_or_default()).1);
        }
    }
    text.len()
}

/// What the text before the `quote` that ends it says, and its bytes. None
/// where a line ends first, or the stylesheet does: that is no text.
fn quoted(text: &str, quote: char) -> Option<(String, usize)> {
    let (mut said, mut skipped) = (String::new(), 0);
    for (at, character) in text.char_indices() {
        if at < skipped {
            continue;
        }
        match character {
            _ if character == quote => return Some((said, at)),
            '\n' | '\r' | '\x0c' => return None,
            '\\' => {
                let after = at.saturating_add(1);
                // An escaped line end goes on with the text on the next line.
                let (character, length) = escape(text.get(after..)?);
                said.extend(character);
                skipped = after.saturating_add(length);
            }
            _ => said.push(character),
        }
    }
    None
}

/// The address `text`, which follows `url(`, begins with where it is in no
/// quotes: the bytes of the space before it, what it says, its own bytes, and
/// those up to and with the `)`. None where it is in quotes, or is no address
/// to CSS: with a quote, a `(` or a control in it, or two words.
fn unquoted(text: &str) -> Option<(usize, String, usize, usize)> {
    let trimmed = text.trim_start_matches(is_space);
    let spaces = text.len().saturating_sub(trimmed.len());
    let (mut said, mut skipped) = (String::new(), 0);
    for (at, character) in trimmed.char_indices() {
        if at < skipped {
            continue;
        }
        match character {
            _ if character == ')' || is_space(character) => {
                let after = trimmed.get(at..)?.trim_start_matches(is_space);
                let end = after.strip_prefix(')')?;
                return Some((spaces, said, at, text.len().saturating_sub(end.len())));
            }
            '"' | '\'' | '(' => return None,
            '\\' => {
                let after = at.saturating_add(1);
                let (character, length) = escape(trimmed.get(after..)?);
                said.push(character?);
                skipped = after.saturating_add(length);
            }
            _ if character.is_control() => return None,
            _ => said.push(character),
        }
    }
    None
}

/// What the escape whose `\` stands before `text` says, and its bytes: a
/// character by its number, of six digits at most and with the space that
/// ends it, or the character itself. The end of a line says nothing.
fn escape(text: &str) -> (Option<char>, usize) {
    let digits = text.bytes().take(6);
    let digits = digits.take_while(u8::is_ascii_hexdigit).count();
    if digits == 0 {
        let line = line_end(text);
        return match text.chars().next() {
            Some(character) if line == 0 => (Some(character), character.len_utf8()),
            _ => (None, line),
        };
    }
    let (number, after) = text.split_at_checked(digits).unwrap_or((text, ""));
    let number = u32::from_str_radix(number, 16).unwrap_or(0);
    let said = char::from_u32(number).filter(|character| *character != '\0');
    let space = match line_end(after) {
        0 => usize::from(after.starts_with([' ', '\t'])),
        line => line,
    };
    let length = digits.saturating_add(space);
    (Some(said.unwrap_or(char::REPLACEMENT_CHARACTER)), length)
}

/// The bytes of the line end `text` begins with, or none.
fn line_end(text: &str) -> usize {
    if text.starts_with("\r\n") {
        2
    } else {
        usize::from(text.starts_with(['\n', '\r', '\x0c']))
    }
}

/// Whether CSS has `character` for a space.
const fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

/// The path from the root that `address`, in a stylesheet at `at`, leads to,
/// and the query and the fragment after it. None where it is no address of
/// the app's: a place in the document, one with a scheme or a host of its
/// own, or one with a `\`, which a browser reads as a `/`.
fn own<'a>(address: &'a str, at: &str) -> Option<(String, &'a str)> {
    let end = address.find(['?', '#']).unwrap_or(address.len());
    let (path, more) = address.split_at_checked(end)?;
    let first = path.split('/').next().unwrap_or_default();
    if path.is_empty() || path.starts_with("//") || first.contains(':') || path.contains('\\') {
        return None;
    }
    let directory = at.rsplit_once('/').map_or("", |(directory, _)| directory);
    let whole = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{directory}/{path}")
    };
    let mut segments = Vec::new();
    for segment in whole.split('/').skip(1) {
        match segment {
            "." => {}
            ".." => {
                segments.pop();
            }
            _ => segments.push(segment),
        }
    }
    Some((format!("/{}", segments.join("/")), more))
}

/// `text` as an address holds it, in quotes or in none: each character that
/// would end it is written by its number.
fn escaped(text: &str) -> String {
    let mut held = String::with_capacity(text.len());
    for character in text.chars() {
        let ends = matches!(character, '"' | '\'' | '(' | ')' | '\\');
        if ends || is_space(character) || character.is_control() {
            // A text is written to without fail.
            let _ = write!(held, "\\{:x} ", u32::from(character));
        } else {
            held.push(character);
        }
    }
    held
}

#[cfg(test)]
mod tests;
