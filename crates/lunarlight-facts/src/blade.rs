//! Reading Blade, the templates of Laravel.
//!
//! A template is text with Blade's own syntax in places, and PHP in some of
//! those. A scanner finds the places, and each one is read by the [`php`]
//! reader, written as the PHP that Blade makes of it. Every
//! location is taken back to the template, so a fact is where the template
//! has it.
//!
//! | In the template | Gives |
//! |---|---|
//! | text between tags | an [`Output`](crate::Position::Output) literal, unless it is blank |
//! | `{{ e }}`, `{!! e !!}` | what `echo e;` gives |
//! | `@name(…)` | a [`Directive`](crate::CallKind::Directive) call with the arguments |
//! | `@name` | a directive without arguments, where Blade has one by that name |
//! | `@foreach(list as …)`, `@forelse(…)` | a directive whose argument is the list, and the variables after `as` as bindings |
//! | `@for(…)` | a directive without arguments, and what the loop's three parts give |
//! | `@php … @endphp`, `@php(…)` | what the PHP gives |
//! | `<?php … ?>`, `<?= … ?>` | what the PHP gives |
//! | `<name …>`, `<x-name …>` | an [`Element`](crate::CallKind::Element) call, with its attributes |
//! | `{{-- … --}}`, `<!-- … -->` | a [`Markup`](crate::CommentKind::Markup) comment |
//! | `</name …>`, `<!DOCTYPE …>` | nothing |
//! | what a `<script>` or a `<style>` holds | nothing |
//! | the HTML of `@verbatim … @endverbatim` | what HTML gives above, and its echoes and directives text |
//! | `@{{ … }}`, `@@name` | text |
//!
//! It is read as `BladeCompiler` of Laravel 9 to 13 compiles it, up to
//! 13.49.0: the tags of components first, and then the directives and the
//! echoes of the whole template, which knows nothing of HTML. So a directive
//! in the attribute of an element is one, and one in a component's is text.
//!
//! Blade takes a comment out of a template before it reads the rest, so one
//! gives nothing but itself wherever it stands: between the attributes of a
//! component, in an echo or in a string too. Only the text of `@verbatim`
//! and the PHP of `@php` keep theirs. What is read around a comment is where
//! the template has it, comment and all.
//!
//! A comment of HTML is the browser's, so Blade's syntax in it is read, as
//! it is in a script and a style sheet, and what is no syntax of Blade's
//! there is no text a person reads.
//!
//! Blade compiles a directive it does not know into text. An application
//! registers its own, so an unknown `@name(…)` is read as a directive where
//! its arguments are PHP, and is text where they are not: the `@media (…)` of
//! a style sheet is text. Blade then writes the arguments out whole, so no
//! directive in them is read, and an echo in them is. Arguments that reach
//! further than a kilobyte are not searched for. An unknown `@name` without
//! arguments is text too.
//!
//! A block of PHP may be half of a statement that another block, or a
//! directive, opens or closes: `<?php if ($a): ?>`, `<?php } else { ?>`. Each
//! is read by itself, as if what it takes from the others were there, and what
//! PHP does not read of it then is an error. Whether the others do open or
//! close it is not told: an `endif` without an `if` is no error, and neither
//! is a `break` outside of a loop. What follows a closure that was given to a
//! call in another block, `<?php }, 'a'); ?>`, has no error at all, as the call
//! is not known. A string that is given to that call is
//! [`Other`](crate::Position::Other), as no call in the facts holds it.
//!
//! A `@` after a letter, a digit or `_` starts no directive, so an address is
//! text. Something that is opened and never closed is an error, and runs to
//! the end of the template.

mod code;
mod component;
mod halves;
mod known;
mod markup;
mod relocate;
mod template;
#[cfg(test)]
mod tests;

use std::ops::Range;

use self::code::closing;
use self::relocate::Origin;
use self::template::Template;
use crate::place::Place;
use crate::{Argument, Call, CallKind, Error, Facts, Piece, Position, Quote, Reason, Text, php};

