//! The HTML a PHP file holds outside its PHP, read as a template's is.
//!
//! An element is a [`CallKind::Element`] call whose arguments are its
//! attributes, by their names, and its closing tag is nothing. The text
//! between tags is output. A comment of HTML is a
//! [`Markup`](CommentKind::Markup) comment, and what a comment, a script or
//! a style sheet holds is no text a person reads.
//!
//! PHP may stand inside a tag: `<a href="<?= $url ?>">`. The HTML is read
//! with the PHP written over, byte for byte, so the tag reads as one, and
//! an attribute that PHP is in is joined of its text and what the PHP
//! echoes. PHP that echoes nothing, or more than one value, is a value of
//! no kind the model names.

use std::ops::Range;

use super::Reader;
use crate::location::next;
use crate::markup::{Attribute, Tag, opening, opens, raw};
use crate::place::Place;
use crate::{Argument, Call, CallKind, CommentKind, Error, Kind, Position, Quote, Text, Value};

/// What a byte of PHP is written over with, which no tag gives a meaning.
const OVER: u8 = b'_';

/// The code of a tag that nothing closes.
const SYNTAX: &str = "syntax";

/// Where HTML is in the source, outside the PHP, and the declaration it is
/// in.
pub(super) struct Html {
    pub(super) bytes: Range<usize>,
    pub(super) within: Option<usize>,
}

