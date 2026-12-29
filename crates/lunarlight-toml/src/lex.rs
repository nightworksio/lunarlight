//! The lexer of a TOML file's text, which both of its readers read it
//! with: the reader of a file's whole structure, which refuses what a TOML
//! reader refuses, and the reader that places a refusal's setting in a
//! file some reader refused, which reads on past what the first refuses.
//!
//! A key, a string, a value that is no string, white space, a comment and
//! a line end are each lexed here. Where the two readers read a byte alike
//! the code is one, and a [`Mode`] says what each does where they part:
//! [`Strict`] refuses, as a TOML reader does, and [`Lenient`] reads on as
//! a TOML reader's lexer does, so that the place a refusal names is found
//! in the very text that was refused.
//!
//! A string the document reads is read with its escapes checked, each of
//! the four kinds on its own, and one the place-finder reads is passed by
//! its quotes alone; a value that is no string is spelt for the document
//! and passed as words for the place-finder. A change to how TOML spells
//! one of them is made here, for both.
//!
//! Every loop takes another turn only where the one before read a byte, so
//! one whose reading goes wrong ends at once rather than turning on the
//! same byte for ever.

use std::convert::Infallible;
use std::ops::Range;

use crate::escape::unescaped;
use crate::value::{bare_key, control};
use crate::{Kind, Reason};

/// Why and where the file is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) kind: Kind,
    pub(crate) at: usize,
}

/// The refusal of what a TOML reader does not read, at the byte `at`.
pub(crate) const fn refused<T>(at: usize) -> Result<T, Refusal> {
    Err(Refusal {
        kind: Kind::Refused(Reason::Refused),
        at,
    })
}

/// What a string or a bare value is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scalar {
    Basic,
    MultiBasic,
    Literal,
    MultiLiteral,
    Bare,
}

/// A key of a dotted key, and the bytes it is written over.
pub(crate) struct Step {
    pub(crate) key: String,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A dotted key as it is written: the keys a dot follows, and the last,
/// which none does. There is no last where the text holds no key where
/// one starts, or a dot no key follows.
pub(crate) struct Keys {
    pub(crate) path: Vec<Step>,
    pub(crate) last: Option<Step>,
}

/// How a reader reads what the two read apart.
pub(crate) trait Mode: Copy {
    /// What reading refuses with: a [`Refusal`] for a reader that refuses,
    /// and nothing for one that reads on.
    type Refused;

    /// Whether a `\r` no `\n` follows is passed as white space.
    const LONE_RETURN: bool;

    /// Whether `byte` starts a key written without quotes.
    fn key_starts(self, byte: u8) -> bool;

    /// Whether `byte` is a key's written without quotes, past its first.
    fn in_key(self, byte: u8) -> bool;