/// The facts of a Blade template.
///
/// A template with errors answers with what could be read and the errors.
///
/// ```
/// use lunarlight_facts::{CallKind, Position, blade};
///
/// let source = "<h1 class=\"title\">{{ __('cart.title') }}</h1>\n<p>Pay now</p>\n@include('cart.lines', ['open' => true])";
/// let facts = blade::read(source);
///
/// let heading = &facts.calls[0];
/// assert_eq!((heading.kind, heading.name.as_deref()), (CallKind::Element, Some("h1")));
/// assert_eq!(heading.arguments[0].name.as_deref(), Some("class"));
///
/// let title = &facts.calls[1];
/// assert_eq!(title.name.as_deref(), Some("__"));
/// assert_eq!(title.at.text(source), Some("__('cart.title')"));
///
/// let include = &facts.calls[3];
/// assert_eq!((include.kind, include.name.as_deref()), (CallKind::Directive, Some("include")));
/// assert_eq!(include.arguments.len(), 2);
///
/// let shown = facts.strings.iter().find(|text| text.position == Position::Output);
/// assert_eq!(shown.and_then(|text| text.text.value()), Some("Pay now"));
/// ```
#[must_use]
pub fn read(source: &str) -> Facts {
    let template = Template::of(source);
    let mut reader = Reader::of(&template);
    let mut at = 0;
    while let Some(mark) = reader.mark(at) {
        // Past its mark in any case, so the marks bound the steps.
        at = reader.step(mark).max(mark.saturating_add(1));
    }
    reader.shown(reader.source.len());
    template.comments(&mut reader.facts);
    reader.facts.place_comments();
    reader.facts
}

/// The code of something that is opened and never closed.
const SYNTAX: &str = "syntax";

/// The code of the error that a `break` has in a block by itself, where the
/// loop around it is another block's or a directive's.
const ELSEWHERE: &str = "break-out-of-loop";

/// How far the arguments of a directive Blade does not know may reach. They
/// are searched for the parenthesis that closes them, and one that is never
/// closed is searched for again from each directive inside it.
const FURTHEST: usize = 1024;

/// The function a part of a template is the arguments of, in the PHP it is
/// read as. Its call is taken out of the facts, and its arguments are those
/// of the directive or the attribute that the part is.
const MARKER: &str = "__blade";

/// What has been read so far, and where the reading is.
struct Reader<'template> {
    /// The template, which knows where each part of its text is.
    template: &'template Template<'template>,
    /// Its text without comments, which every place below is in.
    source: &'template str,
    facts: Facts,
    /// Where the text starts that is being read.
    text: usize,
    /// Where directives are read again. Those before it are in the
    /// arguments of a directive Blade does not know, which it writes out
    /// whole.
    plain: usize,
    /// What closes an echo or a block: its text, the byte it was last
    /// searched for from, and where it is first after that, if anywhere.
    closes: Vec<(&'static str, usize, Option<usize>)>,
    /// What is no text, though Blade's syntax in it is read: the inside of
    /// a comment of HTML, a script or a style sheet.
    hidden: Range<usize>,
}

/// A directive with arguments.
struct Directive<'source> {
    /// Its name, as it is written.
    name: &'source str,
    /// Its name in lower case, as Blade knows it.
    lower: &'source str,
    /// Where its `@` is.
    at: usize,
    /// What is between its parentheses.
    inner: Range<usize>,
    /// Whether Blade knows it.
    known: bool,
}

/// What the call of [`MARKER`] in a part of a template stands for.
#[derive(Clone, Copy)]
struct Target {
    /// The call whose arguments it gives, by its place in the facts.
    call: usize,
    /// The argument each of its arguments is, or the same one as its own.
    index: Option<usize>,
    /// Whether what it is given is only part of that argument.
    partial: bool,
}

impl<'template> Reader<'template> {
    /// A reader that has read nothing of `template`.
    fn of(template: &'template Template<'template>) -> Self {
        Self {
            template,
            source: template.text(),
            facts: Facts::default(),
            text: 0,
            plain: 0,
            closes: Vec::new(),
            hidden: 0..0,
        }
    }

    /// Where Blade's syntax may start next, from `at`.
    fn mark(&self, at: usize) -> Option<usize> {
        Some(at.saturating_add(self.source.get(at..)?.find(['{', '@', '<'])?))
    }

