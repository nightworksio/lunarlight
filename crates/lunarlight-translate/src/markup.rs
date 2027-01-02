//! A text's parts to keep, sent as the markup a service keeps parts by, and
//! the translation read back from it.
//!
//! Each kept part is written as an element the service does not translate,
//! numbered by its place among the text's kept parts:
//!
//! | Service | Kept part | Sent as |
//! |---|---|---|
//! | DeepL | `<x id="0">…</x>` | XML, `tag_handling=xml` with `ignore_tags=x` |
//! | Google | `<span translate="no" id="0">…</span>` | `text/html` |
//! | Azure | `<span class="notranslate" id="0">…</span>` | `textType=html` |
//! | LibreTranslate | `<span translate="no" id="0"></span>` | `format=html` |
//!
//! The words around them are escaped as markup reads them, and the
//! translation is read back as markup: each element in place of the kept
//! part it numbers, whatever the service wrote in it, so a kept part is
//! always the caller's own. A translation that drops one, writes one twice
//! or holds markup this crate did not write is [`MarkupError`], and the others of
//! its request are read all the same.
//!
//! A LibreTranslate server hands its HTML back unescaped, so its answer is
//! read as text with the elements in it, and a kept part is sent empty:
//! what it held would come back unescaped and could close its element
//! early.
//!
//! A translation is read in time linear in its length, whatever it holds:
//! a tag is looked for its end within [`MOST_TAG`] bytes, and each end tag
//! is found once, by `Ends`, however many elements are opened before it.

use lunarlight_said::Message;

use crate::api::Service;
use crate::messages;
use crate::text::{Piece, Text};

/// The most bytes of a kept part's tag that are read between its name and
/// its `>`: the longest this crate writes is under 50, and a service adds
/// an attribute or two at most. A longer one is markup that was not sent,
/// and no text of many `<` is searched to its end for each of them.
pub const MOST_TAG: usize = 256;

/// Why a translation could not be read back with its kept parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MarkupError {
    /// The service left out a kept part.
    Dropped,
    /// The service wrote a kept part more than once.
    Repeated,
    /// The service wrote markup this crate did not send, or broke the
    /// markup it did.
    Markup,
}

impl MarkupError {
    /// Every reason.
    pub const ALL: [Self; 3] = [Self::Dropped, Self::Repeated, Self::Markup];

    /// What went wrong, in `snake_case`: `dropped`, `repeated` or `markup`,
    /// the same in every language, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Dropped => "dropped",
            Self::Repeated => "repeated",
            Self::Markup => "markup",
        }
    }
}

impl MarkupError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Dropped => messages::lost_dropped(),
            Self::Repeated => messages::lost_repeated(),
            Self::Markup => messages::lost_markup(),
        }
    }
}

lunarlight_said::says!(MarkupError);

impl std::error::Error for MarkupError {}

/// The element a service keeps a part by: its name, and the attribute
/// that tells it so.
const fn element(service: Service) -> (&'static str, &'static str) {
    match service {
        Service::DeepL => ("x", ""),
        Service::Azure => ("span", " class=\"notranslate\""),
        Service::Google | Service::GoogleBasic | Service::LibreTranslate => {
            ("span", " translate=\"no\"")
        }
    }
}

/// `text` as `service` is sent it: its words as they are where `marked` is
/// false, and as markup with each kept part in its element where it is
/// true.
pub(crate) fn write(text: &Text, service: Service, marked: bool) -> String {
    let mut written = String::new();
    if !marked {
        for piece in text.pieces() {
            match piece {
                Piece::Translate(words) | Piece::Keep(words) => written.push_str(words),
            }
        }
        return written;
    }
    let (name, attribute) = element(service);
    let mut number = 0_usize;
    for piece in text.pieces() {
        match piece {
            Piece::Translate(words) => escape(words, &mut written),
            Piece::Keep(kept) => {
                for part in ["<", name, attribute, " id=\"", &number.to_string(), "\">"] {
                    written.push_str(part);
                }
                if service != Service::LibreTranslate {
                    escape(kept, &mut written);
                }
                for part in ["</", name, ">"] {
                    written.push_str(part);
                }
                number = number.saturating_add(1);
            }
        }
    }
    written
}

/// `words` escaped as XML and HTML read text: `&`, `<` and `>`.
fn escape(words: &str, into: &mut String) {
    for character in words.chars() {
        match character {
            '&' => into.push_str("&amp;"),
            '<' => into.push_str("&lt;"),
            '>' => into.push_str("&gt;"),
            _ => into.push(character),
        }
    }
}