impl Reader<'_> {
    /// Reads the HTML of the source, once its PHP is read.
    pub(super) fn markup(&mut self) {
        if self.html.is_empty() {
            return;
        }
        let php = std::mem::take(&mut self.facts.strings);
        self.tags();
        // The literals of the HTML go among those of the PHP where the
        // source has them, and those of the PHP stay in their order.
        let mut html = std::mem::take(&mut self.facts.strings)
            .into_iter()
            .peekable();
        for literal in php {
            // A literal of the HTML and one of the PHP start at no one byte,
            // so the order of their starts says which is first.
            let start = literal.at.start;
            while let Some(before) = html.next_if(|text| text.at.start.cmp(&start).is_lt()) {
                self.facts.strings.push(before);
            }
            self.facts.strings.push(literal);
        }
        self.facts.strings.extend(html);
    }

    /// Reads the tags and the text of the HTML, with the PHP written over.
    fn tags(&mut self) {
        let source = self.tokens.readable;
        let mut written = vec![OVER; source.len()];
        for html in &self.html {
            let bytes = source.as_bytes().get(html.bytes.clone());
            let into = written.get_mut(html.bytes.clone());
            if let (Some(bytes), Some(into)) = (bytes, into) {
                into.copy_from_slice(bytes);
            }
        }
        // Each part is cut where the source has a character's edge.
        let markup = String::from_utf8(written).unwrap_or_default();
        let mut at = 0;
        let mut text = 0;
        while let Some(open) = next(&markup, at, "<") {
            let rest = markup.get(open..).unwrap_or_default();
            let end = if rest.starts_with("<!--") {
                self.shown_html(text..open);
                // `<!-->` is one already.
                let end = next(&markup, open.saturating_add(2), "-->")
                    .map_or(markup.len(), |close| close.saturating_add(3));
                let place = self.lines.locate(open..end);
                let whole = source.get(open..end).unwrap_or_default();
                self.facts
                    .comment(CommentKind::Markup, whole, ("<!--", "-->"), place);
                end
            } else if rest.starts_with("<!") || opens(rest, "</") {
                self.shown_html(text..open);
                match next(&markup, open, ">") {
                    Some(close) => close.saturating_add(1),
                    None => self.unclosed_html(open),
                }
            } else if let Some(tag) = opening(&markup, open) {
                self.shown_html(text..open);
                self.element_html(open, &tag);
                if tag.closed {
                    raw(&markup, tag.name, tag.end).unwrap_or(tag.end)
                } else {
                    self.unclosed_html(open)
                }
            } else {
                at = open.saturating_add(1);
                continue;
            };
            (at, text) = (end, end);
        }
        self.shown_html(text..markup.len());
    }

    /// Keeps that what opens at `open` is never closed, and answers the end
    /// of the source.
    fn unclosed_html(&mut self, open: usize) -> usize {
        self.facts.errors.push(Error {
            code: SYNTAX,
            message: "nothing closes this tag".to_owned(),
            at: self.lines.locate(open..open.saturating_add(1)),
        });
        self.tokens.readable.len()
    }

    /// The HTML that `bytes` holds, each part with the declaration it is in.
    fn parts(&self, bytes: Range<usize>) -> Vec<(Range<usize>, Option<usize>)> {
        let first = self
            .html
            .partition_point(|html| html.bytes.end <= bytes.start);
        let inside = self.html.get(first..).unwrap_or_default().iter();
        let inside = inside.take_while(|html| html.bytes.start < bytes.end);
        let part = |html: &Html| {
            let start = html.bytes.start.max(bytes.start);
            (start..html.bytes.end.min(bytes.end), html.within)
        };
        inside.map(part).collect()
    }

    /// Keeps the text at `bytes`, each part of it outside the PHP that is
    /// not blank.
    fn shown_html(&mut self, bytes: Range<usize>) {
        for (part, within) in self.parts(bytes) {
            let text = self.tokens.readable.get(part.clone()).unwrap_or_default();
            let blank = |character: char| character.is_whitespace() || character == '\u{feff}';
            if !text.chars().all(blank) {
                let text = Text::of(text, Quote::Bare);
                let at = self.lines.locate(part);
                let place = Place::of(Position::Output);
                self.facts.strings.push(place.literal(text, at, within));
            }
        }
    }

    /// Keeps the element whose opening tag `tag` is at `open`.
    fn element_html(&mut self, open: usize, tag: &Tag<'_>) {
        let source = self.tokens.readable;
        let within = self
            .parts(open..open.saturating_add(1))
            .first()
            .and_then(|(_, within)| *within);
        let named = open.saturating_add(1)..open.saturating_add(1).saturating_add(tag.name.len());
        let call = self.facts.calls.len();
        self.facts.calls.push(Call {
            kind: CallKind::Element,
            name: source.get(named).map(str::to_owned),
            on: None,
            arguments: Vec::new(),
            at: self.lines.locate(open..tag.end),
            within,
        });
        for (index, attribute) in tag.attributes.iter().enumerate() {
            let argument = self.attribute_html(call, index, attribute, within);
            if let Some(element) = self.facts.calls.get_mut(call) {
                element.arguments.push(argument);
            }
        }
    }

    /// The argument that `attribute`, the one at `index` of the element at
    /// `call`, gives.
    fn attribute_html(
        &mut self,
        call: usize,
        index: usize,
        attribute: &Attribute<'_>,
        within: Option<usize>,
    ) -> Argument {
        let source = self.tokens.readable;
        let named = attribute.named.clone();
        // A name that is all PHP gives the attributes it echoes. One with
        // PHP in it is named by its text: PHP that writes the name out on
        // a condition, `<?php if ($on): ?>checked<?php endif ?>`, is no
        // part of it.
        let parts = self.parts(named.clone());
        if parts.is_empty() {
            return Argument {
                name: None,
                value: self.echoed(named),
                spread: true,
            };
        }
        let text = |(part, _): &(Range<usize>, Option<usize>)| source.get(part.clone());
        let name = Some(parts.iter().filter_map(text).collect());
        let Some(whole) = attribute.value.clone() else {
            let value = Value {
                at: self.lines.locate(named),
                kind: Kind::Boolean(true),
            };
            return Argument {
                name,
                value,
                spread: false,
            };
        };
        let quote = match source.as_bytes().get(whole.start) {
            Some(b'"') => Quote::Double,
            Some(b'\'') => Quote::Single,
            _ => Quote::Bare,
        };
        let inner = match quote {
            Quote::Bare => whole.clone(),
            _ => {
                let start = whole.start.saturating_add(1);
                let end = whole.end.saturating_sub(1).max(start);
                // A quote that is never closed leaves the value open: one
                // alone at the end of the source has no byte after it.
                let closed = source.as_bytes().get(end) == source.as_bytes().get(whole.start);
                start..if closed { end } else { whole.end }
            }
        };
        let place = Place::of(Position::Argument { call, index });
        let parts = self.parts(inner.clone());
        let value = if parts.first().map(|(part, _)| part) == Some(&inner) {
            let text = Text::of(source.get(inner).unwrap_or_default(), quote);
            let at = self.lines.locate(whole);
            self.facts
                .strings
                .push(place.literal(text.clone(), at, within));
            Value {
                at,
                kind: Kind::Text(text),
            }
        } else {
            self.joined_html(&parts, inner, place.part(), within, whole)
        };
        Argument {
            name,
            value,
            spread: false,
        }
    }

    /// The value of an attribute's `inner` bytes that PHP is in: joined of
    /// its text, at `parts`, and what the PHP between them echoes.
    fn joined_html(
        &mut self,
        parts: &[(Range<usize>, Option<usize>)],
        inner: Range<usize>,
        place: Place,
        within: Option<usize>,
        whole: Range<usize>,
    ) -> Value {
        let mut joined = Vec::new();
        let mut at = inner.start;
        for (part, _) in parts {
            if part.start > at {
                joined.push(self.echoed(at..part.start));
            }
            let text = self.tokens.readable.get(part.clone()).unwrap_or_default();
            let text = Text::of(text, Quote::Bare);
            let located = self.lines.locate(part.clone());
            self.facts
                .strings
                .push(place.literal(text.clone(), located, within));
            joined.push(Value {
                at: located,
                kind: Kind::Text(text),
            });
            at = part.end;
        }
        if inner.end > at {
            joined.push(self.echoed(at..inner.end));
        }
        match <[Value; 1]>::try_from(joined) {
            Ok([value]) => value,
            Err(joined) => Value {
                at: self.lines.locate(whole),
                kind: Kind::Joined(joined),
            },
        }
    }

    /// What the PHP at `bytes` echoes, where it echoes one value. The
    /// echoes are in order, so only those that start in `bytes` are looked
    /// at.
    fn echoed(&self, bytes: Range<usize>) -> Value {
        let first = self
            .echoes
            .partition_point(|(echo, _)| echo.start < bytes.start);
        let echoes = self.echoes.get(first..).unwrap_or_default().iter();
        let mut echoes = echoes
            .take_while(|(echo, _)| bytes.contains(&echo.start))
            .filter(|(echo, _)| echo.end <= bytes.end);
        match (echoes.next(), echoes.next()) {
            (Some((_, value)), None) => value.clone(),
            _ => Value {
                at: self.lines.locate(bytes),
                kind: Kind::Other,
            },
        }
    }
}

#[cfg(test)]
mod tests;
