//! A credential under its key, in text that is not parsed.
//!
//! The same keys as in JSON, so that a document and the line it was logged on
//! lose the same values. What differs is how sure the text is of being a key
//! and a value at all, and each way of writing one is asked for as much proof
//! as prose and source code make necessary:
//!
//! - a quoted value, `password: "…"`, is a value, quotes and escapes of any
//!   depth included;
//! - a quoted key, `"pin":1234`, is JSON, and whatever is under it goes;
//! - `token=…` with no spaces is a setting, a query or a form wherever it is;
//! - `password: …` may be a sentence. It is a value where it is one word, or
//!   where the word reads as a random one, or where the key is spelled as
//!   nobody spells a word (`api_key`, `X-Api-Key`).

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::keys::Keys;
use crate::shape::{RANDOM, compiled};

/// A name, what closes it, and the separator after it. An escape before the
/// name is not part of it: in a literal `\npassword=` the `n` is none of its
/// letters.
const HEAD: &str =
    r#"(?:\\+[nrt]|%[0-9A-Fa-f]{2})?([A-Za-z0-9_.-]{1,64})([\\"'\]]*)([ \t]*)(=>|:=|[:=])([ \t]*)"#;

/// A quoted value, to the quote that ends it or to the end of the line: plain,
/// in JSON within a string, and deeper.
const QUOTED: &str = r#"^(?:"((?:[^"\\]+|\\[^\n])+)|'((?:[^'\\]+|\\[^\n])+)|\\"((?:[^"\\]+|\\\\(?:\\\\|\\"|[^"\\])|\\[^"\\])+)|\\\\+"((?:[^"\\]+|\\+[^"\\])+))"#;

/// What is under a quoted key and is no string: a list, an object, or a word.
const UNDER: &str =
    r#"^(?:\[(?:[^\[\]]+|\[[^\[\]]*\])*\]?|\{(?:[^{}]+|\{[^{}]*\})*\}?|[^ \t,}\]"'\\]+)"#;

/// A value right after `=`, up to what separates it from the next.
const JOINED: &str = r#"^(?:[^ \t&;"'\\]|\\[^"'nrt\\])+"#;

/// The pairs of a cookie header.
const PAIRS: &str = r#"^[^ \t=;"']+=[^ \t;"']*(?:;[ \t]*[^ \t=;"']+=[^ \t;"']*)*"#;

/// One word, the punctuation after it, and the space before another word.
const WORD: &str = r#"^([^ \t"'\\]*[^ \t"'\\,;)}\]])([,;)}\]]*)(?:[ \t]*$|["'\\]|([ \t]))"#;

/// A place for a value, and not one: `$TOKEN`, `{token}`, `<token>`, `***`, and
/// the sign that opens a block in YAML.
const PLACE: &str =
    r"^(?:\$\{?[A-Z_][A-Z0-9_]*\}?|\{+[A-Za-z_. ]*\}*|<[A-Za-z_ -]+>|%s|\*+|[|>][+-]?)$";

/// Words that say something about a value and are none, and the schemes that
/// stand before one.
const ABOUT: &[&str] = &[
    "none",
    "null",
    "nil",
    "undefined",
    "true",
    "false",
    "missing",
    "required",
    "optional",
    "invalid",
    "expired",
    "empty",
    "unset",
    "string",
    "str",
    "&str",
    "bearer",
    "basic",
];

static PATTERNS: LazyLock<Result<Fields, RuleError>> = LazyLock::new(|| {
    let pattern = |text| compiled("key", text);
    Ok(Fields {
        head: pattern(HEAD)?,
        quoted: pattern(QUOTED)?,
        under: pattern(UNDER)?,
        joined: pattern(JOINED)?,
        pairs: pattern(PAIRS)?,
        word: pattern(WORD)?,
        place: pattern(PLACE)?,
        random: pattern(RANDOM)?,
    })
});

/// What a key and its value are recognised by.
#[derive(Debug, Clone)]
pub(crate) struct Fields {
    head: Regex,
    quoted: Regex,
    under: Regex,
    joined: Regex,
    pairs: Regex,
    word: Regex,
    place: Regex,
    random: Regex,
}

impl Fields {
    pub(crate) fn new() -> Result<Self, RuleError> {
        PATTERNS.clone()
    }

