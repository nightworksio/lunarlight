//! A credential under its key, in text that is not parsed.
//!
//! The same keys as in JSON, so that a document and the line it was logged on
//! lose the same values. What differs is how sure the text is of being a key
//! and a value at all, and each way of writing one is asked for as much proof
//! as prose and source code make necessary:
//!
//! - a quoted value, `password: "…"`, is a value, quotes and escapes of any
//!   depth included;
//! - a quoted key, `"pin":1234`, is JSON, and whatever is under it goes, but
//!   for `true`, `false` and `null`, which hold no credential. A number, as
//!   a PIN or an account number is, and a list or an object that closes on
//!   its line, go as the marker between the key's own quotes,
//!   `"pin":"[REDACTED]"`, so that the JSON is still JSON;
//! - `token=…` with no spaces is a setting, a query or a form wherever it is.
//!   In a query, a quote and `;` end the value too. Elsewhere a space, `&`
//!   and the quote of a string it is in end it, and under a key spelled as
//!   nobody spells a word (`DB_PASSWORD`) only the end of the line, `&`, that
//!   quote or the next `name=` does;
//! - `token%3D…` and `token\u003d…` are a query within a URL or a JSON string,
//!   read as a query is;
//! - `password: …` may be a sentence. It is a value where it is one word, or
//!   where the word reads as a random one, or where the key is spelled as
//!   nobody spells a word (`api_key`, `X-Api-Key`);
//! - `Authorization: …` is a scheme and what it takes, and both go, whatever
//!   the scheme is;
//! - `--password …` may be a sentence about a flag, as [`flags`] reads it;
//! - `<password>…</password>` is a value where the element ends, as [`tags`]
//!   reads it;
//! - `password: |` says that the lines below it are the value, as far as
//!   [`MOST_BELOW`] lines.
//!
//! It is read once, from the front, and [`scan`] says what keeps that linear.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::keys::{self, Keys};
use crate::scan::{self, LOOK, is_space};
use crate::shape::{RANDOM, compiled};
use crate::spared;

pub(crate) mod flags;
mod tags;

/// A list or an object that holds something, and is no place for a value and no
/// block of source code: a string or a name with a value comes first.
pub(crate) const NESTED: &str = r#"^[\[{][\[{ \t]*(?:\\*["']|:?[A-Za-z0-9_.-]+[:=])"#;

/// A place for a value, and not one: `$TOKEN`, `{token}`, `<token>`, `***`.
pub(crate) const PLACE: &str =
    r"^(?:\$\{?[A-Z_][A-Z0-9_]*\}?|\{+[A-Za-z_. ]*\}*|<[A-Za-z_ -]+>|%s|\*+|[|>][+-]?)$";

/// The setting after one that has no value.
pub(crate) const NEXT: &str = r"^[A-Za-z0-9_.-]+=[^= \t]";

/// A number as JSON writes one, which goes as a quoted marker after a quoted
/// key.
pub(crate) const NUMBER: &str = r"^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$";

/// The values JSON writes that are no text and no number, and so hold no
/// credential: left as they are after a quoted key.
pub(crate) const LITERALS: &[&str] = &["true", "false", "null"];

/// What says that the value is the lines below: the sign that opens a block in
/// YAML.
pub(crate) const BELOW: &str = r"^[|>][+0-9-]{0,2}$";

/// The most lines a value below its key is read over. A line further is part
/// of no value that is likely, and is taken as `overlong`, which ends the
/// value: one line of `token: |` hides no more of what follows it than this.
pub(crate) const MOST_BELOW: usize = 64;

/// An `=` as a URL within a query writes it, and as JSON does, in lower case.
pub(crate) const ESCAPED_EQUALS: &[&str] = &["%3d", r"\u003d"];

/// An `&` as a URL within a query writes it, in lower case, which ends a value
/// as `&` does.
pub(crate) const ESCAPED_AMPERSAND: &str = "%26";