    /// Reads what starts at `at`, and answers where to go on.
    fn step(&mut self, at: usize) -> usize {
        let rest = self.source.get(at..).unwrap_or_default();
        if rest.starts_with("{{--") {
            // The template is without the comments that are closed.
            self.shown(at);
            let end = self.unclosed(at..at.saturating_add(4), Reason::UnclosedComment);
            self.resume(end)
        } else if rest.starts_with("{{") {
            self.echo(at, "{{", "}}")
        } else if rest.starts_with("{!!") {
            self.echo(at, "{!!", "!!}")
        } else if rest.starts_with("@{{") {
            self.escaped(at, "@{{", "}}")
        } else if rest.starts_with("@{!!") {
            self.escaped(at, "@{!!", "!!}")
        } else if rest.starts_with("@@") {
            self.doubled(at)
        } else if rest.starts_with('@') && at >= self.plain && !self.word(at.wrapping_sub(1)) {
            self.directive(at)
        } else if code::opens(rest) {
            self.inline_php(at)
        } else if rest.starts_with("<x-") || rest.starts_with("<x:") {
            self.element(at, true)
        } else if rest.starts_with("</x-") || rest.starts_with("</x:") {
            self.closing_tag(at, 4)
        } else if self.hidden.contains(&at) {
            // The markup of a comment, a script or a style sheet is text.
            at.saturating_add(1)
        } else if rest.starts_with("<!--") {
            self.markup_comment(at)
        } else if rest.starts_with("<!") {
            self.declaration(at)
        } else if crate::markup::opens(rest, "</") || echo_named(rest, "</") {
            self.closing_tag(at, 2)
        } else if crate::markup::opens(rest, "<") || echo_named(rest, "<") {
            self.element(at, false)
        } else {
            at.saturating_add(1)
        }
    }

    /// Reads the PHP of `<?php … ?>` or `<?= … ?>` at `at`.
    fn inline_php(&mut self, at: usize) -> usize {
        self.shown(at);
        let end = code::closed(self.source, at).unwrap_or(self.source.len());
        self.block(at..end);
        self.resume(end)
    }

    /// Keeps the facts of the block of PHP at `block`, its tags in it.
    fn block(&mut self, block: Range<usize>) {
        let (code, written) = code::inside(self.source, block);
        self.half(code, written);
    }

    /// Keeps the facts of a block of PHP with `written` and `code` between its
    /// tags, which may be half of a statement that others open or close.
    fn half(&mut self, code: Range<usize>, written: &str) {
        let alone = self.php(code.clone(), &format!("<?php {written}"), "?>");
        if alone.errors.is_empty() {
            self.merge(alone, None);
            return;
        }
        let parts = halves::of(self.source.get(code.clone()).unwrap_or_default());
        let mut written = written;
        for part in parts {
            let start = code.start.saturating_add(part.code.start);
            let end = code.start.saturating_add(part.code.end);
            let before = format!("<?php {} {written}", part.before);
            // A line end closes a comment at the end of the block.
            let mut facts = self.php(start..end, &before, &format!("\n{}?>", part.after));
            // What a loop from before the block goes through is not in it.
            facts
                .bindings
                .retain(|binding| binding.at.start < binding.at.end);
            facts
                .errors
                .retain(|error| part.known && error.code != ELSEWHERE);
            if !part.known {
                halves::unnamed(&mut facts, start);
            }
            self.merge(facts, None);
            written = "";
        }
    }

    /// Keeps the text from where it starts up to `end`, but what is
    /// [`hidden`](Self::hidden), unless it is blank: on each side of a
    /// comment that was in it on its own.
    fn shown(&mut self, end: usize) {
        let hidden = self.hidden.clone();
        let before = self.text..end.min(hidden.start).max(self.text);
        let after = self.text.max(hidden.end)..end;
        for part in [before, after] {
            if !part.is_empty() {
                self.show(part);
            }
        }
    }

    /// Keeps the text at `part`, unless it is blank: on each side of a
    /// comment that was in it on its own.
    fn show(&mut self, part: Range<usize>) {
        for part in self.template.pieces(part) {
            let text = self.source.get(part.clone()).unwrap_or_default();
            let blank = |character: char| character.is_whitespace() || character == '\u{feff}';
            if !text.chars().all(blank) {
                let text = Text {
                    quote: Quote::Bare,
                    pieces: vec![Piece::Text(text.to_owned())],
                };
                let at = self.template.locate(part);
                let place = Place::of(Position::Output);
                self.facts.strings.push(place.literal(text, at, None));
            }
        }
    }

