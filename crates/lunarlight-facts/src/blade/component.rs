//! The elements of a template, Blade's components among them:
//! `<x-alert type="error" :message="$text" />`, `<p class="note">`.
//!
//! An opening tag is an element whose arguments are its attributes, in
//! their order. Its name is written as the tag has it, `x-alert`. An echo
//! in the name of an element that is no component writes it when the page
//! is made, `<{{ $level }} class="a">`, so the element has no name: the
//! echo is read as one in the text is, and so is one in a closing tag.
//!
//! | Attribute | Argument |
//! |---|---|
//! | `name="text"` | `name`, the text |
//! | `name="a {{ $b }}"`, `name="a {!! $b !!}"` | `name`, joined of the text and the PHP |
//! | `name="a <?= $b ?>"` of an element | `name`, joined of the text and what the PHP echoes |
//! | `name="a @js($b)"` of an element | `name`, joined of the text and the call of the directive |
//! | `name` | `name`, `true` |
//! | `:name="php"` of a component | `name`, the PHP |
//! | `:$name` of a component | `name`, the variable `$name` |
//! | `::name="text"` of a component | `:name`, the text, which Blade writes out as it is |
//! | `{{ $attributes }}`, and `{!! … !!}` of an element | spread, the PHP |
//! | `@class([…])`, `@style([…])` | `class` or `style`, the PHP |
//!
//! Blade gives the attributes of an element that is no component to the
//! browser as they are written, so `:name` and `@click` are text there, for
//! a script of the page.
//!
//! It compiles a directive wherever one stands in such an element. In a value,
//! quoted or not, it is a part of what the value is joined of, as the text
//! around it is, and it ends by its parentheses: `text="@js(__("a"))"` is one
//! value, and so is an echo with the quote in it. `@@js(…)` and an address
//! are text. A directive Blade knows is read in the tag's own place too,
//! `<input @checked($on)>`, and so is PHP: they are no attributes.
//!
//! The attributes of a component are taken before any directive is compiled,
//! so one in a value there is text, and only an echo is PHP. `<?= $b ?>` is
//! text there too, as Blade writes the value into a string of PHP; where the
//! component is a view without a class, what it writes is no PHP at all and
//! the template does not run. `<?php echo $b; ?>` is an echo where it is
//! written just so, since that is what Blade compiles its own echoes to. This
//! is `ComponentTagCompiler`'s way in Laravel 9 to 13.

use std::ops::Range;

use super::code::{self, closing};
use super::{Reader, Target, known};
use crate::markup::blank;
use crate::place::Place;
use crate::{Argument, Call, CallKind, Facts, Kind, Position, Quote, Reason, Text, Value};

/// What is at a place in the value of an attribute.
enum Written {
    /// Text, at least up to this byte.
    Text(usize),
    /// What Blade compiles, up to this byte, and the values it gives.
    Blade(usize, Vec<Value>),
}