    /// Past the key in quotes at the cursor, which `quote`, a `"` or a
    /// `'`, opens: where what is between its quotes starts and ends.
    fn quoted(self, cursor: &mut Cursor<'_>, quote: u8) -> Result<Range<usize>, Self::Refused>;

    /// Past the comment at the cursor, its `#` among it, up to its line
    /// end.
    fn comment(self, cursor: &mut Cursor<'_>) -> Result<(), Self::Refused>;
}

/// The reading of a file's whole structure, which refuses what a TOML
/// reader refuses.
#[derive(Clone, Copy)]
pub(crate) struct Strict;

impl Mode for Strict {
    type Refused = Refusal;

    const LONE_RETURN: bool = false;

    fn key_starts(self, byte: u8) -> bool {
        bare_key(byte)
    }

    fn in_key(self, byte: u8) -> bool {
        bare_key(byte)
    }

    fn quoted(self, cursor: &mut Cursor<'_>, quote: u8) -> Result<Range<usize>, Refusal> {
        if quote == b'"' {
            cursor.basic()
        } else {
            cursor.literal()
        }
    }

    fn comment(self, cursor: &mut Cursor<'_>) -> Result<(), Refusal> {
        cursor.comment()
    }
}

/// The reading of a file a reader refused, up to a byte asked about, as a
/// TOML reader's lexer reads it: what [`Strict`] refuses is passed as the
/// lexer passes it, and nothing is refused.
#[derive(Clone, Copy)]
pub(crate) struct Lenient;

impl Mode for Lenient {
    type Refused = Infallible;

    const LONE_RETURN: bool = true;

    fn key_starts(self, byte: u8) -> bool {
        starts_word(byte)
    }

    fn in_key(self, byte: u8) -> bool {
        !TOKEN_ENDS.contains(&byte)
    }

    fn quoted(self, cursor: &mut Cursor<'_>, quote: u8) -> Result<Range<usize>, Infallible> {
        Ok(cursor.string(quote))
    }

    fn comment(self, cursor: &mut Cursor<'_>) -> Result<(), Infallible> {
        cursor.pass(|byte| byte != b'\n');
        Ok(())
    }
}

/// The bytes a TOML reader's lexer ends a bare key and any other word at.
const TOKEN_ENDS: &[u8] = b".=,[]{} \t#\r\n";

/// Whether `byte` starts a word a TOML reader's lexer reads as one, a bare
/// key or a value that is no string: neither what ends one nor a quote,
/// which starts a string.
fn starts_word(byte: u8) -> bool {
    !TOKEN_ENDS.contains(&byte) && byte != b'"' && byte != b'\''
}

/// Whether `byte` starts a value, as a TOML reader's lexer reads one: a
/// string, an array, an inline table, or a word, a `.` among them, as a
/// reader joins a float's.
pub(crate) fn starts_value(byte: u8) -> bool {
    matches!(byte, b'"' | b'\'' | b'[' | b'{' | b'.') || starts_word(byte)
}

/// Whether `byte` may be in a bare value: a boolean's, a number's or a
/// date's.
const fn bare_value(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'-' | b'.' | b':')
}

/// Whether `word` is a date, `1979-05-27`, which a time may follow after a
/// space.
fn date(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// A reader's place in the text of a TOML file: the next byte it reads,
/// passed a byte or a run of bytes at a time, and never past the end. A
/// run of bytes of one kind is counted rather than read a byte a turn.
pub(crate) struct Cursor<'t> {
    pub(crate) text: &'t str,
    /// The next byte to read.
    pub(crate) i: usize,
}

impl<'t> Cursor<'t> {
    pub(crate) const fn new(text: &'t str) -> Self {
        Self { text, i: 0 }
    }

    pub(crate) fn byte(&self) -> Option<u8> {
        self.byte_at(0)
    }

    pub(crate) fn byte_at(&self, ahead: usize) -> Option<u8> {
        self.text
            .as_bytes()
            .get(self.i.saturating_add(ahead))
            .copied()
    }

    pub(crate) fn advance(&mut self, by: usize) {
        self.i = self.i.saturating_add(by).min(self.text.len());
    }

    /// The text of `range`, or none where it is not within the text.
    pub(crate) fn slice(&self, range: Range<usize>) -> &'t str {
        self.text.get(range).unwrap_or_default()
    }

    /// How many bytes from the cursor on `holds` holds for, up to the
    /// first it does not: a run read by counting, which ends at the end of
    /// the text.
    pub(crate) fn run(&self, holds: impl Fn(u8) -> bool) -> usize {
        self.text
            .as_bytes()
            .get(self.i..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&byte| holds(byte))
            .count()
    }

    /// Past the run of bytes from the cursor on that `holds` holds for.
    pub(crate) fn pass(&mut self, holds: impl Fn(u8) -> bool) {
        self.advance(self.run(holds));
    }

    /// Past the spaces and tabs at the cursor.
    pub(crate) fn spaces(&mut self) {
        self.pass(|byte| matches!(byte, b' ' | b'\t'));
    }

