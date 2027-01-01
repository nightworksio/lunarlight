//! How a document is written, for what is added to it, and how a value of
//! its own is written, compact or over lines.
//!
//! A value added to a file kept by hand should look as if its author had
//! written it: on its own line where the members are, indented as theirs
//! are, with the colon spaced as theirs is, and with the characters its
//! strings escape escaped. Each of these is read from the file, and the
//! caller's [`Options`] are used only where the file shows nothing. A value
//! written on its own is written in one of two styles: [`Style::compact`],
//! or [`Style::indented`] over lines.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::new::New;
use crate::{Indent, LineEnd, Options};

/// What a document shows of how it writes its strings, gathered as it is
/// read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marks {
    /// How the characters beyond ASCII are written.
    wide: Seen,
    /// The ASCII punctuation written as itself, a bit for each.
    raw: u128,
    /// The ASCII punctuation written as an escape, a bit for each.
    escaped: u128,
    /// `/` is written `\/`.
    short_slash: bool,
    /// The case of the hexadecimal digits of `\u` escapes.
    case: Case,
}

/// Whether a kind of character is written as itself, and whether as an
/// escape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Seen {
    raw: bool,
    escaped: bool,
}

/// Whether a `\u` escape has a hexadecimal digit in upper case, and whether
/// one has one in lower case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Case {
    upper: bool,
    lower: bool,
}

/// The bit of `byte` in a set of ASCII punctuation, or none for what is no
/// punctuation. `"` and `\` are left out: they are always escaped.
fn punctuation(byte: u8) -> u128 {
    if byte.is_ascii_punctuation() && byte != b'"' && byte != b'\\' {
        1 << byte
    } else {
        0
    }
}

/// `character` as its byte, where it is ASCII.
fn ascii(character: char) -> Option<u8> {
    u8::try_from(character).ok().filter(u8::is_ascii)
}

impl Marks {
    /// A byte of a string written as it is.
    pub(crate) fn raw(&mut self, byte: u8) {
        self.wide.raw |= !byte.is_ascii();
        self.raw |= punctuation(byte);
    }

    /// A character of a string written as an escape: `\/` when `short`.
    pub(crate) fn escaped(&mut self, character: char, short: bool) {
        self.wide.escaped |= !character.is_ascii();
        self.short_slash |= short;
        if let Some(byte) = ascii(character) {
            self.escaped |= punctuation(byte);
        }
    }

    /// A hexadecimal digit of a `\u` escape.
    pub(crate) fn hex(&mut self, digit: u8) {
        self.case.upper |= matches!(digit, b'A'..=b'F');
        self.case.lower |= matches!(digit, b'a'..=b'f');
    }
}

/// One thing a string shows of how its document writes strings, as
/// [`Marks`] has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sign {
    WideRaw,
    WideEscaped,
    Raw(u8),
    Escaped(u8),
    ShortSlash,
    Upper,
    Lower,
}

impl Marks {
    /// Each thing they show.
    fn signs(&self) -> impl Iterator<Item = Sign> {
        let marks = *self;
        let one = |shown: bool, sign| shown.then_some(sign);
        let ascii = |set: u128| (0..=127_u8).filter(move |byte| set & punctuation(*byte) != 0);
        [
            one(marks.wide.raw, Sign::WideRaw),
            one(marks.wide.escaped, Sign::WideEscaped),
            one(marks.short_slash, Sign::ShortSlash),
            one(marks.case.upper, Sign::Upper),
            one(marks.case.lower, Sign::Lower),
        ]
        .into_iter()
        .flatten()
        .chain(ascii(marks.raw).map(Sign::Raw))
        .chain(ascii(marks.escaped).map(Sign::Escaped))
    }

    /// Adds `sign` to what they show.
    fn show(&mut self, sign: Sign) {
        match sign {
            Sign::WideRaw => self.wide.raw = true,
            Sign::WideEscaped => self.wide.escaped = true,
            Sign::Raw(byte) => self.raw |= punctuation(byte),
            Sign::Escaped(byte) => self.escaped |= punctuation(byte),
            Sign::ShortSlash => self.short_slash = true,
            Sign::Upper => self.case.upper = true,
            Sign::Lower => self.case.lower = true,
        }
    }
}