/// The translation `answer` of `text`, which `service` was sent as `write`
/// wrote it, with each kept part as `text` holds it.
///
/// # Errors
///
/// [`MarkupError`] where a kept part is left out or written twice, or where the
/// answer holds markup that was not sent.
pub(crate) fn read(
    answer: &str,
    text: &Text,
    service: Service,
    marked: bool,
) -> Result<String, MarkupError> {
    if !marked {
        return Ok(answer.to_owned());
    }
    let kept: Vec<&str> = text.kept().collect();
    let mut seen = vec![false; kept.len()];
    let unescaped = service == Service::LibreTranslate;
    let (name, _) = element(service);
    let mut ends = Ends::new(answer, name);
    let mut read = String::with_capacity(answer.len());
    let mut rest = answer;
    while let Some(at) = rest.find(['<', '&']) {
        let (before, from) = rest.split_at(at);
        read.push_str(before);
        let (mark, after) = from.split_at(1);
        if mark == "&" && !unescaped {
            let (character, after) = entity(after).ok_or(MarkupError::Markup)?;
            read.push(character);
            rest = after;
            continue;
        }
        let found = (mark == "<")
            .then(|| marker(after, name, &mut ends))
            .flatten();
        let Some((number, after)) = found else {
            if unescaped {
                read.push_str(mark);
                rest = after;
                continue;
            }
            return Err(MarkupError::Markup);
        };
        let (Some(slot), Some(part)) = (seen.get_mut(number), kept.get(number)) else {
            return Err(MarkupError::Markup);
        };
        if *slot {
            return Err(MarkupError::Repeated);
        }
        *slot = true;
        read.push_str(part);
        rest = after;
    }
    read.push_str(rest);
    if seen.contains(&false) {
        return Err(MarkupError::Dropped);
    }
    Ok(read)
}

/// The end tags of an answer's kept parts, each found once: asked where the
/// first one at or after a place starts, for places that only move on, it
/// searches each byte of the answer once in all. An element is then read
/// to its end in time that does not grow with the elements opened before
/// it, where a search from each of them to the answer's end would.
struct Ends<'a> {
    answer: &'a str,
    tag: String,
    /// Where the first end tag not yet passed starts, where there is one.
    next: Option<usize>,
}

impl<'a> Ends<'a> {
    /// The end tags of the element of `name` in `answer`.
    fn new(answer: &'a str, name: &str) -> Self {
        let tag = format!("</{name}>");
        let next = answer.find(&tag);
        Self { answer, tag, next }
    }

    /// The text after the first end tag that starts at or after the byte
    /// `from` of the answer, which is no less than the `from` of any call
    /// before it. Nothing where no end tag is left.
    fn after(&mut self, from: usize) -> Option<&'a str> {
        while let Some(at) = self.next.filter(|at| *at < from) {
            let past = at.saturating_add(self.tag.len());
            self.next = self
                .answer
                .get(past..)
                .and_then(|rest| rest.find(&self.tag))
                .map(|found| past.saturating_add(found));
        }
        let end = self.next?.saturating_add(self.tag.len());
        self.answer.get(end..)
    }
}

/// The number of the element of `name` that `after`, what follows a `<`
/// in the answer of `ends`, starts, and the text after it, its end tag
/// included: an element this crate wrote, with an `id`, whatever else its
/// tag holds within [`MOST_TAG`] bytes and whatever it holds, or empty, as
/// `<x id="0"/>`. Nothing where `after` starts anything else.
fn marker<'a>(after: &'a str, name: &str, ends: &mut Ends<'a>) -> Option<(usize, &'a str)> {
    let tag = after.strip_prefix(name)?;
    let close = tag
        .bytes()
        .take(MOST_TAG.saturating_add(1))
        .position(|byte| byte == b'>')?;
    let (attributes, closed) = tag.split_at(close);
    let after_tag = closed.strip_prefix('>')?;
    if !attributes.is_empty() && !attributes.starts_with([' ', '/']) {
        return None;
    }
    if let Some(attributes) = attributes.strip_suffix('/') {
        return Some((id(attributes)?, after_tag));
    }
    let number = id(attributes)?;
    let from = ends.answer.len().checked_sub(after_tag.len())?;
    Some((number, ends.after(from)?))
}

/// The number the `id` among `attributes` holds, quoted in `"` or `'`,
/// written in decimal digits alone.
fn id(attributes: &str) -> Option<usize> {
    let mut rest = attributes.trim_start();
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after
            .chars()
            .next()
            .filter(|quote| matches!(quote, '"' | '\''))?;
        let (value, after) = after.strip_prefix(quote)?.split_once(quote)?;
        if key.trim() == "id" {
            if !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            return value.parse().ok();
        }
        rest = after.trim_start();
    }
    None
}

/// The character the entity `after` starts with names, after its `&`, and
/// the text after it: one of XML's five, `&nbsp;`, or a character by its
/// number in decimal or hexadecimal.
fn entity(after: &str) -> Option<(char, &str)> {
    let (name, rest) = after.split_once(';')?;
    let character = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let (digits, radix) = match number.strip_prefix(['x', 'X']) {
                Some(hex) => (hex, 16),
                None => (number, 10),
            };
            if !digits.chars().all(|digit| digit.is_digit(radix)) {
                return None;
            }
            char::from_u32(u32::from_str_radix(digits, radix).ok()?)?
        }
    };
    Some((character, rest))
}

#[cfg(test)]
mod tests;
