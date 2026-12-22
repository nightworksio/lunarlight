//! The elements of a template, Blade's components among them:
//! `<x-alert type="error" :message="$text" />`, `<p class="note">`.
//!
//! An opening tag is an element whose arguments are its attributes, in
//! their order. Its name is written as the tag has it, `x-alert`.
//!
//! | Attribute | Argument |
//! |---|---|
//! | `name="text"` | `name`, the text |
//! | `name="a {{ $b }}"` | `name`, joined of the text and the PHP |
//! | `name` | `name`, `true` |
//! | `:name="php"` of a component | `name`, the PHP |
//! | `:$name` of a component | `name`, the variable `$name` |
//! | `::name="text"` of a component | `:name`, the text, which Blade writes out as it is |
//! | `{{ $attributes }}`, and `{!! … !!}` of an element | spread, the PHP |
//! | `@class([…])`, `@style([…])` | `class` or `style`, the PHP |
//!
//! Blade gives the attributes of an element that is no component to the
//! browser as they are written, so `:name` and `@click` are text there, for
//! a script of the page. A directive Blade knows is read in the tag of
//! such an element, `<input @checked($on)>`, and so is PHP: they are no
//! attributes of it.

use std::ops::Range;

use super::code::closing;
use super::{Reader, Target, known};
use crate::markup::blank;
use crate::place::Place;
use crate::{Argument, Call, CallKind, Kind, Position, Quote, Text, Value};