    /// Answers `end`, where the text starts again.
    fn resume(&mut self, end: usize) -> usize {
        self.text = end;
        end
    }

    /// Where `text` is next, from `at`.
    fn find(&self, at: usize, text: &str) -> Option<usize> {
        crate::location::next(self.source, at, text)
    }

    /// Whether the byte at `at` is one of a word.
    fn word(&self, at: usize) -> bool {
        let byte = self.source.as_bytes().get(at);
        byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    }

    /// The byte after the word that starts at `at`.
    fn word_end(&self, mut at: usize) -> usize {
        while self.word(at) {
            at = at.saturating_add(1);
        }
        at
    }

    /// Keeps that what `opening` opens is never closed, and answers the end
    /// of the template.
    fn unclosed(&mut self, opening: Range<usize>, reason: Reason) -> usize {
        self.facts.errors.push(Error {
            code: SYNTAX,
            reason,
            at: self.template.locate(opening),
        });
        self.source.len()
    }

    /// Where to go on after the `@@` at `at`: `@@if` is written out as `@if`,
    /// and before anything but a word the second may escape an echo.
    fn doubled(&self, at: usize) -> usize {
        let word = at.saturating_add(2);
        let end = self.word_end(word);
        if end > word {
            end
        } else {
            at.saturating_add(1)
        }
    }

    /// Where `close` is next, from `start`. What the last search for it found
    /// is kept, so that many openings before one close, or before none, are
    /// not each a search.
    fn next_close(&mut self, start: usize, close: &'static str) -> Option<usize> {
        let found = self.closes.iter().find(|(text, from, end)| {
            *text == close && *from <= start && end.is_none_or(|end| start <= end)
        });
        if let Some((.., end)) = found {
            return *end;
        }
        let end = self.find(start, close);
        self.closes.retain(|(text, ..)| *text != close);
        self.closes.push((close, start, end));
        end
    }

    /// Text that Blade writes out as it is, from `open` at `at` up to
    /// `close`. Without a close, the opening alone is text.
    fn escaped(&mut self, at: usize, open: &str, close: &'static str) -> usize {
        let start = at.saturating_add(open.len());
        self.next_close(start, close)
            .map_or(start, |end| end.saturating_add(close.len()))
    }

    /// Reads an echo that `open` opens at `at` and `close` closes.
    fn echo(&mut self, at: usize, open: &str, close: &str) -> usize {
        self.shown(at);
        let start = at.saturating_add(open.len());
        let (end, after) = match self.find(start, close) {
            Some(end) => (end, end.saturating_add(close.len())),
            None => (
                self.source.len(),
                self.unclosed(at..start, Reason::UnclosedEcho),
            ),
        };
        let part = self.php(start..end, "<?php echo ", "?>");
        self.merge(part, None);
        self.resume(after)
    }

    /// Reads a directive at `at`.
    fn directive(&mut self, at: usize) -> usize {
        let start = at.saturating_add(1);
        let mut end = self.word_end(start);
        if self
            .source
            .get(end..)
            .is_some_and(|rest| rest.starts_with("::"))
        {
            let more = self.word_end(end.saturating_add(2));
            if more > end.saturating_add(2) {
                end = more;
            }
        }
        let Some(name) = self.source.get(start..end).filter(|name| !name.is_empty()) else {
            return start;
        };
        let lower = name.to_ascii_lowercase();
        let known = known::DIRECTIVES.binary_search(&lower.as_str()).is_ok();
        let open = end.saturating_add(self.blank_end(end));
        let opened = self.source.as_bytes().get(open) == Some(&b'(');
        let reach = if known {
            self.source.len()
        } else {
            self.source
                .floor_char_boundary(open.saturating_add(FURTHEST))
        };
        let reached = self.source.get(..reach).unwrap_or_default();
        let close = opened.then(|| closing(reached, open));
        match (lower.as_str(), close) {
            ("verbatim", _) => self.verbatim(at, end),
            ("php", None) => self.php_block(at, end),
            (_, None) if known => {
                self.shown(at);
                self.called(name, at..end);
                self.resume(end)
            }
            (_, None | Some(None)) if !known => end,
            (_, close) => {
                let close = close.flatten();
                if close.is_none() {
                    self.unclosed(open..open.saturating_add(1), Reason::UnclosedDirective);
                }
                let inner = open.saturating_add(1)..close.unwrap_or(self.source.len());
                let directive = Directive {
                    name,
                    lower: &lower,
                    at,
                    inner,
                    known,
                };
                self.given(&directive)
            }
        }
    }

