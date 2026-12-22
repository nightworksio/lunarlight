//! Past a scalar: a string of each kind with its escapes, or a bare
//! value, and the value what was passed holds.

use std::ops::Range;

use super::{Reader, Refusal, Scalar, refused};
use crate::value::{Value, control, integer};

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

impl Reader<'_> {
    /// Past a string or a bare value at the cursor: what it is written as.
    pub(super) fn scalar(&mut self) -> Result<Scalar, Refusal> {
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
    pub(super) fn basic(&mut self) -> Result<Range<usize>, Refusal> {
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
    pub(super) fn literal(&mut self) -> Result<Range<usize>, Refusal> {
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
}

/// The value a string or a bare value `written` holds, as `kind` writes it.
pub(super) fn scalar(kind: Scalar, written: &str) -> Option<Value> {
    let between = |quotes: usize| {
        written
            .get(quotes..written.len().saturating_sub(quotes))
            .unwrap_or_default()
    };
    // A string of several lines leaves out a line end straight after its
    // opening quotes.
    let opened = |body: &'_ str| -> String {
        body.strip_prefix("\r\n")
            .or_else(|| body.strip_prefix('\n'))
            .unwrap_or(body)
            .to_owned()
    };
    Some(match kind {
        Scalar::Basic => Value::Text(crate::unescaped(between(1))),
        Scalar::MultiBasic => Value::Text(crate::unescaped(&joined(&opened(between(3))))),
        Scalar::Literal => Value::Text(between(1).to_owned()),
        Scalar::MultiLiteral => Value::Text(opened(between(3))),
        Scalar::Bare => return bare(written),
    })
}

/// The value the bare value `word` holds, where it is a boolean or an
/// integer within 64 bits, as [`Toml::get`](crate::Toml::get) reads one.
/// Nothing for any other word, a float and a date among them.
///
/// A caller that sets a value it holds as text asks this first, so that
/// an integer written over an integer stays one.
///
/// ```
/// use lunarlight_toml::{Value, bare};
///
/// assert_eq!(bare("0x1F"), Some(Value::Integer(31)));
/// assert_eq!(bare("true"), Some(Value::Bool(true)));
/// assert_eq!(bare("1.5"), None);
/// ```
#[must_use]
pub fn bare(word: &str) -> Option<Value> {
    match word {
        "true" => Some(Value::Bool(true)),
        "false" => Some(Value::Bool(false)),
        word => integer(word).map(Value::Integer),
    }
}

/// The text of a basic string of several lines with each `\` that ends a
/// line taken out, with the white space and the line ends after it: an
/// escaped `\` is passed whole, so the `\` after it is no line's end.
fn joined(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut characters = body.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        // The body ends before its closing quotes, which a `\` would escape,
        // so a `\` is followed by a character of it.
        match characters.next_if(|next| !matches!(next, ' ' | '\t' | '\r' | '\n')) {
            Some(next) => {
                out.push('\\');
                out.push(next);
            }
            None => {
                while characters
                    .next_if(|next| matches!(next, ' ' | '\t' | '\r' | '\n'))
                    .is_some()
                {}
            }
        }
    }
    out
}