impl Reader<'_> {
    /// Reads the opening tag of an element at `at`, a component's where
    /// `component` says so.
    pub(super) fn element(&mut self, at: usize, component: bool) -> usize {
        self.shown(at);
        // The `<` ends no name, so the name is read from it.
        let named = self.until(at, |byte| blank(byte) || matches!(byte, b'>' | b'/'));
        let name = self
            .source
            .get(at.saturating_add(1)..named)
            .unwrap_or_default();
        self.facts.calls.push(Call {
            kind: CallKind::Element,
            name: Some(name.to_owned()),
            on: None,
            arguments: Vec::new(),
            at: self.template.locate(at..named),
            within: None,
        });
        let call = self.facts.calls.len().saturating_sub(1);
        let mut cursor = named;
        let end = loop {
            cursor = self.until(cursor, |byte| !blank(byte));
            let rest = self.source.get(cursor..).unwrap_or_default();
            if rest.is_empty() {
                break self.unclosed(at..named, "tag");
            } else if rest.starts_with('>') {
                break cursor.saturating_add(1);
            } else if rest.starts_with("/>") {
                break cursor.saturating_add(2);
            }
            if !component && let Some(after) = self.in_tag(cursor) {
                cursor = after.max(cursor.saturating_add(1));
                continue;
            }
            let argument = if rest.starts_with("{{") {
                self.bag(call, cursor, ("{{", "}}"))
            } else if rest.starts_with("{!!") && !component {
                self.bag(call, cursor, ("{!!", "!!}"))
            } else if rest.starts_with("@class(") || rest.starts_with("@style(") {
                self.styled(call, cursor)
            } else {
                self.attribute(call, cursor, component)
            };
            cursor = argument.1;
            self.give(call, argument.0);
        };
        if let Some(element) = self.facts.calls.get_mut(call) {
            element.at = self.template.locate(at..end);
        }
        self.resume(end);
        // HTML reads `/>` as `>` where the element is no empty one.
        if !component {
            self.raw(name, end);
        }
        end
    }

    /// Reads what Blade compiles in the tag of an element that is no
    /// component at `at`, where it is no attribute: PHP, or a directive
    /// Blade knows. Answers where to go on.
    fn in_tag(&mut self, at: usize) -> Option<usize> {
        let rest = self.source.get(at..).unwrap_or_default();
        if rest.starts_with("<?php") || rest.starts_with("<?=") {
            self.text = at;
            return Some(self.inline_php(at));
        }
        let start = at.saturating_add(1);
        let name = rest
            .strip_prefix('@')
            .and_then(|_| self.source.get(start..self.word_end(start)))?;
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "class" | "style")
            || known::DIRECTIVES.binary_search(&lower.as_str()).is_err()
        {
            return None;
        }
        self.text = at;
        Some(self.directive(at))
    }

    /// Gives the element at `call` one more argument.
    fn give(&mut self, call: usize, argument: Argument) {
        if let Some(element) = self.facts.calls.get_mut(call) {
            element.arguments.push(argument);
        }
    }

    /// The place the next argument of the element at `call` has.
    fn next_index(&self, call: usize) -> usize {
        let element = self.facts.calls.get(call);
        element.map_or(0, |element| element.arguments.len())
    }

    /// Where `text` is next, from `at`, all of it before `end`.
    fn find_before(&self, at: usize, end: usize, text: &str) -> Option<usize> {
        Some(at.saturating_add(self.source.get(at..end)?.find(text)?))
    }

    /// The first byte from `at` for which `stop` answers yes, or the end.
    fn until(&self, at: usize, stop: impl Fn(u8) -> bool) -> usize {
        let rest = self.source.as_bytes().get(at..).unwrap_or_default();
        let found = rest.iter().position(|byte| stop(*byte));
        at.saturating_add(found.unwrap_or(rest.len()))
    }

    /// Reads an echo that `marks` open and close in a tag at `at`: what it
    /// is, spread over the attributes. Answers the argument and the byte
    /// after it.
    fn bag(&mut self, call: usize, at: usize, (open, close): (&str, &str)) -> (Argument, usize) {
        let start = at.saturating_add(open.len());
        let (end, after) = match self.find(start, close) {
            Some(end) => (end, end.saturating_add(close.len())),
            None => (self.source.len(), self.unclosed(at..start, "echo")),
        };
        let argument = Argument {
            name: None,
            value: self.bound(call, start..end, false),
            spread: true,
        };
        (argument, after)
    }

    /// Reads `@class(…)` or `@style(…)` in a tag at `at`.
    fn styled(&mut self, call: usize, at: usize) -> (Argument, usize) {
        let name = self
            .source
            .get(at.saturating_add(1)..at.saturating_add(6))
            .unwrap_or_default()
            .to_owned();
        let open = at.saturating_add(6);
        let close = closing(self.source, open);
        let (end, after) = match close {
            Some(close) => (close, close.saturating_add(1)),
            None => (
                self.source.len(),
                self.unclosed(open..open.saturating_add(1), "directive"),
            ),
        };
        let argument = Argument {
            name: Some(name),
            value: self.bound(call, open.saturating_add(1)..end, false),
            spread: false,
        };
        (argument, after)
    }

    /// Reads an attribute at `start`, of a component where `component`
    /// says so.
    fn attribute(&mut self, call: usize, start: usize, component: bool) -> (Argument, usize) {
        let ends = |byte| blank(byte) || matches!(byte, b'=' | b'>' | b'/');
        let named = self.until(start.saturating_add(1), ends);
        let name = self.source.get(start..named).unwrap_or_default();
        let equals = self.until(named, |byte| !blank(byte));
        let (value, end) = if self.source.as_bytes().get(equals) == Some(&b'=') {
            let first = self.until(equals.saturating_add(1), |byte| !blank(byte));
            if let Some(&quote @ (b'"' | b'\'')) = self.source.as_bytes().get(first) {
                let close = self.until(first.saturating_add(1), |byte| byte == quote);
                let after = close.saturating_add(1).min(self.source.len());
                (Some((first..after, first.saturating_add(1)..close)), after)
            } else {
                let stop = self.until(first, |byte| blank(byte) || byte == b'>');
                (Some((first..stop, first..stop)), stop)
            }
        } else {
            (None, named)
        };
        let argument = if !component {
            self.plain(call, name, start..named, value)
        } else if let Some(written) = name.strip_prefix("::") {
            self.plain(call, &format!(":{written}"), start..named, value)
        } else if let Some(bound) = name.strip_prefix(':') {
            match value {
                Some((_, inner)) => Argument {
                    name: Some(bound.to_owned()),
                    value: self.bound(call, inner, false),
                    spread: false,
                },
                None => match bound.strip_prefix('$') {
                    Some(variable) => Argument {
                        name: Some(variable.to_owned()),
                        value: self.bound(call, start.saturating_add(1)..named, false),
                        spread: false,
                    },
                    None => self.plain(call, bound, start..named, None),
                },
            }
        } else {
            self.plain(call, name, start..named, value)
        };
        (argument, end)
    }

    /// An attribute that is no PHP, named `name` at `named`, with its value
    /// with and without its quotes, where it has one.
    fn plain(
        &mut self,
        call: usize,
        name: &str,
        named: Range<usize>,
        value: Option<(Range<usize>, Range<usize>)>,
    ) -> Argument {
        let value = match value {
            // Without a value, it says that something is so.
            None => Value {
                at: self.template.locate(named),
                kind: Kind::Boolean(true),
            },
            Some((whole, inner)) => {
                let written = self.source.get(inner.clone()).unwrap_or_default();
                if written.contains("{{") {
                    self.joined(call, whole, inner)
                } else {
                    let quote = match self.source.as_bytes().get(whole.start) {
                        Some(b'"') => Quote::Double,
                        Some(b'\'') => Quote::Single,
                        _ => Quote::Bare,
                    };
                    let text = Text::of(written, quote);
                    let at = self.template.locate(whole);
                    let index = self.next_index(call);
                    let place = Place::of(Position::Argument { call, index });
                    self.facts
                        .strings
                        .push(place.literal(text.clone(), at, None));
                    Value {
                        at,
                        kind: Kind::Text(text),
                    }
                }
            }
        };
        Argument {
            name: Some(name.to_owned()),
            value,
            spread: false,
        }
    }

    /// An attribute's value that is text with echoes in it, which Blade joins
    /// into one. What an echo joins is taken in.
    fn joined(&mut self, call: usize, whole: Range<usize>, inner: Range<usize>) -> Value {
        let index = self.next_index(call);
        let place = Place::of(Position::Argument { call, index }).part();
        let mut parts = Vec::new();
        let mut at = inner.start;
        while at < inner.end {
            let open = self.find_before(at, inner.end, "{{");
            let close =
                open.and_then(|open| self.find_before(open.saturating_add(2), inner.end, "}}"));
            let (shown, next) = match (open, close) {
                (Some(open), Some(close)) => (at..open, Some(open.saturating_add(2)..close)),
                _ => (at..inner.end, None),
            };
            if !shown.is_empty() {
                let written = self.source.get(shown.clone()).unwrap_or_default();
                let at = self.template.locate(shown);
                let shown = Text::of(written, Quote::Bare);
                self.facts
                    .strings
                    .push(place.literal(shown.clone(), at, None));
                parts.push(Value {
                    at,
                    kind: Kind::Text(shown),
                });
            }
            at = match next {
                Some(code) => {
                    let after = code.end.saturating_add(2);
                    match self.bound(call, code, true) {
                        Value {
                            kind: Kind::Joined(more),
                            ..
                        } => parts.extend(more),
                        value => parts.push(value),
                    }
                    after
                }
                None => inner.end,
            };
        }
        Value {
            at: self.template.locate(whole),
            kind: Kind::Joined(parts),
        }
    }

    /// What the PHP at `code` is, as the argument the element at `call` is
    /// given next. With `partial`, it is part of that argument.
    fn bound(&mut self, call: usize, code: Range<usize>, partial: bool) -> Value {
        let index = self.next_index(call);
        let part = self.php(code.clone(), "<?php __blade((", "));?>");
        let target = Target {
            call,
            index: Some(index),
            partial,
        };
        let given = self.merge(part, Some(target));
        let value = given.and_then(|given| given.into_iter().next());
        // The parser makes a call of whatever the marker is given.
        let unread = Value {
            at: self.template.locate(code),
            kind: Kind::Other,
        };
        value.map_or(unread, |given| given.value)
    }
}