/// Words that say something about a value and are none, and the schemes that
/// stand before one.
pub(crate) const ABOUT: &[&str] = &[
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

/// Schemes that take one word. Such a word may end in `=`, which is no
/// parameter whose value is the quote after it.
pub(crate) const ONE_WORD: &[&str] = &["basic", "bearer", "negotiate", "ntlm", "apikey", "dpop"];

/// Keys that are words of a language as well. `Het dek: geverfd` is a sentence.
pub(crate) const WORDS: &[&str] = &["kek", "dek"];

/// The fewest characters a key that encrypts another is written with: 16 bytes.
pub(crate) const SHORTEST_KEY: usize = 16;

/// The fewest characters of a password that is told by how it reads. Less is the
/// `app1:app1` of a container's user, and the `2nd` of a second pass.
pub(crate) const SHORTEST_PASSWORD: usize = 8;

/// The longest key there is. What is before that belongs to something else.
pub(crate) const LONGEST_NAME: usize = 64;

/// What an assignment in source code ends with, and what is in one that calls
/// something.
pub(crate) const SOURCE_ENDS: &[u8] = b";";
pub(crate) const SOURCE: &[u8] = b"([{$";

static PATTERNS: LazyLock<Result<Fields, RuleError>> = LazyLock::new(|| {
    let pattern = |text| compiled("key", text);
    Ok(Fields {
        nested: pattern(NESTED)?,
        place: pattern(PLACE)?,
        next: pattern(NEXT)?,
        below: pattern(BELOW)?,
        random: pattern(RANDOM)?,
        number: pattern(NUMBER)?,
    })
});

/// What a key and its value are recognised by. Each pattern looks at no more
/// than a [`scan::window`].
#[derive(Debug, Clone)]
pub(crate) struct Fields {
    nested: Regex,
    place: Regex,
    next: Regex,
    below: Regex,
    random: Regex,
    number: Regex,
}

/// A value, which of the keys it is under, and where the quote is that its
/// marker is written between, where it is written between one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) key: usize,
    pub(crate) value: Range<usize>,
    /// The quote that closes the key, with the backslashes that escape it,
    /// where the value after a quoted key is a number, or a list or an object
    /// that its bracket closes.
    pub(crate) quote: Option<Range<usize>>,
}

impl Found {
    /// A value under the key of `key`, whose marker is written as it is.
    pub(crate) fn new(key: usize, value: Range<usize>) -> Self {
        Self {
            key,
            value,
            quote: None,
        }
    }
}

/// A value that is the lines below its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Below {
    pub(crate) key: usize,
    /// How far its key is from the margin. The value is further.
    indent: usize,
    /// How many lines of it are taken.
    taken: usize,
}

impl Below {
    /// Where in `line` there is a part of the value, or nothing where the line
    /// is not part of it. A part may be empty.
    pub(crate) fn part(self, line: &[u8]) -> Option<Range<usize>> {
        let start = scan::run(line, is_space);
        let end = scan::back(line, is_space).max(start);
        (start == line.len() || start > self.indent).then_some(start..end)
    }

    /// The same value with one line more taken, or nothing where it has taken
    /// [`MOST_BELOW`]: the line is then `overlong`, and the value ends.
    pub(crate) fn took(self) -> Option<Self> {
        (self.taken < MOST_BELOW).then_some(Self {
            taken: self.taken.saturating_add(1),
            ..self
        })
    }
}

/// What a separator says of the text around it.
enum Read {
    Value(Found),
    Below(Below),
}

impl Fields {
    pub(crate) fn new() -> Result<Self, RuleError> {
        PATTERNS.clone()
    }

    /// Where in `line` there is a value under one of `keys`, and which, and the
    /// key whose value is below the line. A name under one of `references`
    /// is no value.
    pub(crate) fn found(
        &self,
        line: &[u8],
        keys: &Keys,
        references: Option<&Keys>,
    ) -> (Vec<Found>, Option<Below>) {
        let mut found = Vec::new();
        let mut below = None;
        let mut answered = 0;
        let mut tags = tags::Tags::default();
        let mut flags = flags::Flags::new(self, line, keys, references);
        // Where the query starts that every key after it is in, and the first
        // quote of each kind, if there is one.
        let first = |signs: &[u8]| scan::run(line, |byte| !signs.contains(&byte));
        let (query, double, single) = (first(b"?&"), first(b"\""), first(b"'"));
        for (at, byte) in line.iter().enumerate() {
            if *byte == b'<' {
                found.extend(tags.read(self, line, at, keys, references));
            }
            // What is written within a value that goes is gone with it.
            if at < answered {
                continue;
            }
            let value = match byte {
                b'=' | b':' => {
                    let behind = Behind {
                        query: query < at,
                        double: double < at,
                        single: single < at,
                    };
                    match self.separated(line, at, keys, references, behind) {
                        Some(Read::Value(value)) => Some(value),
                        Some(Read::Below(value)) => {
                            below = Some(value);
                            None
                        }
                        None => None,
                    }
                }
                b'-' => flags.read(at),
                b'%' | b'\\' => self.escaped(line, at, keys, references),
                _ => None,
            };
            if let Some(value) = value {
                answered = value.value.end;
                found.push(value);
            }
        }
        found.extend(tags.unfinished(self, line));
        (found, below)
    }