/// What the strings of a text that is edited show, each thing with how many
/// strings show it, so that what the last of them showed goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Tally(BTreeMap<Sign, usize>);

impl Tally {
    /// Counts what one more string shows.
    pub(crate) fn add(&mut self, marks: &Marks) {
        for sign in marks.signs() {
            let count = self.0.entry(sign).or_default();
            *count = count.saturating_add(1);
        }
    }

    /// Counts what one of the strings showed no more.
    pub(crate) fn remove(&mut self, marks: &Marks) {
        for sign in marks.signs() {
            let count = self.0.remove(&sign).unwrap_or_default();
            if let Some(rest) = count.checked_sub(1).filter(|rest| *rest > 0) {
                self.0.insert(sign, rest);
            }
        }
    }

    /// What all of the strings show.
    pub(crate) fn marks(&self) -> Marks {
        let mut marks = Marks::default();
        for sign in self.0.keys() {
            marks.show(*sign);
        }
        marks
    }
}

/// What a document shows of how it writes what is between its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Shown<'t> {
    /// How its first line ends, where it has more than one.
    pub(crate) end: Option<LineEnd>,
    /// The space before the first member or element of the document's own
    /// value.
    pub(crate) space: Option<&'t str>,
    /// What is between the first key and its value, the colon included.
    pub(crate) colon: Option<&'t str>,
    /// What follows the first comma between members or elements that has
    /// no line end after it.
    pub(crate) comma: Option<&'t str>,
}

/// How a document writes what is between its values, and its strings.
///
/// It borrows the document's spaces and reads a line of one only where it
/// is asked for: a space may be as long as the text, and most edits write
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Style<'t> {
    /// The space before the first member or element of the document's own
    /// value, if it has one.
    space: Option<&'t str>,
    /// How a line ends where the document's own value has no member.
    end: LineEnd,
    /// What one object within another is indented with there.
    indent: Indent,
    /// What is between a key and its value, the colon included.
    pub(crate) colon: &'t str,
    /// What follows the first comma between members or elements on one
    /// line, for an object or array on one line that has no comma of its
    /// own to follow.
    pub(crate) comma: Option<&'t str>,
    /// Whether a character beyond ASCII is escaped as `\u`, as some
    /// encoders do by default.
    wide: bool,
    /// The ASCII punctuation that is escaped, such as `/`, or `<` and `>` in
    /// a file meant to sit in HTML.
    escape: u128,
    /// Whether `/` is escaped as `\/` rather than as `/`.
    short_slash: bool,
    /// Whether the digits of a `\u` escape are in upper case.
    upper: bool,
}

impl<'t> Style<'t> {
    /// The style of a document that shows `shown` and whose strings show
    /// `marks`.
    ///
    /// The layout is that of the first member or element of the document's
    /// own value, and the colon that of the first key in the document. A
    /// character is escaped where the document escapes it and never writes
    /// it as it is. What the document shows nothing of is as `options` say.
    pub(crate) fn of(shown: Shown<'t>, marks: &Marks, options: &Options) -> Self {
        Self {
            space: shown.space,
            end: shown.end.unwrap_or(options.line_end),
            indent: options.indent,
            colon: shown.colon.unwrap_or(": "),
            comma: shown.comma,
            wide: marks.wide.escaped && !marks.wide.raw,
            escape: marks.escaped & !marks.raw,
            short_slash: marks.short_slash,
            upper: marks.case.upper && !marks.case.lower,
        }
    }

    /// The style of compact JSON, as `JSON.stringify` writes it: no space
    /// anywhere, and only what JSON must escape escaped, the control
    /// characters with lower-case hex, so that a string is written as
    /// [`quoted`](crate::quoted) writes it.
    pub(crate) fn compact() -> Self {
        let shown = Shown {
            space: Some(""),
            colon: Some(":"),
            ..Shown::default()
        };
        Self::of(shown, &Marks::default(), &Options::new())
    }