    /// Where in `line` there is a value under one of `keys`, and which.
    pub(crate) fn found(&self, line: &[u8], keys: &Keys) -> Vec<(usize, Range<usize>)> {
        let mut found = Vec::new();
        let mut answered = 0;
        for head in self.head.captures_iter(line) {
            let (_, [name, close, before, separator, after]) = head.extract();
            let start = head.get_match().end();
            // What is written within a value that goes is gone with it.
            if start <= answered {
                continue;
            }
            let Some(key) = keys.position(&String::from_utf8_lossy(name)) else {
                continue;
            };
            let spaced = !(before.is_empty() && after.is_empty());
            let written = if !close.is_empty() && separator != b"=" {
                Written::Quoted
            } else if separator == b":" {
                Written::Colon {
                    sure: !spaced || is_field(name),
                }
            } else if spaced {
                Written::Assigned
            } else {
                Written::Joined
            };
            let rest = line.get(start..).unwrap_or_default();
            if let Some(value) = self.value(rest, written) {
                answered = start + value.end;
                found.push((key, start + value.start..answered));
            }
        }
        found
    }

    /// Where the value is in `rest`, which follows a key and its separator.
    fn value(&self, rest: &[u8], written: Written) -> Option<Range<usize>> {
        if let Some(quoted) = self.quoted.captures(rest) {
            return quoted
                .iter()
                .skip(1)
                .flatten()
                .next()
                .map(|text| text.range());
        }
        // `token::new()`, `token == other`.
        if rest.first().is_some_and(|byte| b":=>".contains(byte)) {
            return None;
        }
        match written {
            Written::Quoted => self.under.find(rest).map(|value| value.range()),
            Written::Joined => self.real(rest, self.joined.find(rest)?.range()),
            Written::Colon { sure } => self
                .pairs
                .find(rest)
                .map(|pairs| pairs.range())
                .or_else(|| self.word(rest, sure, b"", b"")),
            // An assignment in source code ends in `;` or calls something.
            Written::Assigned => self.word(rest, false, b";", b"([{$"),
        }
    }

    /// The one word `rest` begins with, where it is a value: the last one, or
    /// `sure` to be, or random. Not where it has one of `code` in it, or one of
    /// `ends` after it.
    fn word(&self, rest: &[u8], sure: bool, ends: &[u8], code: &[u8]) -> Option<Range<usize>> {
        let found = self.word.captures(rest)?;
        let word = found.get(1)?;
        let after = found.get(2)?.as_bytes();
        let last = found.get(3).is_none() || !after.is_empty();
        let source = after.iter().any(|byte| ends.contains(byte))
            || word.as_bytes().iter().any(|byte| code.contains(byte));
        if !source && (last || sure || self.random.is_match(word.as_bytes())) {
            self.real(rest, word.range())
        } else {
            None
        }
    }

    /// `value`, unless it is a place for one or a word about one.
    fn real(&self, rest: &[u8], value: Range<usize>) -> Option<Range<usize>> {
        let text = rest.get(value.clone()).unwrap_or_default();
        // `password=None):` is a parameter that has no value by default.
        let end = text
            .iter()
            .rposition(|byte| !b"),:;]".contains(byte))
            .map_or(0, |last| last + 1);
        let word = text.get(..end).unwrap_or_default();
        let about = ABOUT
            .iter()
            .any(|about| word.eq_ignore_ascii_case(about.as_bytes()));
        (!about && !self.place.is_match(text)).then_some(value)
    }
}

/// How a key and its separator are written, which says what is under it.
#[derive(Clone, Copy)]
enum Written {
    /// `"key":` or `[key] =>`: whatever follows is its value.
    Quoted,
    /// `key=`, with no space.
    Joined,
    /// `key:`, which is sure to have a value where no sentence is written so.
    Colon { sure: bool },
    /// `key = `.
    Assigned,
}

/// Whether `name` is spelled as a field and not as a word: joined, or with a
/// capital within it that is not all capitals.
fn is_field(name: &[u8]) -> bool {
    name.iter().any(|byte| matches!(byte, b'_' | b'-'))
        || name
            .windows(2)
            .any(|pair| matches!(pair, [b'a'..=b'z', b'A'..=b'Z']))
}

#[cfg(test)]
mod tests;