    /// What is said by the separator at `at`, where the name of a key is before
    /// it, and what is `behind` that.
    fn separated(
        &self,
        line: &[u8],
        at: usize,
        keys: &Keys,
        references: Option<&Keys>,
        behind: Behind,
    ) -> Option<Read> {
        let (before, from) = line.split_at_checked(at)?;
        let arrow = from.starts_with(b"=>");
        let assigned = from.starts_with(b"=") && !arrow;
        let colon = from.starts_with(b":") && !from.starts_with(b":=");
        let separator = if assigned || colon { 1 } else { 2 };
        // A name, what closes it, and spaces. None of them is a separator, so
        // this look ends at the separator before this one.
        let closed = scan::back(before, is_space);
        let closed_name = before.get(..closed)?;
        let end = scan::back(closed_name, |byte| {
            matches!(byte, b'\\' | b'"' | b'\'' | b']')
        });
        let start = scan::back(before.get(..end)?, is_name);
        let (key, name) = position(before.get(..end)?, start, keys)?;

        let rest = from.get(separator..)?;
        let after = scan::run(rest, is_space);
        let rest = rest.get(after..)?;
        let spaced = closed < at || after > 0;
        let written = if end < closed && !assigned {
            Written::Quoted
        } else if colon {
            Written::Colon {
                sure: !spaced || is_sure(name),
            }
        } else if spaced {
            Written::Assigned
        } else {
            Written::Joined {
                behind,
                // A flag's value is one argument.
                sure: !name.starts_with(b"-") && is_sure(name),
            }
        };
        let look = scan::window(rest);
        if matches!(written, Written::Quoted | Written::Colon { .. }) && self.below.is_match(look) {
            return indent(before.get(..start)?).map(|indent| {
                Read::Below(Below {
                    key,
                    indent,
                    taken: 0,
                })
            });
        }
        // `DB_PASSWORD= DB_HOST=localhost` sets nothing.
        let unset = assigned && closed == at && after > 0 && self.next.is_match(look);
        let word = matches!(written, Written::Colon { .. }) && self.is_sentence(name, look);
        if unset || word {
            return None;
        }
        let value = if is_authorization(name) {
            self.authorization(rest, written)
        } else {
            None
        };
        // The quote that closes a quoted key says how many strings its JSON is
        // written in, and so where the string ends that all of it is in.
        let key_quote = matches!(written, Written::Quoted)
            .then(|| quoted_by(before.get(end..closed).unwrap_or_default()))
            .flatten();
        let level = key_quote
            .as_ref()
            .map(|quote| quote.len().saturating_sub(1));
        let (value, whole) = value
            .map(|value| (value, false))
            .or_else(|| self.value(rest, written, level))?;
        // Asked of a short value only, because what stays is read again by what
        // starts within it.
        let text = rest.get(value.clone())?;
        // After a quoted key the text is JSON, or written as JSON is, and a
        // marker in place of a number, a list or an object would leave it
        // neither. A value that starts past `rest`'s first byte is between
        // quotes, and a text. A list or an object whose bracket does not
        // close goes on past the line, and its marker is written as it is.
        let quote = if matches!(written, Written::Quoted) && value.start == 0 {
            if LITERALS.iter().any(|literal| text == literal.as_bytes()) {
                return None;
            }
            (whole || self.number.is_match(text))
                .then_some(key_quote)
                .flatten()
                .map(|quote| end.saturating_add(quote.start)..end.saturating_add(quote.end))
        } else {
            None
        };
        if is_no_value(keys, references, name, text) {
            return None;
        }
        let start = at.saturating_add(separator).saturating_add(after);
        Some(Read::Value(Found {
            key,
            value: start.saturating_add(value.start)..start.saturating_add(value.end),
            quote,
        }))
    }