    /// The style of JSON laid out over lines, as most tools write a file and
    /// `JSON.stringify` writes it with a space: each member and element on
    /// a line of its own that ends in `line_end`, `indent` for each level,
    /// `": "` after a key, and strings escaped as compact JSON escapes them.
    /// [`lead`](Self::lead) is what is before the members of the value
    /// written.
    pub(crate) fn indented(indent: Indent, line_end: LineEnd) -> Self {
        let options = Options::new().indent(indent).line_end(line_end);
        Self::of(Shown::default(), &Marks::default(), &options)
    }

    /// What is before the members of the document's own value: a line's
    /// end where they are on lines of their own, and nothing where the
    /// document is one line.
    pub(crate) fn lead(&self) -> &'t str {
        self.space
            .map_or(self.end.text(), |space| parts(line(space)).0)
    }

    /// What one object within another adds to that.
    fn indent(&self) -> Cow<'t, str> {
        self.space.map_or_else(
            || Cow::Owned(self.indent.text()),
            |space| Cow::Borrowed(parts(line(space)).1),
        )
    }

    /// What is before the members of an object or array added where `lead`
    /// is before its own.
    pub(crate) fn inside(&self, lead: &str) -> String {
        if lead.contains('\n') {
            [lead, &self.indent()].concat()
        } else {
            self.indent().into_owned()
        }
    }

    /// What is before the `}` or `]` of such an object or array.
    pub(crate) fn end<'l>(&self, lead: &'l str) -> Cow<'l, str>
    where
        't: 'l,
    {
        if lead.contains('\n') {
            Cow::Borrowed(lead)
        } else {
            self.indent()
        }
    }

    /// `text` as this document writes a string, with the quotes.
    pub(crate) fn quote(&self, text: &str) -> String {
        let mut quoted = String::with_capacity(text.len().saturating_add(2));
        self.quote_onto(text, &mut quoted);
        quoted
    }

    /// `text` as this document writes a string, onto `out`.
    pub(crate) fn quote_onto(&self, text: &str, out: &mut String) {
        out.push('"');
        self.escape(text, out);
        out.push('"');
    }

    /// `text` as this document writes the inside of a string, onto `out`.
    pub(crate) fn escape(&self, text: &str, out: &mut String) {
        for character in text.chars() {
            match character {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{8}' => out.push_str("\\b"),
                '\u{c}' => out.push_str("\\f"),
                '/' if self.short_slash && self.escape & punctuation(b'/') != 0 => {
                    out.push_str("\\/");
                }
                _ if u32::from(character) < 0x20 || self.escapes(character) => {
                    self.unicode(character, out);
                }
                _ => out.push(character),
            }
        }
    }

    /// Whether `character`, which JSON lets a string hold as it is, is
    /// escaped in this document.
    fn escapes(&self, character: char) -> bool {
        match ascii(character) {
            Some(byte) => self.escape & punctuation(byte) != 0,
            None => self.wide,
        }
    }

    /// `character` as `\u` escapes, two for one beyond the first plane.
    fn unicode(&self, character: char, out: &mut String) {
        for unit in character.encode_utf16(&mut [0; 2]) {
            // Writing onto a `String` never fails.
            let written = if self.upper {
                write!(out, "\\u{unit:04X}")
            } else {
                write!(out, "\\u{unit:04x}")
            };
            written.ok();
        }
    }

    /// `value` as this document writes it, where `lead` is before it, onto
    /// `out`.
    ///
    /// The value is the caller's and may nest as deep as it likes, so it is
    /// written with a list of what is open rather than a call for each
    /// level.
    pub(crate) fn spell(&self, value: &New<'_>, lead: &str, out: &mut String) {
        self.spell_within(value, lead, usize::MAX, out);
    }

    /// `value` written as [`spell`](Self::spell) writes it, but only until
    /// `out` passes `most` bytes.
    ///
    /// Each level is indented a step deeper than the one it is in, by as
    /// much as the document indents, so what a document of wide
    /// indentation is given grows with the square of how deep it nests:
    /// what passes the bytes a document may have is refused for them, so it
    /// is written no further.
    pub(crate) fn spell_within(&self, value: &New<'_>, lead: &str, most: usize, out: &mut String) {
        let mut open: Vec<Frame<'_, '_>> = self.start(value, lead, out).into_iter().collect();
        while let Some(frame) = open.last_mut() {
            if out.len() > most {
                return;
            }
            let next = match &mut frame.rest {
                Rest::Members(members) => members.next().map(|(key, value)| (Some(*key), value)),
                Rest::Items(items) => items.next().map(|value| (None, value)),
            };
            if let Some((key, value)) = next {
                let comma = !std::mem::replace(&mut frame.first, false);
                if comma {
                    out.push(',');
                }
                out.push_str(&frame.inside);
                if let Some(key) = key {
                    self.quote_onto(key, out);
                    out.push_str(self.colon);
                }
                let opened = self.start(value, &frame.inside, out);
                open.extend(opened);
            } else {
                out.push_str(&self.end(&frame.lead));
                out.push(frame.close);
                open.pop();
            }
        }
    }

    /// Writes a scalar whole, or opens an array or object and answers what
    /// is left of it.
    fn start<'n, 'v>(
        &self,
        value: &'n New<'v>,
        lead: &str,
        out: &mut String,
    ) -> Option<Frame<'n, 'v>> {
        let (rest, close) = match value {
            New::Array(items) if !items.is_empty() => (Rest::Items(items.iter()), ']'),
            New::Object(members) if !members.is_empty() => (Rest::Members(members.iter()), '}'),
            whole => {
                self.whole(whole, out);
                return None;
            }
        };
        out.push(if close == ']' { '[' } else { '{' });
        Some(Frame {
            rest,
            lead: lead.to_owned(),
            inside: self.inside(lead),
            first: true,
            close,
        })
    }

    /// Writes a value that opens nothing: a scalar, or an array or object
    /// with nothing in it.
    fn whole(&self, value: &New<'_>, out: &mut String) {
        match value {
            New::Null => out.push_str("null"),
            New::Bool(true) => out.push_str("true"),
            New::Bool(false) => out.push_str("false"),
            New::Number(number) => out.push_str(&number.written()),
            New::String(text) => self.quote_onto(text, out),
            New::Raw(text) => out.push_str(text),
            New::Array(_) => out.push_str("[]"),
            New::Object(_) => out.push_str("{}"),
        }
    }

    /// `value` within an object for each of `keys`, one within the other,
    /// where `lead` is before the outermost, onto `out`, written only until
    /// `out` passes `most` bytes, as [`spell_within`](Self::spell_within)
    /// writes it.
    pub(crate) fn chain(
        &self,
        keys: &[&str],
        value: &New<'_>,
        lead: &str,
        most: usize,
        out: &mut String,
    ) {
        let mut leads = Vec::with_capacity(keys.len());
        let mut lead = lead.to_owned();
        for key in keys {
            if out.len() > most {
                return;
            }
            let inside = self.inside(&lead);
            out.push('{');
            out.push_str(&inside);
            self.quote_onto(key, out);
            out.push_str(self.colon);
            leads.push(std::mem::replace(&mut lead, inside));
        }
        self.spell_within(value, &lead, most, out);
        for lead in leads.iter().rev() {
            out.push_str(&self.end(lead));
            out.push('}');
        }
    }
}

/// An array or object that [`Style::spell`] has opened.
struct Frame<'n, 'v> {
    rest: Rest<'n, 'v>,
    /// What is before it.
    lead: String,
    /// What is before each of its members or elements.
    inside: String,
    /// Whether none of them is written yet.
    first: bool,
    close: char,
}

/// What is left of an open array or object.
enum Rest<'n, 'v> {
    Members(std::slice::Iter<'n, (&'v str, New<'v>)>),
    Items(std::slice::Iter<'n, New<'v>>),
}

/// `space`, whose only line end is its first, as that line end and what
/// follows it.
fn parts(space: &str) -> (&str, &str) {
    space.split_at(space.rfind('\n').map_or(0, |at| at.saturating_add(1)))
}

/// The last line's end in `space` and what follows it, or all of `space`
/// where it has none, so that an empty line above a member is not repeated
/// above one that is added.
pub(crate) fn line(space: &str) -> &str {
    let Some(at) = space.rfind('\n') else {
        return space;
    };
    let from = at
        .checked_sub(1)
        .filter(|before| space.as_bytes().get(*before) == Some(&b'\r'))
        .unwrap_or(at);
    space.get(from..).unwrap_or(space)
}

#[cfg(test)]
mod tests;
