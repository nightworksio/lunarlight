//! The HTML of a template, around and between Blade's own syntax.
//!
//! An element is read as a component is, and its closing tag is nothing
//! but for an echo in its name, `</{{ $level }}>`, which is read. A
//! comment of HTML is a comment, and what a comment, a script or a style
//! sheet holds is no text, though Blade's syntax in it is read: Blade
//! compiles an echo wherever it stands. In the text of a `@verbatim` the
//! HTML is read as a browser reads it, and Blade's syntax is text.

use super::Reader;
use crate::location::next;
use crate::markup::{self, Tag};
use crate::place::Place;
use crate::{Argument, Call, CallKind, CommentKind, Kind, Position, Quote, Reason, Text, Value};

impl Reader<'_> {
    /// Reads a comment of HTML at `at`, and answers where to go on: into
    /// it, for Blade's syntax. One that is never closed runs to the end of
    /// the template, as a browser reads it.
    pub(super) fn markup_comment(&mut self, at: usize) -> usize {
        self.shown(at);
        // `<!-->` is one already.
        let end = self
            .find(at.saturating_add(2), "-->")
            .map_or(self.source.len(), |close| close.saturating_add(3));
        let place = self.template.locate(at..end);
        let whole = place.text(self.template.original()).unwrap_or_default();
        self.facts
            .comment(CommentKind::Markup, whole, ("<!--", "-->"), place);
        self.hidden = at..end;
        self.resume(at);
        at.saturating_add(4)
    }

    /// Reads `<!DOCTYPE …>` or another declaration at `at`, which is
    /// nothing.
    pub(super) fn declaration(&mut self, at: usize) -> usize {
        self.shown(at);
        let end = self
            .find(at, ">")
            .map_or(self.source.len(), |end| end.saturating_add(1));
        self.resume(end)
    }

    /// Reads a closing tag at `at`, which is nothing but for an echo in its
    /// name, and whose first `opening` bytes are those an error points at
    /// where it is never closed.
    pub(super) fn closing_tag(&mut self, at: usize, opening: usize) -> usize {
        self.shown(at);
        let (named, _) = self.tag_name(at.saturating_add(opening));
        let end = match self.find(named, ">") {
            Some(end) => end.saturating_add(1),
            None => self.unclosed(at..at.saturating_add(opening), Reason::UnclosedTag),
        };
        self.resume(end)
    }

    /// Reads what is at `at` in the text of a `@verbatim` that ends at
    /// `stop`, and answers where to go on: HTML alone, as a browser reads
    /// it, and nothing past `stop`. What a comment, a script or a style
    /// sheet holds is gone over, as there is no syntax of Blade's in it
    /// either.
    pub(super) fn in_verbatim(&mut self, at: usize, stop: usize) -> usize {
        let source = self.source.get(..stop).unwrap_or_default();
        let rest = source.get(at..).unwrap_or_default();
        // The byte after what `length` bytes from `found` end, or `stop`.
        let past = |found: Option<usize>, length: usize| {
            found.map_or(stop, |found| found.saturating_add(length))
        };
        if self.hidden.contains(&at) {
            return at.saturating_add(1);
        }
        let end = if rest.starts_with("<!--") {
            self.shown(at);
            // `<!-->` is one already.
            let end = past(next(source, at.saturating_add(2), "-->"), 3);
            let place = self.template.locate(at..end);
            let whole = place.text(self.template.original()).unwrap_or_default();
            self.facts
                .comment(CommentKind::Markup, whole, ("<!--", "-->"), place);
            end
        } else if rest.starts_with("<!") || markup::opens(rest, "</") {
            self.shown(at);
            past(next(source, at, ">"), 1)
        } else if let Some(tag) = markup::opening(source, at) {
            self.shown(at);
            self.verbatim_element(at, &tag);
            if !tag.closed {
                let named = at.saturating_add(1).saturating_add(tag.name.len());
                self.unclosed(at..named, Reason::UnclosedTag);
            }
            markup::raw(source, tag.name, tag.end).unwrap_or(tag.end)
        } else {
            return at.saturating_add(1);
        };
        self.resume(end)
    }

    /// Keeps the element whose opening tag `tag` is at `at`, in the text of
    /// a `@verbatim`: its attributes are text, each value as it is written.
    fn verbatim_element(&mut self, at: usize, tag: &Tag<'_>) {
        let call = self.facts.calls.len();
        self.facts.calls.push(Call {
            kind: CallKind::Element,
            name: Some(tag.name.to_owned()),
            on: None,
            arguments: Vec::new(),
            at: self.template.locate(at..tag.end),
            within: None,
        });
        for (index, attribute) in tag.attributes.iter().enumerate() {
            let name = self.source.get(attribute.named.clone()).unwrap_or_default();
            let value = match attribute.value.clone() {
                Some(written) => {
                    let quoted = self.source.as_bytes().get(written.start).copied();
                    let quote = match quoted {
                        Some(b'"') => Quote::Double,
                        Some(b'\'') => Quote::Single,
                        _ => Quote::Bare,
                    };
                    let mut inner = written.clone();
                    if quote != Quote::Bare {
                        inner.start = inner.start.saturating_add(1);
                        // A value whose quote is never closed runs to the end.
                        if inner.end > inner.start
                            && self.source.as_bytes().get(inner.end.saturating_sub(1))
                                == quoted.as_ref()
                        {
                            inner.end = inner.end.saturating_sub(1);
                        }
                    }
                    let text = Text::of(self.source.get(inner).unwrap_or_default(), quote);
                    let place = Place::of(Position::Argument { call, index });
                    let at = self.template.locate(written);
                    self.facts
                        .strings
                        .push(place.literal(text.clone(), at, None));
                    Value {
                        at,
                        kind: Kind::Text(text),
                    }
                }
                // Without a value, it says that something is so.
                None => Value {
                    at: self.template.locate(attribute.named.clone()),
                    kind: Kind::Boolean(true),
                },
            };
            let argument = Argument {
                name: Some(name.to_owned()),
                value,
                spread: false,
            };
            if let Some(element) = self.facts.calls.get_mut(call) {
                element.arguments.push(argument);
            }
        }
    }

    /// Hides what the element `name`, whose opening tag ends at `end`,
    /// holds up to its closing tag, where it is a script or a style sheet.
    pub(super) fn raw(&mut self, name: &str, end: usize) {
        if let Some(close) = markup::raw(self.source, name, end) {
            self.hidden = end..close;
        }
    }
}