    /// Where the value is in `rest`, which follows a key and its separator,
    /// and whether it is a list or an object that its bracket closes. `level`
    /// is the escapes of the quote that closes the key, where one does.
    fn value(
        &self,
        rest: &[u8],
        written: Written,
        level: Option<usize>,
    ) -> Option<(Range<usize>, bool)> {
        if let Some(quoted) = scan::quoted(rest) {
            return Some((quoted, false));
        }
        if rest.first().is_some_and(|byte| b"[{".contains(byte))
            && (matches!(written, Written::Quoted) || self.nested.is_match(scan::window(rest)))
        {
            let (end, closed) = scan::balanced(rest, level);
            return Some((0..end, closed));
        }
        // `token::new()`, `token == other`.
        if rest.first().is_some_and(|byte| b":=>".contains(byte)) {
            return None;
        }
        let value = match written {
            Written::Quoted => {
                let end = scan::run(rest, |byte| !b" \t,}]\"'\\".contains(&byte));
                (end > 0).then_some(0..end)
            }
            Written::Joined { behind, sure } => self.real(rest, 0..joined(rest, behind, sure)),
            Written::Colon { sure } => pairs(rest).or_else(|| self.word(rest, sure, b"", b"")),
            Written::Assigned => self.word(rest, false, SOURCE_ENDS, SOURCE),
        };
        value.map(|value| (value, false))
    }

    /// The value after a key and an `=` that is written escaped, as a URL
    /// within a query writes it, and as JSON within a string does. It is read
    /// as a value in a query is, and `%26`, an `&` written so, ends it too.
    fn escaped(
        &self,
        line: &[u8],
        at: usize,
        keys: &Keys,
        references: Option<&Keys>,
    ) -> Option<Found> {
        let (before, from) = line.split_at_checked(at)?;
        let sign = ESCAPED_EQUALS.iter().find(|sign| {
            from.get(..sign.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(sign.as_bytes()))
        })?;
        let (key, name) = position(before, scan::back(before, is_name), keys)?;
        let rest = from.get(sign.len()..)?;
        let value = self.real(rest, 0..escaped_end(rest))?;
        if is_no_value(keys, references, name, rest.get(value.clone())?) {
            return None;
        }
        let start = at.saturating_add(sign.len());
        Some(Found::new(
            key,
            start.saturating_add(value.start)..start.saturating_add(value.end),
        ))
    }

    /// The scheme and the credentials `rest` begins with, as they are in an
    /// `Authorization` header.
    fn authorization(&self, rest: &[u8], written: Written) -> Option<Range<usize>> {
        let end = scan::run(rest, is_name);
        let scheme = rest.get(..end)?;
        let spaces = scan::run(rest.get(end..)?, is_space);
        if spaces == 0 || !scheme.first()?.is_ascii_alphabetic() {
            return None;
        }
        let start = end.saturating_add(spaces);
        let rest = rest.get(start..)?;
        let one_word = is_one_of(ONE_WORD, scheme);
        let known = one_word || is_one_of(&["token", "digest", "aws4-hmac-sha256"], scheme);
        // `authorization=ok user=12` and `?authorization=x HTTP/1.1`.
        if matches!(written, Written::Joined { .. }) && !known {
            return None;
        }
        let parameters = if one_word { None } else { parameters(rest) };
        let value = match (parameters, written) {
            (Some(end), _) => Some(0..end),
            (None, Written::Assigned) => self.word(rest, known, SOURCE_ENDS, SOURCE),
            (None, Written::Colon { sure }) => self.word(rest, known || sure, b"", b""),
            (None, Written::Quoted | Written::Joined { .. }) => self.word(rest, known, b"", b""),
        }?;
        Some(0..start.saturating_add(value.end))
    }

    /// The one word `rest` begins with, where it is a value: the last one, or
    /// `sure` to be, or random. Not where it has one of `code` in it, or one of
    /// `ends` after it.
    fn word(&self, rest: &[u8], sure: bool, ends: &[u8], code: &[u8]) -> Option<Range<usize>> {
        let end = scan::run(rest, is_word);
        let text = rest.get(..end)?;
        let stop = scan::back(text, |byte| b",;)}]".contains(&byte));
        let (word, after) = text.split_at_checked(stop)?;
        let source = |text: &[u8], signs: &[u8]| text.iter().any(|byte| signs.contains(byte));
        if word.is_empty() || source(after, ends) || source(scan::window(word), code) {
            return None;
        }
        // A line is read without the spaces it ends with, so a space is always
        // before something.
        let last = !after.is_empty() || !rest.get(end).copied().is_some_and(is_space);
        (sure || last || self.is_random(word))
            .then(|| self.real(rest, 0..stop))
            .flatten()
    }

