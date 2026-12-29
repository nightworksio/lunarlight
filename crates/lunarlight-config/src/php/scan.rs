//! PHP's tokens, as far as a reader that skips what it does not read
//! needs them: where space and comments end, and where a string, a
//! heredoc, a name or an expression does.
//!
//! An expression is stepped over, never worked out: its brackets are
//! counted, and a string in it is passed whole, so a `,` or a `]` in a
//! string or in a comment ends nothing. The code in a string's `{$…}` is
//! stepped over the same way, a level deeper, and no deeper than
//! [`MOST_DEPTH`] counts brackets and strings together.

use super::{MOST_DEPTH, Reason};
use crate::{Error, Kind};

/// A PHP text, read a token at a time.
#[derive(Clone, Copy)]
pub(super) struct Scan<'t> {
    pub(super) text: &'t str,
    /// How many strings the code read is within.
    pub(super) depth: usize,
}

/// Where an expression ends: its last byte's end, and where the byte that
/// ends it is, past the space after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Ended {
    pub(super) end: usize,
    pub(super) next: usize,
}

/// Whether `byte` may be in a name: PHP's `[a-zA-Z0-9_\x80-\xff]`.
pub(super) const fn named(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

impl Scan<'_> {
    pub(super) fn byte(self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    pub(super) fn starts(self, at: usize, with: &str) -> bool {
        let rest = self.text.as_bytes().get(at..);
        rest.is_some_and(|rest| rest.starts_with(with.as_bytes()))
    }

    /// The refusal for `reason` at `at`.
    pub(super) fn refused(self, reason: Reason, at: usize) -> Error {
        Error::new(Kind::Php(reason), self.text, at)
    }

    /// The refusal of arrays, or code within strings, nested past
    /// [`MOST_DEPTH`], at the byte `at` that opens one level too many.
    pub(super) fn too_deep(self, at: usize) -> Error {
        Error::new(Kind::TooDeep { limit: MOST_DEPTH }, self.text, at)
    }

    /// The byte after the space and the comments at `at`. A comment that
    /// starts `#[` is none: it is an attribute.
    pub(super) fn space(self, at: usize) -> Result<usize, Error> {
        let mut at = at;
        // Each turn reads a byte or more, so there are no more turns than
        // bytes.
        for _ in 0..=self.text.len() {
            at = match self.byte(at) {
                Some(b' ' | b'\t' | b'\n' | b'\r') => at.saturating_add(1),
                Some(b'#') if self.byte(at.saturating_add(1)) != Some(b'[') => self.line(at),
                Some(b'/') if self.starts(at, "//") => self.line(at),
                Some(b'/') if self.starts(at, "/*") => {
                    let inside = self.text.get(at.saturating_add(2)..).unwrap_or_default();
                    let Some(end) = inside.find("*/") else {
                        return Err(self.refused(Reason::Refused, at));
                    };
                    at.saturating_add(end).saturating_add(4)
                }
                _ => break,
            };
        }
        Ok(at)
    }

    /// Where the comment of one line at `at` ends: before the line's end,
    /// or before a `?>`, which ends it too.
    fn line(self, at: usize) -> usize {
        let rest = self.text.get(at..).unwrap_or_default();
        let line = rest.split('\n').next().unwrap_or_default();
        at.saturating_add(line.find("?>").unwrap_or(line.len()))
    }

    /// The byte after the name at `at`, which is where it starts.
    pub(super) fn name(self, at: usize) -> usize {
        let rest = self.text.as_bytes().get(at..).unwrap_or_default();
        let length = rest.iter().take_while(|byte| named(**byte)).count();
        at.saturating_add(length)
    }

    /// The byte after the one token at `at`, which is no space: a string,
    /// a heredoc or a name whole, and any other byte alone. The `b` PHP
    /// lets stand before a quote is a name of its own here, which ends where
    /// the string starts.
    pub(super) fn token(self, at: usize) -> Result<usize, Error> {
        match self.byte(at) {
            Some(b'\'') => self.single(at),
            Some(quote @ (b'"' | b'`')) => self.double(at, quote),
            Some(b'<') if self.starts(at, "<<<") => self.heredoc(at),
            Some(byte) if named(byte) => Ok(self.name(at)),
            _ => Ok(at.saturating_add(1)),
        }
    }

    /// The byte after the single-quoted string at `at`.
    fn single(self, at: usize) -> Result<usize, Error> {
        let mut next = at.saturating_add(1);
        // Each turn reads a byte or more, so there are no more turns than
        // bytes.
        for _ in 0..=self.text.len() {
            match self.byte(next) {
                None => break,
                Some(b'\\') => next = next.saturating_add(2),
                Some(b'\'') => return Ok(next.saturating_add(1)),
                Some(_) => next = next.saturating_add(1),
            }
        }
        Err(self.refused(Reason::Refused, at))
    }

    /// The byte after the string at `at`, which `quote` closes and in which
    /// PHP works out the code `{$` and `${` open, up to the `}` that closes
    /// it.
    fn double(self, at: usize, quote: u8) -> Result<usize, Error> {
        if self.depth >= MOST_DEPTH {
            return Err(self.too_deep(at));
        }
        let within = Self {
            depth: self.depth.saturating_add(1),
            ..self
        };
        let mut next = at.saturating_add(1);
        // Each turn reads a byte or more, so there are no more turns than
        // bytes.
        for _ in 0..=self.text.len() {
            let after = self.byte(next.saturating_add(1));
            let code = match self.byte(next) {
                None => break,
                Some(b'\\') => {
                    next = next.saturating_add(2);
                    continue;
                }
                Some(byte) if byte == quote => return Ok(next.saturating_add(1)),
                // `{$` is code from its `$`, and `${` from after its brace.
                Some(b'{') if after == Some(b'$') => next.saturating_add(1),
                Some(b'$') if after == Some(b'{') => next.saturating_add(2),
                Some(_) => {
                    next = next.saturating_add(1);
                    continue;
                }
            };
            let ended = within.expression(code, Stop::Brace)?;
            if self.byte(ended.next) != Some(b'}') {
                return Err(self.refused(Reason::Refused, ended.next));
            }
            next = ended.next.saturating_add(1);
        }
        Err(self.refused(Reason::Refused, at))
    }

    /// The byte after the heredoc or the nowdoc at `at`: after the name
    /// that ends it, on a line of its own after any space.
    fn heredoc(self, at: usize) -> Result<usize, Error> {
        let mut next = at.saturating_add(3);
        while matches!(self.byte(next), Some(b' ' | b'\t')) {
            next = next.saturating_add(1);
        }
        let quote = self.byte(next).filter(|byte| matches!(byte, b'\'' | b'"'));
        next = next.saturating_add(usize::from(quote.is_some()));
        let end = self.name(next);
        let label = self.text.get(next..end).unwrap_or_default();
        let closed = quote.is_none_or(|quote| self.byte(end) == Some(quote));
        let after = end.saturating_add(usize::from(quote.is_some()));
        let body = if self.starts(after, "\r\n") {
            after.saturating_add(2)
        } else {
            after.saturating_add(1)
        };
        let started = self.byte(after) == Some(b'\n') || self.starts(after, "\r\n");
        let leads = label
            .as_bytes()
            .first()
            .is_some_and(|first| !first.is_ascii_digit());
        if !(closed && started && leads) {
            return Err(self.refused(Reason::Refused, at));
        }
        let mut line = body;
        // Each turn reads a line, so there are no more turns than bytes.
        for _ in 0..=self.text.len() {
            let Some(rest) = self.text.get(line..).filter(|rest| !rest.is_empty()) else {
                break;
            };
            let indent = rest
                .len()
                .saturating_sub(rest.trim_start_matches([' ', '\t']).len());
            let start = line.saturating_add(indent);
            let past = start.saturating_add(label.len());
            if self.starts(start, label) && !self.byte(past).is_some_and(named) {
                return Ok(past);
            }
            line = rest.find('\n').map_or(self.text.len(), |end| {
                line.saturating_add(end).saturating_add(1)
            });
        }
        Err(self.refused(Reason::Refused, at))
    }

    /// Where the expression at `at` ends: at a `,`, a `;` or a closing
    /// bracket at its own depth, or at what `stop` names.
    pub(super) fn expression(self, at: usize, stop: Stop) -> Result<Ended, Error> {
        let mut open: Vec<u8> = Vec::new();
        let mut next = self.space(at)?;
        let mut end = at;
        // Each turn reads a byte or more, so there are no more turns than
        // bytes.
        for _ in 0..=self.text.len() {
            let Some(byte) = self.byte(next) else {
                break;
            };
            let ends = matches!(byte, b',' | b';' | b')' | b']' | b'}')
                || (stop == Stop::Arrow && self.starts(next, "=>"));
            if open.is_empty() && ends {
                return Ok(Ended { end, next });
            }
            // A `?>` ends the PHP, which no expression goes on past.
            if self.starts(next, "?>") {
                return Err(self.refused(Reason::Refused, next));
            }
            match byte {
                b'(' => open.push(b')'),
                b'[' => open.push(b']'),
                b'{' => open.push(b'}'),
                b')' | b']' | b'}' if open.pop() != Some(byte) => {
                    return Err(self.refused(Reason::Refused, next));
                }
                _ => {}
            }
            if open.len().saturating_add(self.depth) > MOST_DEPTH {
                return Err(self.too_deep(next));
            }
            end = self.token(next)?;
            next = self.space(end)?;
        }
        Ok(Ended { end, next })
    }
}

/// What, besides a `,`, a `;` and a closing bracket, ends an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    /// Nothing more.
    Value,
    /// A `=>` too, which ends an element's key.
    Arrow,
    /// Only a `}`, which ends the code in a string.
    Brace,
}