    /// The length of the spaces and tabs from `at`.
    fn blank_end(&self, at: usize) -> usize {
        let rest = self.source.get(at..).unwrap_or_default();
        rest.len()
            .saturating_sub(rest.trim_start_matches([' ', '\t']).len())
    }

    /// Reads a directive with arguments, and answers where to go on.
    fn given(&mut self, directive: &Directive<'_>) -> usize {
        let Directive {
            name, at, known, ..
        } = *directive;
        let inner = directive.inner.clone();
        let after = inner.end.saturating_add(1).min(self.source.len());
        let given = inner.start.saturating_sub(1)..after;
        let whole = at..after;
        match directive.lower {
            "php" => {
                self.shown(at);
                let part = self.php(given, "<?php ", ";?>");
                self.merge(part, None);
            }
            "for" => {
                self.shown(at);
                self.called(name, whole);
                let part = self.php(given, "<?php for", "{}?>");
                self.merge(part, None);
            }
            "foreach" | "forelse" => {
                self.shown(at);
                let call = self.called(name, whole);
                let split = self.each(inner.clone());
                let list = inner.start..split.unwrap_or(inner.end);
                let part = self.php(list, "<?php __blade(", ");?>");
                self.arguments(call, part);
                // Blade leaves a mistake in the variables to PHP, which
                // finds it when the template runs.
                if let Some(split) = split {
                    let variables = split.saturating_add("as".len())..inner.end;
                    let part = self.php(variables, "<?php foreach([] as ", "){}?>");
                    if part.errors.is_empty() {
                        self.merge(part, None);
                    }
                }
            }
            _ => {
                let part = self.php(given, "<?php __blade", ";?>");
                if !known && !part.errors.is_empty() {
                    // Its arguments are text, and an echo in them is read.
                    self.plain = after;
                    return inner.start;
                }
                self.shown(at);
                let call = self.called(name, whole);
                self.arguments(call, part);
            }
        }
        self.resume(after)
    }

    /// Where `as` is in the `list as item` of a loop at `inner`.
    fn each(&self, inner: Range<usize>) -> Option<usize> {
        code::each(self.source.get(..inner.end)?, inner.start)
    }

    /// Reads `@verbatim`, whose name ends at `end`, and the text up to
    /// `@endverbatim`: Blade writes it out as it is, so only its HTML is
    /// read, as a browser reads it.
    fn verbatim(&mut self, at: usize, end: usize) -> usize {
        self.shown(at);
        self.text = end;
        let close = "@endverbatim";
        let (stop, after) = match self.find(end, close) {
            Some(stop) => (stop, stop.saturating_add(close.len())),
            None => (
                self.source.len(),
                self.unclosed(at..end, Reason::UnclosedVerbatim),
            ),
        };
        // Only the text up to `@endverbatim` is read for a tag.
        let text = self.source.get(..stop).unwrap_or_default();
        let mut cursor = end;
        while let Some(open) = crate::location::next(text, cursor, "<") {
            // Past the `<` in any case, so the tags bound the steps.
            cursor = self.in_verbatim(open, stop).max(open.saturating_add(1));
        }
        self.shown(stop);
        self.resume(after)
    }

    /// Reads `@php`, whose name ends at `end`, and the PHP up to `@endphp`.
    fn php_block(&mut self, at: usize, end: usize) -> usize {
        self.shown(at);
        let close = "@endphp";
        let (stop, after) = match self.find(end, close) {
            Some(stop) => (stop, stop.saturating_add(close.len())),
            None => (
                self.source.len(),
                self.unclosed(at..end, Reason::UnclosedPhp),
            ),
        };
        self.half(end..stop, "");
        self.resume(after)
    }