    /// `value`, unless it is a place for one, or a word about one, or nothing.
    fn real(&self, rest: &[u8], value: Range<usize>) -> Option<Range<usize>> {
        let text = rest.get(value.clone()).unwrap_or_default();
        if text.len() > LOOK {
            return Some(value);
        }
        // `password=None):` is a parameter that has no value by default.
        let end = scan::back(text, |byte| b"),:;]".contains(&byte));
        let about = is_one_of(ABOUT, text.get(..end).unwrap_or_default());
        (!text.is_empty() && !about && !self.place.is_match(text)).then_some(value)
    }

    /// Whether `word` reads as a random value. What is longer than any word is
    /// one.
    fn is_random(&self, word: &[u8]) -> bool {
        word.len() > LOOK || self.random.is_match(word)
    }

    /// Whether `name` is a word with a colon after it, and `look` goes on as a
    /// sentence would. After `pass: ` a quoted value is one whatever it is, and so
    /// is a word that reads as a random one and is as long as a password.
    fn is_sentence(&self, name: &[u8], look: &[u8]) -> bool {
        if name.eq_ignore_ascii_case(b"pass") {
            let word = look.get(..scan::run(look, is_word)).unwrap_or_default();
            let random = word.len() >= SHORTEST_PASSWORD && self.random.is_match(word);
            scan::quoted(look).is_none() && !random
        } else {
            is_one_of(WORDS, name) && !self.is_key(look)
        }
    }

    /// Whether `look` begins with what can be a key that encrypts another.
    fn is_key(&self, look: &[u8]) -> bool {
        let start = scan::run(look, |byte| matches!(byte, b'"' | b'\'' | b'\\'));
        let text = look.get(start..).unwrap_or_default();
        let end = scan::run(text, |byte| {
            byte.is_ascii_alphanumeric() || b"+/=_-".contains(&byte)
        });
        end >= SHORTEST_KEY && self.random.is_match(text.get(..end).unwrap_or_default())
    }
}

/// How a key and its separator are written, which says what is under it.
#[derive(Clone, Copy)]
enum Written {
    /// `"key":` or `[key] =>`: whatever follows is its value.
    Quoted,
    /// `key=`, with no space, after what is `behind` it, and `sure` where its
    /// value may be words outside a query, as a passphrase is written: the
    /// key is spelled as nobody spells a word.
    Joined { behind: Behind, sure: bool },
    /// `key:`, which is sure to have a value where no sentence is written so.
    Colon { sure: bool },
    /// `key = `.
    Assigned,
}

/// What is before a key on its line that says where its value ends: a `?` or
/// an `&`, which puts it in a query, and a quote of either kind, which may
/// begin a string it is written in.
#[derive(Clone, Copy)]
struct Behind {
    query: bool,
    double: bool,
    single: bool,
}

impl Behind {
    /// Whether `byte` is a quote that ends the string the key may be in.
    fn ends(self, byte: u8) -> bool {
        (self.double && byte == b'"') || (self.single && byte == b'\'')
    }
}

/// Which of `keys` the name is that ends `text` and starts at `start`, and the
/// name.
///
/// An escape before a name is not part of it: in a literal `\npassword=` the `n`
/// is none of its letters, and neither is the `26` of `%26token=`.
fn position<'t>(text: &'t [u8], start: usize, keys: &Keys) -> Option<(usize, &'t [u8])> {
    let name = text.get(start.max(text.len().saturating_sub(LONGEST_NAME))..)?;
    let escape = match (text.get(..start)?.last(), name) {
        (Some(b'\\'), [b'n' | b'r' | b't', ..]) => 1,
        (Some(b'\\'), [b'u', _, _, _, _, ..]) => 5,
        (Some(b'%'), [_, _, ..]) => 2,
        _ => 0,
    };
    [name.get(escape..)?, name]
        .into_iter()
        .find_map(|name| Some((keys.position(str::from_utf8(name).ok()?)?, name)))
}

