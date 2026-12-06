//! A start tag: its name, and each attribute with where its name and its
//! value are.
//!
//! The tokens beneath this crate find where a tag ends, quotes included,
//! and leave what is inside it unread. It is read here, byte by byte, so
//! that each attribute knows its own place: searching the tag for an
//! attribute's name finds it in the element's name or in another value as
//! readily as where it stands.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::decode::{Mode, decode};
use crate::error::{Error, Kind};
use crate::name::{is_name, is_space};
use crate::node::{Attribute, Element, Quote, Written};
use crate::options::Entities;

/// Where the first byte at or after `at`, and before `end`, is that is not
/// space.
fn spaced(text: &str, at: usize, end: usize) -> usize {
    let rest = text.get(at..end).unwrap_or_default();
    at.saturating_add(rest.len())
        .saturating_sub(rest.trim_start_matches(is_space).len())
}

/// Where the first byte at or after `at`, and before `end`, is that `stop`
/// accepts, or `end`.
fn until(text: &str, at: usize, end: usize, stop: impl Fn(char) -> bool) -> usize {
    let rest = text.get(at..end).unwrap_or_default();
    at.saturating_add(rest.find(stop).unwrap_or(rest.len()))
}

/// The element whose start tag is at `outer` in `text`, with its attributes
/// and nothing in it yet, and the entities XML does not define read in their
/// values as `entities` says.
pub(crate) fn start(
    text: &str,
    outer: Range<usize>,
    self_closing: bool,
    entities: Entities,
) -> Result<Element<'_>, Error> {
    let wrong = |kind: Kind, at: usize| Error::new(kind, text, at);
    // Inside `<` and `>`, or `/>`.
    let end = outer.end.saturating_sub(if self_closing { 2 } else { 1 });
    let name_end = until(text, outer.start.saturating_add(1), end, is_space);
    let name = text
        .get(outer.start.saturating_add(1)..name_end)
        .unwrap_or_default();
    if !is_name(name) {
        return Err(wrong(Kind::Syntax, outer.start));
    }
    let mut attributes = Vec::new();
    let mut seen = BTreeSet::new();
    let mut at = name_end;
    loop {
        let next = spaced(text, at, end);
        if next == end {
            break;
        }
        // `a='1'b='2'` is not two attributes.
        if next == at {
            return Err(wrong(Kind::Syntax, at));
        }
        at = next;
        let name_end = until(text, at, end, |char| is_space(char) || char == '=');
        let name = text.get(at..name_end).unwrap_or_default();
        if !is_name(name) {
            return Err(wrong(Kind::Syntax, at));
        }
        let equals = spaced(text, name_end, end);
        if !text.get(equals..end).unwrap_or_default().starts_with('=') {
            return Err(wrong(Kind::Syntax, equals));
        }
        let opening = spaced(text, equals.saturating_add(1), end);
        let quote = match text.get(opening..end).unwrap_or_default().chars().next() {
            Some('"') => Quote::Double,
            Some('\'') => Quote::Single,
            _ => return Err(wrong(Kind::Syntax, opening)),
        };
        let value_start = opening.saturating_add(1);
        let value_end = until(text, value_start, end, |char| char == quote.char());
        if value_end == end {
            return Err(wrong(Kind::Syntax, opening));
        }
        let raw = text.get(value_start..value_end).unwrap_or_default();
        if let Some(less) = raw.find('<') {
            return Err(wrong(Kind::Syntax, value_start.saturating_add(less)));
        }
        let said = decode(text, raw, value_start, Mode::Attribute(entities))?;
        if !seen.insert(name) {
            return Err(wrong(Kind::DuplicateAttribute, at));
        }
        attributes.push(Attribute {
            name,
            at,
            value: value_start..value_end,
            written: Written::Quoted(quote),
            html: false,
            said,
        });
        at = value_end.saturating_add(1);
    }
    Ok(Element {
        name,
        start: outer,
        end: None,
        self_closing,
        void: false,
        html: false,
        attributes,
        content: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