impl Reader<'_> {
    /// Reads the opening tag of an element at `at`, a component's where
    /// `component` says so.
    pub(super) fn element(&mut self, at: usize, component: bool) -> usize {
        self.shown(at);
        // The element is kept before an echo in its name is read, so it
        // comes before the echo's calls, as its tag comes before them. Where
        // it is written is known once its tag ends.
        self.facts.calls.push(Call {
            kind: CallKind::Element,
            name: None,
            on: None,
            arguments: Vec::new(),
            at: self.template.locate(at..at),
            within: None,
        });
        let call = self.facts.calls.len().saturating_sub(1);
        // Blade finds a component by a name it writes out, and compiles an
        // echo in another's.
        let (named, echoed) = if component {
            // The `<` ends no name, so the name is read from it.
            let ends = |byte| blank(byte) || matches!(byte, b'>' | b'/');
            (self.until(at, ends), false)
        } else {
            self.tag_name(at.saturating_add(1))
        };
        // A name an echo writes, or one that never closes, is known only
        // when the page is made.
        let name = self
            .source
            .get(at.saturating_add(1)..named)
            .filter(|name| !echoed && !name.is_empty());
        if let Some(element) = self.facts.calls.get_mut(call) {
            element.name = name.map(str::to_owned);
        }
        let mut cursor = named;
        let end = loop {
            cursor = self.until(cursor, |byte| !blank(byte));
            let rest = self.source.get(cursor..).unwrap_or_default();
            if rest.is_empty() {
                break self.unclosed(at..named, Reason::UnclosedTag);
            } else if rest.starts_with('>') {
                break cursor.saturating_add(1);
            } else if rest.starts_with("/>") {
                break cursor.saturating_add(2);
            }
            if let Some(after) = self.in_tag(cursor, component) {
                cursor = after.max(cursor.saturating_add(1));
                continue;
            }
            let argument = if rest.starts_with("{{") {
                self.bag(call, cursor, ("{{", "}}"))
            } else if rest.starts_with("{!!") && !component {
                self.bag(call, cursor, ("{!!", "!!}"))
            } else if let Some(open) = self.style(cursor) {
                self.styled(call, cursor, open)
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
        if let Some(name) = name.filter(|_| !component) {
            self.raw(name, end);
        }
        end
    }

    /// Where the name of a tag that starts at `start` ends, and whether an
    /// echo writes some of it. Blade compiles an echo there as it does
    /// anywhere else, so each one's PHP is read as an echo's is; one that is
    /// never closed ends the name, and is read where the tag goes on.
    pub(super) fn tag_name(&mut self, start: usize) -> (usize, bool) {
        let mut at = start;
        let mut echoed = false;
        loop {
            at = self.until(at, |byte| blank(byte) || matches!(byte, b'>' | b'/' | b'{'));
            let rest = self.source.get(at..).unwrap_or_default();
            let marks = [("{{", "}}"), ("{!!", "!!}")].into_iter();
            let mut marks = marks.filter(|(open, _)| rest.starts_with(open));
            let Some((open, close)) = marks.next().filter(|_| !rest.starts_with("{{--")) else {
                if rest.starts_with('{') {
                    // A brace alone is a part of the name.
                    at = at.saturating_add(1);
                    continue;
                }
                return (at, echoed);
            };
            let inner = at.saturating_add(open.len());
            let Some(end) = self.find(inner, close) else {
                return (at, echoed);
            };
            let part = self.php(inner..end, "<?php echo ", "?>");
            self.merge(part, None);
            echoed = true;
            at = end.saturating_add(close.len());
        }
    }

    /// Reads what Blade compiles in a tag at `at`, where it is no attribute:
    /// PHP, or a directive Blade knows. Answers where to go on.
    ///
    /// Blade finds no component in a tag that holds PHP or a directive with
    /// arguments, `<x-input @checked($on)>`, so it compiles them there as it
    /// does in any other. Without arguments, the directive is an attribute.
    fn in_tag(&mut self, at: usize, component: bool) -> Option<usize> {
        let rest = self.source.get(at..).unwrap_or_default();
        if code::opens(rest) {
            self.text = at;
            return Some(self.inline_php(at));
        }
        let start = at.saturating_add(1);
        let name = rest
            .strip_prefix('@')
            .and_then(|_| self.source.get(start..self.word_end(start)))?;
        let lower = name.to_ascii_lowercase();
        let end = start.saturating_add(name.len());
        if matches!(lower.as_str(), "class" | "style")
            || (component && self.arguments_at(end).is_none())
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
            None => (
                self.source.len(),
                self.unclosed(at..start, Reason::UnclosedEcho),
            ),
        };
        let argument = Argument {
            name: None,
            value: self.bound(call, start..end, false),
            spread: true,
        };
        (argument, after)
    }

    /// The `(` of the arguments of a directive whose name ends at `end`.
    fn arguments_at(&self, end: usize) -> Option<usize> {
        let open = end.saturating_add(self.blank_end(end));
        (self.source.as_bytes().get(open) == Some(&b'(')).then_some(open)
    }

    /// The `(` of the `@class(…)` or `@style(…)` at `at`, where one is.
    fn style(&self, at: usize) -> Option<usize> {
        let rest = self.source.get(at..).unwrap_or_default();
        let named = ["@class", "@style"]
            .iter()
            .find(|name| rest.starts_with(**name))?;
        self.arguments_at(at.saturating_add(named.len()))
    }

    /// Reads `@class(…)` or `@style(…)` in a tag at `at`, whose arguments
    /// start at `open`.
    fn styled(&mut self, call: usize, at: usize, open: usize) -> (Argument, usize) {
        let name = self
            .source
            .get(at.saturating_add(1)..at.saturating_add(6))
            .unwrap_or_default()
            .to_owned();
        let close = closing(self.source, open);
        let (end, after) = match close {
            Some(close) => (close, close.saturating_add(1)),
            None => (
                self.source.len(),
                self.unclosed(open..open.saturating_add(1), Reason::UnclosedDirective),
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
        let written = self.source.get(start..named).unwrap_or_default();
        let unmarked = written.strip_prefix(':').filter(|_| component);
        let bound = unmarked.filter(|name| !name.starts_with(':'));
        let mut name = unmarked.unwrap_or(written);
        let equals = self.until(named, |byte| !blank(byte));
        let (value, end) = if self.source.as_bytes().get(equals) == Some(&b'=') {
            let first = self.until(equals.saturating_add(1), |byte| !blank(byte));
            if bound.is_some() {
                let (start, ends) = self.opened(first);
                let end = self.until(start, ends);
                let after = self.closed(first, end);
                (self.bound(call, start..end, false), after)
            } else {
                self.value(call, first, component)
            }
        } else if let Some(variable) = bound.and_then(|name| name.strip_prefix('$')) {
            name = variable;
            let code = start.saturating_add(1)..named;
            (self.bound(call, code, false), named)
        } else {
            // Without a value, it says that something is so.
            let value = Value {
                at: self.template.locate(start..named),
                kind: Kind::Boolean(true),
            };
            (value, named)
        };
        let argument = Argument {
            name: Some(name.to_owned()),
            value,
            spread: false,
        };
        (argument, end)
    }

    /// The quote at `first`, where the value of an attribute starts, if it is
    /// written in quotes.
    fn quote(&self, first: usize) -> Option<u8> {
        let byte = self.source.as_bytes().get(first).copied();
        byte.filter(|byte| matches!(byte, b'"' | b'\''))
    }

    /// Where the text of the value at `first` starts, after its quote, and
    /// which byte ends it: the same quote, or without one a blank or the `>`
    /// of the tag.
    fn opened(&self, first: usize) -> (usize, impl Fn(u8) -> bool + Copy + use<>) {
        let quote = self.quote(first);
        let start = first.saturating_add(usize::from(quote.is_some()));
        let ends = move |byte: u8| match quote {
            Some(quote) => byte == quote,
            None => blank(byte) || byte == b'>',
        };
        (start, ends)
    }

    /// The byte after the value at `first` whose text ends at `end`.
    fn closed(&self, first: usize, end: usize) -> usize {
        let quote = usize::from(self.quote(first).is_some());
        end.saturating_add(quote).min(self.source.len())
    }

    /// Reads the value at `first` of an attribute that is no PHP itself: text,
    /// or text joined with what Blade writes in it. Answers the value and the
    /// byte after it.
    ///
    /// Blade compiles an element's tag as it does any text, so what it writes
    /// there may hold the quote around the value. It finds a component's tag
    /// by a pattern whose values end at their quote.
    fn value(&mut self, call: usize, first: usize, component: bool) -> (Value, usize) {
        let (start, ends) = self.opened(first);
        // The pattern of a component's tag has no `<` in a value without
        // quotes, so a tag with PHP in one is no component's.
        let rest = self.source.get(start..).unwrap_or_default();
        let component = component && (start > first || !code::opens(rest));
        let limit = if component {
            self.until(start, ends)
        } else {
            self.source.len()
        };
        let mut parts = None;
        let (mut text, mut at) = (start, start);
        let end = loop {
            at = self.until(at, |byte| ends(byte) || matches!(byte, b'{' | b'@' | b'<'));
            let byte = self.source.as_bytes().get(at);
            if byte.is_none_or(|byte| ends(*byte)) {
                break at;
            }
            let before = self.facts.strings.len();
            match self.written(call, at, limit, component) {
                Written::Text(after) => at = after,
                Written::Blade(after, values) => {
                    let parts = parts.get_or_insert_with(Vec::new);
                    parts.extend(self.part(call, text..at, before));
                    parts.extend(values);
                    (text, at) = (after, after);
                }
            }
        };
        let after = self.closed(first, end);
        let at = self.template.locate(first..after);
        let kind = if let Some(mut parts) = parts {
            let last = self.facts.strings.len();
            parts.extend(self.part(call, text..end, last));
            Kind::Joined(parts)
        } else {
            let quote = match self.quote(first) {
                Some(b'"') => Quote::Double,
                Some(_) => Quote::Single,
                None => Quote::Bare,
            };
            let written = self.source.get(start..end).unwrap_or_default();
            let text = Text::of(written, quote);
            let index = self.next_index(call);
            let place = Place::of(Position::Argument { call, index });
            self.facts
                .strings
                .push(place.literal(text.clone(), at, None));
            Kind::Text(text)
        };
        (Value { at, kind }, after)
    }

    /// Keeps the text at `text`, a part of the value the element at `call` is
    /// given next, among the literals at `before`: ahead of those of what
    /// comes after it in the template. Nothing where it is empty.
    fn part(&mut self, call: usize, text: Range<usize>, before: usize) -> Option<Value> {
        if text.is_empty() {
            return None;
        }
        let written = self.source.get(text.clone()).unwrap_or_default();
        let shown = Text::of(written, Quote::Bare);
        let at = self.template.locate(text);
        let index = self.next_index(call);
        let place = Place::of(Position::Argument { call, index }).part();
        self.facts
            .strings
            .insert(before, place.literal(shown.clone(), at, None));
        Some(Value {
            at,
            kind: Kind::Text(shown),
        })
    }

    /// Reads what is at `at` in the value the element at `call` is given next,
    /// where a `{`, an `@` or a `<` is. An echo ends before `limit`.
    fn written(&mut self, call: usize, at: usize, limit: usize, component: bool) -> Written {
        let rest = self.source.get(at..).unwrap_or_default();
        let next = at.saturating_add(1);
        for (open, close) in [("{{", "}}"), ("{!!", "!!}")] {
            let start = at.saturating_add(open.len());
            if rest.starts_with(open) {
                let end = self.next_close(start, close);
                let after = end.map(|end| (end, end.saturating_add(close.len())));
                return match after.filter(|(_, after)| *after <= limit) {
                    Some((end, after)) => {
                        let value = self.bound(call, start..end, true);
                        Written::Blade(after, value.parts())
                    }
                    None => Written::Text(start),
                };
            }
            // Blade writes an echo after an `@` out as it is.
            let escaped = rest.strip_prefix('@');
            if escaped.is_some_and(|rest| rest.starts_with(open)) {
                return Written::Text(start.saturating_add(1));
            }
        }
        if code::opens(rest) {
            return self.echoing(call, at, limit, component);
        }
        // A component's attributes are taken before a directive is compiled.
        if component || !rest.starts_with('@') {
            return Written::Text(next);
        }
        if rest.starts_with("@@") {
            return Written::Text(self.doubled(at));
        }
        if at < self.plain || self.word(at.wrapping_sub(1)) {
            return Written::Text(next);
        }
        let name = self.source.get(next..self.word_end(next));
        if name.is_some_and(|name| name.eq_ignore_ascii_case("verbatim")) {
            let close = "@endverbatim";
            let end = self.next_close(next, close);
            return Written::Text(end.map_or(next, |end| end.saturating_add(close.len())));
        }
        let calls = self.facts.calls.len();
        self.text = at;
        let after = self.directive(at).max(next);
        // A directive that is read has the text go on after it.
        if self.text == at {
            return Written::Text(after);
        }
        let called = self.facts.calls.get(calls);
        let called = called.filter(|call| call.kind == CallKind::Directive);
        let value = called.map(|call| Value {
            at: call.at,
            kind: Kind::Call,
        });
        Written::Blade(after, value.into_iter().collect())
    }

    /// Reads the block of PHP at `at` in the value the element at `call` is
    /// given next: the value it echoes, or one of no kind where it echoes
    /// none, or more than one.
    ///
    /// Blade writes a component's attributes as PHP of its own, where a block
    /// is text in a string. It takes its own echoes out of that string by the
    /// text it compiles them to, and so any other written just so.
    fn echoing(&mut self, call: usize, at: usize, limit: usize, component: bool) -> Written {
        if component {
            let (open, close) = ("<?php echo ", "; ?>");
            let rest = self.source.get(at..).unwrap_or_default();
            let start = at.saturating_add(open.len());
            let end = rest
                .starts_with(open)
                .then(|| self.next_close(start, close));
            let after = end.flatten();
            let after = after.map(|end| (end, end.saturating_add(close.len())));
            return match after.filter(|(_, after)| *after <= limit) {
                Some((end, after)) => {
                    let value = self.bound(call, start..end, true);
                    Written::Blade(after, value.parts())
                }
                None => Written::Text(at.saturating_add(1)),
            };
        }
        let after = code::closed(self.source, at).unwrap_or(self.source.len());
        if let Some(echoed) = self.echoed(at..after) {
            // A line end closes a comment at the end of what is echoed.
            let part = self.php(echoed.clone(), "<?php __blade((", "\n));?>");
            if part.errors.is_empty() {
                let value = self.given_next(call, part, echoed, true);
                return Written::Blade(after, value.parts());
            }
        }
        self.block(at..after);
        let value = Value {
            at: self.template.locate(at..after),
            kind: Kind::Other,
        };
        Written::Blade(after, vec![value])
    }

    /// What the block of PHP at `block` echoes, where that is all it does. It
    /// is nothing where nothing follows the `echo`, which PHP does not read.
    fn echoed(&self, block: Range<usize>) -> Option<Range<usize>> {
        let written = self.source.get(block.clone())?;
        let written = written.strip_suffix("?>").unwrap_or(written);
        let code = if let Some(code) = written.strip_prefix("<?=") {
            code
        } else {
            let code = written.get("<?php".len()..)?.trim_ascii_start();
            let (echo, code) = code.split_at_checked("echo".len())?;
            let named = echo.eq_ignore_ascii_case("echo");
            let goes_on = code.starts_with(|byte: char| byte == '_' || byte.is_alphanumeric());
            (named && !goes_on).then_some(code)?
        };
        let end = written.trim_end_matches(|byte: char| byte == ';' || byte.is_ascii_whitespace());
        let start = written.len().saturating_sub(code.len());
        let at = |byte: usize| block.start.saturating_add(byte);
        Some(at(start)..at(end.len()))
    }

    /// What the PHP at `code` is, as the argument the element at `call` is
    /// given next. With `partial`, it is part of that argument.
    fn bound(&mut self, call: usize, code: Range<usize>, partial: bool) -> Value {
        let part = self.php(code.clone(), "<?php __blade((", "));?>");
        self.given_next(call, part, code, partial)
    }

    /// Keeps the facts of `part`, the PHP at `code`, and answers what it is as
    /// [`bound`](Self::bound) does.
    fn given_next(&mut self, call: usize, part: Facts, code: Range<usize>, partial: bool) -> Value {
        let index = self.next_index(call);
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