    /// The keys of a dotted key at the cursor, each with the bytes it is
    /// written over: bare, or in quotes, a basic one's escapes read as a
    /// reader reads them. The cursor is left past the spaces after them,
    /// or, where a key is missing, at the byte it would start at.
    pub(crate) fn keys<M: Mode>(&mut self, mode: M) -> Result<Keys, M::Refused> {
        let mut path = Vec::new();
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.spaces();
            let start = self.i;
            let key = match self.byte() {
                Some(quote @ (b'"' | b'\'')) => {
                    let between = mode.quoted(self, quote)?;
                    let written = self.slice(between);
                    if quote == b'"' {
                        unescaped(written)
                    } else {
                        written.to_owned()
                    }
                }
                Some(byte) if mode.key_starts(byte) => {
                    self.pass(|byte| mode.in_key(byte));
                    self.slice(start..self.i).to_owned()
                }
                _ => break,
            };
            let last = Step {
                key,
                start,
                end: self.i,
            };
            self.spaces();
            if self.byte() != Some(b'.') {
                return Ok(Keys {
                    path,
                    last: Some(last),
                });
            }
            path.push(last);
            self.advance(1);
        }
        Ok(Keys { path, last: None })
    }

    /// Past the white space, the line ends and the comments at the cursor:
    /// up to a byte that is none of them, where the cursor stays and the
    /// loop ends.
    pub(crate) fn blank<M: Mode>(&mut self, mode: M) -> Result<(), M::Refused> {
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.spaces();
            match self.byte() {
                Some(b'#') => mode.comment(self)?,
                Some(b'\r') if self.byte_at(1) == Some(b'\n') => self.advance(2),
                Some(byte) if byte == b'\n' || (byte == b'\r' && M::LONE_RETURN) => {
                    self.advance(1);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Past what may end a line, a comment among it, and the line end:
    /// where the next line starts, or the end of the text.
    pub(crate) fn end(&mut self) -> Result<usize, Refusal> {
        self.spaces();
        if self.byte() == Some(b'#') {
            self.comment()?;
        }
        match self.byte() {
            None => Ok(self.i),
            Some(b'\n') => {
                self.advance(1);
                Ok(self.i)
            }
            Some(b'\r') if self.byte_at(1) == Some(b'\n') => {
                self.advance(2);
                Ok(self.i)
            }
            Some(_) => refused(self.i),
        }
    }

    /// Past a comment, up to its line end: one that holds a control
    /// character but the tab is refused, a `\r` among them unless a `\n`
    /// follows it.
    fn comment(&mut self) -> Result<(), Refusal> {
        self.advance(1);
        let length = self.run(|byte| byte != b'\n');
        let ends = self.byte_at(length) == Some(b'\n');
        let body = self
            .text
            .as_bytes()
            .get(self.i..self.i.saturating_add(length))
            .unwrap_or_default();
        let held = match body.split_last() {
            Some((b'\r', before)) if ends => before,
            _ => body,
        };
        if let Some(at) = held.iter().position(|&byte| control(byte)) {
            return refused(self.i.saturating_add(at));
        }
        self.advance(length);
        Ok(())
    }

    /// Past a string or a bare value at the cursor: what it is written as.
    pub(crate) fn scalar(&mut self) -> Result<Scalar, Refusal> {
        let triple = |quote| self.byte_at(1) == Some(quote) && self.byte_at(2) == Some(quote);
        match self.byte() {
            Some(b'"') if triple(b'"') => self.multi_basic().map(|()| Scalar::MultiBasic),
            Some(b'"') => self.basic().map(|_| Scalar::Basic),
            Some(b'\'') if triple(b'\'') => self.multi_literal().map(|()| Scalar::MultiLiteral),
            Some(b'\'') => self.literal().map(|_| Scalar::Literal),
            _ => self.bare().map(|()| Scalar::Bare),
        }
    }

    /// Past a bare value: a boolean, or a word a number, a date or a time
    /// starts as, and a time after a date and a space.
    fn bare(&mut self) -> Result<(), Refusal> {
        let start = self.i;
        self.pass(bare_value);
        let first = self.slice(start..self.i);
        let said = matches!(first, "true" | "false" | "inf" | "nan")
            || first
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-'));
        if !said {
            return refused(start);
        }
        if date(first)
            && self.byte() == Some(b' ')
            && self.byte_at(1).is_some_and(|byte| byte.is_ascii_digit())
        {
            self.advance(1);
            self.pass(bare_value);
        }
        Ok(())
    }

    /// Past a basic string of one line: where what is between its quotes
    /// starts and ends.
    fn basic(&mut self) -> Result<Range<usize>, Refusal> {
        self.advance(1);
        let start = self.i;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.pass(|byte| byte != b'"' && byte != b'\\' && !control(byte));
            match self.byte() {
                Some(b'"') => {
                    let end = self.i;
                    self.advance(1);
                    return Ok(start..end);
                }
                Some(b'\\') => self.escape(false)?,
                _ => break,
            }
        }
        refused(self.i)
    }

    /// Past a basic string of several lines, its closing quotes and up to
    /// two quotes more before them.
    fn multi_basic(&mut self) -> Result<(), Refusal> {
        self.advance(3);
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.pass(|byte| byte != b'"' && byte != b'\\' && (byte == b'\n' || !control(byte)));
            match self.byte() {
                Some(b'"') => {
                    if self.closing(b'"') {
                        return Ok(());
                    }
                }
                Some(b'\\') => self.escape(true)?,
                Some(b'\r') if self.byte_at(1) == Some(b'\n') => self.advance(2),
                _ => break,
            }
        }
        refused(self.i)
    }

    /// Past a literal string of one line: where what is between its quotes
    /// starts and ends.
    fn literal(&mut self) -> Result<Range<usize>, Refusal> {
        self.advance(1);
        let start = self.i;
        self.pass(|byte| byte != b'\'' && !control(byte));
        if self.byte() != Some(b'\'') {
            return refused(self.i);
        }
        let end = self.i;
        self.advance(1);
        Ok(start..end)
    }

    /// Past a literal string of several lines, its closing quotes and up
    /// to two quotes more before them.
    fn multi_literal(&mut self) -> Result<(), Refusal> {
        self.advance(3);
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.pass(|byte| byte != b'\'' && (byte == b'\n' || !control(byte)));
            match self.byte() {
                Some(b'\'') => {
                    if self.closing(b'\'') {
                        return Ok(());
                    }
                }
                Some(b'\r') if self.byte_at(1) == Some(b'\n') => self.advance(2),
                _ => break,
            }
        }
        refused(self.i)
    }

