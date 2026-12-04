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
//!   nobody spells a word (`api_key`, `X-Api-Key`);
//! - `Authorization: …` is a scheme and what it takes, and both go, whatever
//!   the scheme is.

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

/// What is under a quoted key and is no string, list or object.
const UNDER: &str = r#"^[^ \t,}\]"'\\]+"#;

/// A list or an object that holds something, and is no place for a value and no
/// block of source code: a string or a name with a value comes first.
const NESTED: &str = r#"^[\[{][\[{ \t]*(?:\\*["']|:?[A-Za-z0-9_.-]+[:=])"#;

/// What an `Authorization` header begins with.
const SCHEME: &str = r"^([A-Za-z][A-Za-z0-9._-]*)[ \t]+";

/// What follows a scheme that takes parameters: `username="…", response="…"`.
const PARAMETERS: &str = r#"^[A-Za-z0-9_*.-]+=(?:\\*"[^"]*"?|[^ \t,"'\\]+)(?:[ \t]*,[ \t]*[A-Za-z0-9_*.-]+=(?:\\*"[^"]*"?|[^ \t,"'\\]+))*"#;

/// A value right after `=`, up to what separates it from the next.
const JOINED: &str = r#"^(?:[^ \t&;"'\\]|\\[^"'nrt\\])+"#;

/// The pairs of a cookie header.
const PAIRS: &str = r#"^[^ \t=;"']+=[^ \t;"']*(?:;[ \t]*[^ \t=;"']+=[^ \t;"']*)*"#;

/// One word, the punctuation after it, and the space before another word. A line
/// is read without the spaces it ends with, so a space is always before
/// something.
const WORD: &str = r#"^([^ \t"'\\]*[^ \t"'\\,;)}\]])([,;)}\]]*)(?:$|["'\\]|([ \t]))"#;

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

/// The setting after one that has no value.
const NEXT: &str = r"^[A-Za-z0-9_.-]+=[^= \t]";

/// Schemes that take one word. Such a word may end in `=`, which is no
/// parameter whose value is the quote after it.
const ONE_WORD: &[&str] = &["basic", "bearer", "negotiate", "ntlm", "apikey", "dpop"];

/// Keys that are words of a language as well. `Het dek: geverfd` is a sentence.
const WORDS: &[&str] = &["kek", "dek"];

/// The fewest characters a key that encrypts another is written with: 16 bytes.
const SHORTEST_KEY: usize = 16;

static PATTERNS: LazyLock<Result<Fields, RuleError>> = LazyLock::new(|| {
    let pattern = |text| compiled("key", text);
    Ok(Fields {
        head: pattern(HEAD)?,
        quoted: pattern(QUOTED)?,
        under: pattern(UNDER)?,
        nested: pattern(NESTED)?,
        next: pattern(NEXT)?,
        scheme: pattern(SCHEME)?,
        parameters: pattern(PARAMETERS)?,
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
    nested: Regex,
    next: Regex,
    scheme: Regex,
    parameters: Regex,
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
            // `DB_PASSWORD= DB_HOST=localhost` sets nothing.
            let unset = before.is_empty() && !after.is_empty() && self.next.is_match(rest);
            let word = matches!(written, Written::Colon { .. })
                && is_one_of(WORDS, name)
                && !self.is_key(rest);
            if (separator == b"=" && unset) || word {
                continue;
            }
            let value = if is_authorization(name) {
                self.authorization(rest, written)
            } else {
                None
            };
            let value = value.or_else(|| self.value(rest, written));
            if let Some(value) = value {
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
        if rest.first().is_some_and(|byte| b"[{".contains(byte))
            && (matches!(written, Written::Quoted) || self.nested.is_match(rest))
        {
            return Some(0..balanced(rest));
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
            Written::Assigned => self.word(rest, false, SOURCE_ENDS, SOURCE),
        }
    }

    /// The scheme and the credentials `rest` begins with, as they are in an
    /// `Authorization` header.
    fn authorization(&self, rest: &[u8], written: Written) -> Option<Range<usize>> {
        let scheme = self.scheme.captures(rest)?;
        let name = scheme.get(1)?.as_bytes();
        let start = scheme.get(0)?.end();
        let rest = rest.get(start..)?;
        let one_word = is_one_of(ONE_WORD, name);
        let known = one_word || is_one_of(&["token", "digest", "aws4-hmac-sha256"], name);
        // `authorization=ok user=12` and `?authorization=x HTTP/1.1`.
        if matches!(written, Written::Joined) && !known {
            return None;
        }
        let parameters = self.parameters.find(rest).filter(|_| !one_word);
        let value = match (parameters, written) {
            (Some(parameters), _) => Some(parameters.range()),
            (None, Written::Assigned) => self.word(rest, known, SOURCE_ENDS, SOURCE),
            (None, Written::Colon { sure }) => self.word(rest, known || sure, b"", b""),
            (None, Written::Quoted | Written::Joined) => self.word(rest, known, b"", b""),
        }?;
        Some(0..start + value.end)
    }

    /// Whether `rest` begins with what can be a key that encrypts another.
    /// Asked of its first characters, so a line of nothing but these names is
    /// not read again for each of them.
    fn is_key(&self, rest: &[u8]) -> bool {
        let text: Vec<u8> = rest
            .iter()
            .copied()
            .skip_while(|byte| matches!(byte, b'"' | b'\'' | b'\\'))
            .take_while(|byte| byte.is_ascii_alphanumeric() || b"+/=_-".contains(byte))
            .take(4 * SHORTEST_KEY)
            .collect();
        text.len() >= SHORTEST_KEY && self.random.is_match(&text)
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
        let about = is_one_of(ABOUT, text.get(..end).unwrap_or_default());
        (!about && !self.place.is_match(text)).then_some(value)
    }
}

/// What an assignment in source code ends with, and what is in one that calls
/// something.
const SOURCE_ENDS: &[u8] = b";";
const SOURCE: &[u8] = b"([{$";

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

fn is_authorization(name: &[u8]) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(b"authorization")
}

fn is_one_of(words: &[&str], text: &[u8]) -> bool {
    words
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word.as_bytes()))
}

/// Where the list or the object `text` begins with ends, or all of `text` where
/// it does not.
///
/// One look at each byte and two numbers to remember, so how deep it goes costs
/// nothing. A bracket in a string does not count. In JSON within a string every
/// quote has backslashes before it, and one that is part of a value has more, so
/// the first quote says what the others are measured by.
fn balanced(text: &[u8]) -> usize {
    let mut depth = 0_usize;
    let mut escapes = 0;
    let mut level = None;
    let mut within = None;
    for (at, byte) in text.iter().enumerate() {
        match byte {
            b'\\' => {
                escapes += 1;
                continue;
            }
            b'"' | b'\'' if within.is_none_or(|quote| quote == byte) => {
                let level = *level.get_or_insert(escapes);
                if *byte == b'"' && escapes < level {
                    // The string that all of this is in ends here.
                    return at - escapes;
                }
                if escapes % (2 * (level + 1)) == level {
                    within = within.is_none().then_some(byte);
                }
            }
            b'[' | b'{' if within.is_none() => depth += 1,
            b']' | b'}' if within.is_none() => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        escapes = 0;
    }
    text.len()
}

#[cfg(test)]
mod tests;