    /// Keeps a directive called `name` at `at`, without arguments, and
    /// answers its place.
    fn called(&mut self, name: &str, at: Range<usize>) -> usize {
        self.facts.calls.push(Call {
            kind: CallKind::Directive,
            name: Some(name.to_owned()),
            on: None,
            arguments: Vec::new(),
            at: self.template.locate(at),
            within: None,
        });
        self.facts.calls.len().saturating_sub(1)
    }

    /// Keeps the facts of `part`, whose [`MARKER`] gives the arguments of
    /// the call at `call`.
    fn arguments(&mut self, call: usize, part: Facts) {
        let target = Target {
            call,
            index: None,
            partial: false,
        };
        let given = self.merge(part, Some(target));
        if let Some(called) = self.facts.calls.get_mut(call) {
            called.arguments = given.unwrap_or_default();
        }
    }

    /// The facts of the template's `part`, read as PHP with `before` and
    /// `after` around it, at their places in the template.
    fn php(&self, part: Range<usize>, before: &str, after: &str) -> Facts {
        let code = self.source.get(part.clone()).unwrap_or_default();
        let mut facts = php::read(&format!("{before}{code}{after}"));
        let origin = Origin {
            template: self.template,
            before: before.len(),
            part,
        };
        origin.facts(&mut facts);
        facts
    }

    /// Keeps the facts of a part of the template. Where its first call is
    /// one of [`MARKER`] and `target` says what that stands for, the call is
    /// left out, what was given to it is given to the target, and its
    /// arguments are the answer.
    fn merge(&mut self, mut part: Facts, target: Option<Target>) -> Option<Vec<Argument>> {
        relocate::shift(&mut part, self.facts.declarations.len());
        let marked = part.calls.first().is_some_and(|call| {
            call.kind == CallKind::Function && call.name.as_deref() == Some(MARKER)
        });
        let target = target.filter(|_| marked);
        let given = target.map(|_| part.calls.remove(0).arguments);
        let shift = usize::from(target.is_some());
        let calls = self.facts.calls.len();
        let attributes = self.facts.attributes.len();
        let declarations = self.facts.declarations.len();
        let within = |within: &mut Option<usize>| {
            *within = within.map(|place| place.saturating_add(declarations));
        };
        for declaration in &mut part.declarations {
            within(&mut declaration.within);
        }
        for call in &mut part.calls {
            within(&mut call.within);
        }
        for attribute in &mut part.attributes {
            within(&mut attribute.within);
        }
        for exit in &mut part.exits {
            within(&mut exit.within);
        }
        for binding in &mut part.bindings {
            within(&mut binding.within);
        }
        for literal in &mut part.strings {
            within(&mut literal.within);
            literal.position = match (literal.position, target) {
                (Position::Argument { call: 0, index }, Some(target)) => {
                    literal.partial |= target.partial;
                    let index = target.index.unwrap_or(index);
                    Position::Argument {
                        call: target.call,
                        index,
                    }
                }
                (Position::Argument { call, index }, _) => Position::Argument {
                    call: calls.saturating_add(call).saturating_sub(shift),
                    index,
                },
                (Position::Attribute { attribute, index }, _) => Position::Attribute {
                    attribute: attributes.saturating_add(attribute),
                    index,
                },
                (position, _) => position,
            };
        }
        let facts = &mut self.facts;
        facts.declarations.append(&mut part.declarations);
        facts.calls.append(&mut part.calls);
        facts.attributes.append(&mut part.attributes);
        facts.strings.append(&mut part.strings);
        facts.exits.append(&mut part.exits);
        facts.bindings.append(&mut part.bindings);
        facts.imports.append(&mut part.imports);
        facts.comments.append(&mut part.comments);
        facts.errors.append(&mut part.errors);
        given
    }
}

/// Whether `rest` starts with `prefix` and an echo: a tag whose name Blade
/// writes when the page is made, `<{{ $level }}>`. A comment is no echo.
fn echo_named(rest: &str, prefix: &str) -> bool {
    rest.strip_prefix(prefix).is_some_and(|name| {
        (name.starts_with("{{") && !name.starts_with("{{--")) || name.starts_with("{!!")
    })
}
