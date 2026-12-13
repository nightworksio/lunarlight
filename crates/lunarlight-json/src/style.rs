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

use crate::document::{Slot, What};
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

/// How a document writes what is between its values, and its strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Style {
    /// What is before the members of the document's own value: a line's
    /// end where they are on lines of their own, and nothing where the
    /// document is one line.
    pub(crate) lead: String,
    /// What one object within another adds to that.
    indent: String,
    /// What is between a key and its value, the colon included.
    pub(crate) colon: String,
    /// What follows the first comma between members or elements on one
    /// line, for an object or array on one line that has no comma of its
    /// own to follow.
    pub(crate) comma: Option<String>,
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

impl Style {
    /// The style of a document of `text` read into `nodes`.
    ///
    /// The layout is that of the first member or element of the document's
    /// own value, and the colon that of the first key in the document. A
    /// character is escaped where the document escapes it and never writes
    /// it as it is.
    pub(crate) fn of(
        text: &str,
        nodes: &[Slot],
        children: &[usize],
        marks: &Marks,
        options: &Options,
    ) -> Self {
        let end = if text.contains("\r\n") {
            "\r\n"
        } else if text.contains('\n') {
            "\n"
        } else {
            options.line_end.text()
        };
        let first = nodes
            .first()
            .and_then(|root| match &root.what {
                What::Object(range) | What::Array(range) => children.get(range.start),
                _ => None,
            })
            .and_then(|first| nodes.get(*first));
        let (lead, indent) = match first {
            Some(first) => {
                let space = line(text.get(first.gap..first.start()).unwrap_or_default());
                match space.rfind('\n') {
                    Some(at) => space.split_at(at.saturating_add(1)),
                    None => ("", space),
                }
            }
            None => (end, ""),
        };
        let indent = if first.is_some() {
            indent.to_owned()
        } else {
            options.indent.text()
        };
        let colon = nodes.iter().find_map(|node| {
            let key = node.key.as_ref()?;
            text.get(key.span.end..node.span.start)
        });
        let comma = nodes.iter().find_map(|node| {
            let space = text.get(node.gap..node.start())?;
            (node.index > 0 && !space.contains('\n')).then(|| space.to_owned())
        });
        Self {
            lead: lead.to_owned(),
            indent,
            colon: colon.unwrap_or(": ").to_owned(),
            comma,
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
        Self {
            lead: String::new(),
            indent: String::new(),
            colon: ":".to_owned(),
            comma: None,
            wide: false,
            escape: 0,
            short_slash: false,
            upper: false,
        }
    }

    /// The style of JSON laid out over lines, as most tools write a file and
    /// `JSON.stringify` writes it with a space: each member and element on
    /// a line of its own that ends in `line_end`, `indent` for each level,
    /// `": "` after a key, and strings escaped as compact JSON escapes them.
    /// [`lead`](Self::lead) is what is before the members of the value
    /// written.
    pub(crate) fn indented(indent: Indent, line_end: LineEnd) -> Self {
        Self {
            lead: line_end.text().to_owned(),
            indent: indent.text(),
            colon: ": ".to_owned(),
            ..Self::compact()
        }
    }

    /// What is before the members of an object or array added where `lead`
    /// is before its own.
    pub(crate) fn inside(&self, lead: &str) -> String {
        if lead.contains('\n') {
            lead.to_owned() + &self.indent
        } else {
            self.indent.clone()
        }
    }

    /// What is before the `}` or `]` of such an object or array.
    pub(crate) fn end<'s>(&'s self, lead: &'s str) -> &'s str {
        if lead.contains('\n') {
            lead
        } else {
            &self.indent
        }
    }

    /// `text` as this document writes a string, with the quotes.
    pub(crate) fn quote(&self, text: &str) -> String {
        let mut quoted = String::with_capacity(text.len().saturating_add(2));
        quoted.push('"');
        self.escape(text, &mut quoted);
        quoted.push('"');
        quoted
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
            let escape = if self.upper {
                format!("\\u{unit:04X}")
            } else {
                format!("\\u{unit:04x}")
            };
            out.push_str(&escape);
        }
    }

    /// `value` as this document writes it, where `lead` is before it, onto
    /// `out`.
    ///
    /// The value is the caller's and may nest as deep as it likes, so it is
    /// written with a list of what is open rather than a call for each
    /// level.
    pub(crate) fn spell(&self, value: &New<'_>, lead: &str, out: &mut String) {
        let mut open = Vec::new();
        self.start(value, lead, out, &mut open);
        while let Some(frame) = open.last_mut() {
            let next = match &mut frame.rest {
                Rest::Members(members) => members.next().map(|(key, value)| (Some(*key), value)),
                Rest::Items(items) => items.next().map(|value| (None, value)),
            };
            if let Some((key, value)) = next {
                let comma = !std::mem::replace(&mut frame.first, false);
                let inside = frame.inside.clone();
                if comma {
                    out.push(',');
                }
                out.push_str(&inside);
                if let Some(key) = key {
                    out.push_str(&self.quote(key));
                    out.push_str(&self.colon);
                }
                self.start(value, &inside, out, &mut open);
            } else {
                out.push_str(self.end(&frame.lead));
                out.push(frame.close);
                open.pop();
            }
        }
    }

    /// Writes a scalar whole, or opens an array or object.
    fn start<'n, 'v>(
        &self,
        value: &'n New<'v>,
        lead: &str,
        out: &mut String,
        open: &mut Vec<Frame<'n, 'v>>,
    ) {
        let (rest, close) = match value {
            New::Null => return out.push_str("null"),
            New::Bool(true) => return out.push_str("true"),
            New::Bool(false) => return out.push_str("false"),
            New::Number(number) => return out.push_str(number),
            New::String(text) => return out.push_str(&self.quote(text)),
            New::Raw(text) => return out.push_str(text),
            New::Array(items) if items.is_empty() => return out.push_str("[]"),
            New::Object(members) if members.is_empty() => return out.push_str("{}"),
            New::Array(items) => (Rest::Items(items.iter()), ']'),
            New::Object(members) => (Rest::Members(members.iter()), '}'),
        };
        out.push(if close == ']' { '[' } else { '{' });
        open.push(Frame {
            rest,
            lead: lead.to_owned(),
            inside: self.inside(lead),
            first: true,
            close,
        });
    }

    /// `value` within an object for each of `keys`, one within the other,
    /// where `lead` is before the outermost, onto `out`.
    pub(crate) fn chain(&self, keys: &[&str], value: &New<'_>, lead: &str, out: &mut String) {
        let mut leads = Vec::with_capacity(keys.len());
        let mut lead = lead.to_owned();
        for key in keys {
            let inside = self.inside(&lead);
            out.push('{');
            out.push_str(&inside);
            out.push_str(&self.quote(key));
            out.push_str(&self.colon);
            leads.push(std::mem::replace(&mut lead, inside));
        }
        self.spell(value, &lead, out);
        for lead in leads.iter().rev() {
            out.push_str(self.end(lead));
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