/// Where the quote is in `closing`, what closes a key: the backslashes that
/// escape it and the quote, as JSON within a string writes `\"`. Nothing where
/// no quote closes the key, as in `[key] =>`.
///
/// The quote is the last one, as in `"'pin'":` the `'` is part of the name.
/// Of the backslashes before it, only those escape it that the strings around
/// the JSON write: one string writes `\"`, a string around that `\\\"`, and
/// so on, 1, 3, 7. The rest are backslashes of the name, written in pairs as
/// each string writes one, so in `"pin\\":` none escapes the quote.
fn quoted_by(closing: &[u8]) -> Option<Range<usize>> {
    let quote = closing
        .iter()
        .rposition(|byte| matches!(byte, b'"' | b'\''))?;
    let before = closing.get(..quote).unwrap_or_default();
    let backslashes = before
        .len()
        .saturating_sub(scan::back(before, |byte| byte == b'\\'));
    let next = backslashes.saturating_add(1);
    // The lowest bit of `next` is one more than the escapes.
    let escapes = next.isolate_lowest_one().saturating_sub(1);
    Some(quote.saturating_sub(escapes)..quote.saturating_add(1))
}

/// How far from the margin a key is that has only `before` before it, or
/// nothing where that is more than a list's dashes and a quote.
fn indent(before: &[u8]) -> Option<usize> {
    let start = scan::back(before, |byte| matches!(byte, b'"' | b'\''));
    (scan::back(before, |byte| b" -\"'".contains(&byte)) == 0).then_some(start)
}

/// Whether `text`, the value under the key `name`, is no value: a name under
/// a key of the `references`, which says where a secret lives, or a word that
/// means something else. A setting's value goes whatever it says, as the
/// withholder takes it.
fn is_no_value(keys: &Keys, references: Option<&Keys>, name: &[u8], text: &[u8]) -> bool {
    spared::named(references, name, text)
        || (text.len() <= LOOK
            && !str::from_utf8(name).is_ok_and(|name| keys.is_setting(name))
            && keys::means_otherwise(name, &String::from_utf8_lossy(text)))
}

/// How long the value is that comes right after `=`, up to what separates it
/// from the next.
///
/// In a query a quote and `;` separate the next as well. Elsewhere `key=` is a
/// setting, whose value may hold both but begins with no quote, which says
/// that it is quoted. A quote ends it where one of its kind is `behind` the
/// key, and may begin a string the setting is written in. A `;` ends it only
/// where it ends the setting: before a space, the end of the line or the next
/// `name=`, as a connection string writes one. Where the key is `sure`, its
/// value may be words, and a space ends it only before the next `name=` or the
/// end of the line.
fn joined(rest: &[u8], behind: Behind, sure: bool) -> usize {
    if behind.query
        || rest
            .first()
            .is_some_and(|byte| matches!(byte, b'"' | b'\''))
    {
        return queried(rest);
    }
    let set = |byte: u8| !b" \t&;\\".contains(&byte) && !behind.ends(byte);
    let mut end = scan::run(rest, set);
    loop {
        let more = rest.get(end..).unwrap_or_default();
        match more {
            // A path, and neither an escape nor a quote.
            [b'\\', next, ..] if !b"\"'nrt\\".contains(next) => end = end.saturating_add(2),
            [b';', after @ ..] if !is_end(after) => end = end.saturating_add(1),
            _ => {
                let gap = scan::run(more, is_space);
                let next = more.get(gap..).unwrap_or_default();
                if !sure || gap == 0 || next.is_empty() || starts_setting(next) {
                    return end;
                }
                end = end.saturating_add(gap);
            }
        }
        end = end.saturating_add(scan::run(rest.get(end..).unwrap_or_default(), set));
    }
}

/// Whether a setting ends before `after`: the line does, or a space or the
/// next setting follows.
fn is_end(after: &[u8]) -> bool {
    after.first().is_none_or(|byte| is_space(*byte)) || starts_setting(after)
}

/// Whether `text` begins with a setting: a name, and an `=` with a value after
/// it.
pub(crate) fn starts_setting(text: &[u8]) -> bool {
    let name = scan::run(text, is_name);
    name > 0
        && text.get(name) == Some(&b'=')
        && text
            .get(name.saturating_add(1))
            .is_some_and(|byte| !b"= \t".contains(byte))
}

/// How long the value is that comes right after `=` in a query.
fn queried(rest: &[u8]) -> usize {
    let mut end = 0_usize;
    loop {
        end = end.saturating_add(scan::run(rest.get(end..).unwrap_or_default(), |byte| {
            !b" \t&;\"'\\".contains(&byte)
        }));
        match rest.get(end..) {
            // A path, and neither an escape nor a quote.
            Some([b'\\', next, ..]) if !b"\"'nrt\\".contains(next) => end = end.saturating_add(2),
            _ => return end,
        }
    }
}