    /// Past the `quote` at the cursor, in a string of several lines:
    /// whether it is the first of the three that close it, which are
    /// passed with up to two more before them, the string's last
    /// characters.
    fn closing(&mut self, quote: u8) -> bool {
        if self.byte_at(1) != Some(quote) || self.byte_at(2) != Some(quote) {
            self.advance(1);
            return false;
        }
        let more = self.run(|byte| byte == quote).min(5);
        self.advance(more);
        true
    }

    /// Past the escape of a basic string at the cursor: one of TOML's, a
    /// code of a character among them, or, in a string of several lines,
    /// a `\` that ends its line, with the white space after it.
    fn escape(&mut self, multi: bool) -> Result<(), Refusal> {
        let at = self.i;
        let digits = match self.byte_at(1) {
            Some(b'b' | b't' | b'n' | b'f' | b'r' | b'e' | b'"' | b'\\') => 0,
            Some(b'x') => 2,
            Some(b'u') => 4,
            Some(b'U') => 8,
            Some(b' ' | b'\t' | b'\r' | b'\n') if multi => {
                self.advance(1);
                self.spaces();
                let ends = match self.byte() {
                    Some(b'\n') => true,
                    Some(b'\r') => self.byte_at(1) == Some(b'\n'),
                    _ => false,
                };
                if !ends {
                    return refused(at);
                }
                // The white space and the line ends after it are the string's to
                // pass, as it may hold them: a lone `\r` among them is refused
                // where the string reads on.
                return Ok(());
            }
            _ => return refused(at),
        };
        if digits > 0 {
            let first = at.saturating_add(2);
            let character = self
                .text
                .get(first..first.saturating_add(digits))
                .filter(|code| code.bytes().all(|byte| byte.is_ascii_hexdigit()))
                .and_then(|code| u32::from_str_radix(code, 16).ok())
                .and_then(char::from_u32);
            if character.is_none() {
                return refused(at);
            }
        }
        self.advance(digits.saturating_add(2));
        Ok(())
    }

