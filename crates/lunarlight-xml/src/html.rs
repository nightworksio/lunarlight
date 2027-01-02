//! HTML, read as WHATWG's HTML Living Standard reads it, with the bytes of
//! every part.
//!
//! A template is edited by replacing the bytes of one part and leaving
//! every other byte as it was, so the reader keeps what a browser throws
//! away: the case a tag is written in, a second attribute of one name, the
//! spaces and the slash in a tag. Every byte of the text is in exactly one
//! event.
//!
//! The tokens are found as WHATWG's tokenizer finds them (`lex`). Where
//! an element ends is decided as its tree construction decides it
//! (`rules`), from the elements open, with the rules that end an element
//! without reordering any: those for void elements, for end tags left out,
//! and for end tags that close more than one element. What only a tree
//! could do, moving a part or making one up, is left to whoever builds
//! one; [`Reader`](crate::Reader) lists it.
//!
//! Template syntax, such as `{{ $name }}`, `{% if %}` or `@lang`, is text
//! to this reader, as it is to a browser.
//!
//! What is public here is [`is_reference_name`] and [`unescape`]: the
//! reader itself is [`Reader`](crate::Reader) with
//! [`Options::html`](crate::Options::html).

use std::borrow::Cow;

mod entities;
mod lex;
mod names;
mod open;
mod quirks;
mod reference;
mod rules;
mod tree;

pub(crate) use reference::reference;
pub(crate) use tree::Html;

/// Whether `name`, written without its `;`, is one HTML gives a character,
/// as WHATWG lists them: `amp`, `copy` and `nbsp` are, and `mystery` is
/// not. `&name;` stands for that character in HTML, and a `CommonMark` reader
/// decodes it, as it decodes no other `&name;`, so a writer of Markdown
/// asks this to know which `&` to escape.
///
/// The list is closed, so the answer for a name never changes, and case
/// counts: `AMP` is listed, and `Amp` is not.
#[must_use]
pub fn is_reference_name(name: &str) -> bool {
    entities::NAMED
        .binary_search_by(|(listed, _)| listed.cmp(&name))
        .is_ok()
}

/// What `raw` says as text between tags in HTML: each reference read as a
/// browser reads one there, a name HTML gives a character with or without
/// its `;` where WHATWG lets it go without, and a character by its number,
/// and each line's end made `\n`. It is borrowed where nothing in it reads
/// as anything but itself, and nothing in it is refused: a reference HTML
/// does not know is text.
///
/// The text of a `script` or a `style` is raw: a browser reads no
/// reference in it, and [`Text::as_str`](crate::Text::as_str) gives it as it
/// is written. Some writers of data held there, JSON-LD most often, escape
/// it as HTML all the same, and a reader that takes their data reads it
/// back through this.
#[must_use]
pub fn unescape(raw: &str) -> Cow<'_, str> {
    crate::decode::html(raw, false)
}

#[cfg(test)]
mod tests;