/// How long the value is that comes right after an `=` written escaped, up to
/// what ends a value in a query, or `%26`.
fn escaped_end(rest: &[u8]) -> usize {
    let value = |byte: u8| !b" \t&;\"'\\%".contains(&byte);
    let mut end = scan::run(rest, value);
    while rest.get(end..).is_some_and(|more| {
        more.starts_with(b"%")
            && !more
                .get(..ESCAPED_AMPERSAND.len())
                .is_some_and(|sign| sign.eq_ignore_ascii_case(ESCAPED_AMPERSAND.as_bytes()))
    }) {
        let after = end.saturating_add(1);
        end = after.saturating_add(scan::run(rest.get(after..).unwrap_or_default(), value));
    }
    end
}

/// The pairs of a cookie header.
fn pairs(rest: &[u8]) -> Option<Range<usize>> {
    let mut end = pair(rest)?;
    loop {
        let more = rest.get(end..)?;
        let gap = scan::run(more.get(1..).unwrap_or_default(), is_space).saturating_add(1);
        match more.get(gap..).and_then(pair) {
            Some(next) if more.starts_with(b";") => {
                end = end.saturating_add(gap.saturating_add(next));
            }
            _ => return Some(0..end),
        }
    }
}

/// How long the pair is that `text` begins with.
fn pair(text: &[u8]) -> Option<usize> {
    let name = scan::run(scan::window(text), |byte| !b" \t=;\"'".contains(&byte));
    let value = text.get(name..)?.strip_prefix(b"=").filter(|_| name > 0)?;
    let value = scan::run(value, |byte| !b" \t;\"'".contains(&byte));
    Some(name.saturating_add(1).saturating_add(value))
}

/// How long the parameters are that `rest` begins with: `username="…", uri=…`.
fn parameters(rest: &[u8]) -> Option<usize> {
    let mut end = parameter(rest)?;
    loop {
        let more = rest.get(end..)?;
        let gap = scan::run(more, |byte| byte == b',' || is_space(byte));
        match more.get(gap..).and_then(parameter) {
            Some(next) if more.get(..gap)?.contains(&b',') => {
                end = end.saturating_add(gap.saturating_add(next));
            }
            _ => return Some(end),
        }
    }
}

/// How long the parameter is that `text` begins with.
fn parameter(text: &[u8]) -> Option<usize> {
    let name = scan::run(text, |byte| is_name(byte) || byte == b'*');
    let value = text.get(name..)?.strip_prefix(b"=").filter(|_| name > 0)?;
    let escapes = scan::run(value, |byte| byte == b'\\');
    let length = match value.get(escapes..)?.strip_prefix(b"\"") {
        Some(quoted) => {
            let end = scan::run(quoted, |byte| byte != b'"');
            escapes
                .saturating_add(1)
                .saturating_add(end.saturating_add(1).min(quoted.len()))
        }
        None => scan::run(value, |byte| byte != b',' && is_word(byte)),
    };
    (length > 0).then_some(name.saturating_add(1).saturating_add(length))
}

/// Whether a key may have `byte` in it.
fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_.-".contains(&byte)
}

/// Whether a word goes on at `byte`.
fn is_word(byte: u8) -> bool {
    !b" \t\"'\\".contains(&byte)
}

/// Whether `name` is spelled as a field and not as a word: joined, or with a
/// capital within it that is not all capitals.
fn is_field(name: &[u8]) -> bool {
    name.iter().any(|byte| matches!(byte, b'_' | b'-'))
        || name
            .windows(2)
            .any(|pair| matches!(pair, [b'a'..=b'z', b'A'..=b'Z']))
}

/// Whether what is after `name` and a colon is its value, also where more words
/// follow. `first_pass: ` may begin a sentence, and `DB_PASS: ` does not.
fn is_sure(name: &[u8]) -> bool {
    let pass = name.to_ascii_lowercase().ends_with(b"pass");
    keys::is_account(name) || (is_field(name) && !pass)
}

fn is_authorization(name: &[u8]) -> bool {
    name.to_ascii_lowercase().ends_with(b"authorization")
}

/// Whether `text` is one of `words`, in either case.
pub(crate) fn is_one_of(words: &[&str], text: &[u8]) -> bool {
    words
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word.as_bytes()))
}

#[cfg(test)]
mod tests;