    /// Past the rest of the line, its line end among it, as the
    /// place-finder reads it. Whether there was one, or the text ended
    /// first.
    pub(crate) fn line(&mut self) -> bool {
        self.pass(|byte| byte != b'\n');
        let ends = self.byte() == Some(b'\n');
        self.advance(1);
        ends
    }

    /// Past a word: up to a byte that ends one.
    fn word(&mut self) {
        self.pass(|byte| !TOKEN_ENDS.contains(&byte));
    }

    /// Past the string at the cursor, which `quote`, a `"` or a `'`, opens,
    /// as a TOML reader's lexer reads one: to its closing quotes, or, where
    /// nothing closes it, up to its line end, or to the end of the text for
    /// one of several lines. A `\` in a basic string escapes a `\` or a `"`
    /// after it. Answers where what is between the quotes starts and ends.
    pub(crate) fn string(&mut self, quote: u8) -> Range<usize> {
        let triple = self.byte_at(1) == Some(quote) && self.byte_at(2) == Some(quote);
        let opens = if triple { 3 } else { 1 };
        self.advance(opens);
        let start = self.i;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                // A `\` passes a `\` or a `"` after it: in a basic string an
                // escape, and in a literal one neither ends the string, so
                // passing it is the same as reading it.
                Some(b'\\') => {
                    self.advance(1);
                    if matches!(self.byte(), Some(b'\\' | b'"')) {
                        self.advance(1);
                    }
                }
                Some(b'\n') if !triple => break,
                Some(byte)
                    if byte == quote
                        && (!triple
                            || (self.byte_at(1) == Some(quote)
                                && self.byte_at(2) == Some(quote))) =>
                {
                    let mut end = self.i;
                    self.advance(opens);
                    // Up to two quotes more close a string of several lines,
                    // its last characters.
                    for _ in 0..2 {
                        if triple && self.byte() == Some(quote) {
                            self.advance(1);
                            end = end.saturating_add(1);
                        }
                    }
                    return start..end;
                }
                // At the end of the text the cursor stays where it is.
                _ => self.advance(1),
            }
        }
        start..self.i
    }

    /// Past a value that is no string and no collection, as a reader joins
    /// one: words and dots, and a word after a space, as a date's time is.
    /// A byte that starts no value is passed alone: each of them is ASCII,
    /// a byte that ends a word or a quote.
    pub(crate) fn words(&mut self) {
        let start = self.i;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                Some(b'.') => self.advance(1),
                Some(byte) if starts_word(byte) => self.word(),
                // A word after spaces is the value's too; any other byte, a
                // space before anything else among them, ends it.
                _ => {
                    let spaces = self.run(|byte| matches!(byte, b' ' | b'\t'));
                    match self.byte_at(spaces) {
                        Some(byte) if starts_word(byte) => self.advance(spaces),
                        _ => break,
                    }
                }
            }
        }
        if self.i == start {
            self.advance(1);
        }
    }
}
