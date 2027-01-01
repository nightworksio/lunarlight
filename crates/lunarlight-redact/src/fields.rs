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
//! - a value may go on past its line, as a block, a here-document and a
//!   string left open do. Each key is told with where its value starts, an
//!   [`Opener`], and how far the value goes is told last, of a line whose
//!   other matches are known.
//!
//! It is read once, from the front, and [`scan`] says what keeps that linear.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::keys::{self, Keys};
use crate::scan::{self, Around, LOOK, is_space};
use crate::shape::{RANDOM, compiled};
use crate::spared;

pub(crate) mod flags;
pub(crate) mod opener;
mod tags;

use opener::{ENTRY, Form, KNOWN_TAG, Properties, here_in, last_here};
pub(crate) use opener::{Opener, Place};

/// A list or an object that holds something, and is no place for a value and no
/// block of source code: a string or a name with a value comes first.
pub(crate) const NESTED: &str = r#"^[\[{][\[{ \t]*(?:\\*["']|:?[A-Za-z0-9_.-]+[:=])"#;

/// A place for a value, and not one: `$TOKEN`, `{token}`, `<token>`, `***`.
pub(crate) const PLACE: &str =
    r"^(?:\$\{?[A-Z_][A-Z0-9_]*\}?|\{+[A-Za-z_. ]*\}*|<[A-Za-z_ -]+>|%s|\*+|[|>][+-]?)$";

/// The setting after one that has no value. What begins a value, with nothing of it
/// left, gives it none.
pub(crate) const NEXT: &str = r"^[A-Za-z0-9_.-]+=(?:[^= \t`<]|[`<]+[^`<({\[])";

/// A number as JSON writes one, which goes as a quoted marker after a quoted
/// key.
pub(crate) const NUMBER: &str = r"^-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?$";

/// The values JSON writes that are no text and no number, and so hold no
/// credential: left as they are after a quoted key.
pub(crate) const LITERALS: &[&str] = &["true", "false", "null"];

/// What says that the value is the lines below: the header of a block scalar
/// in YAML (1.2.2, 8.1.1), with the tag and the anchor that may stand before
/// it, in either order (6.9), and up to the sign of the comment that may
/// follow it, which blanks part from it (6.6).
///
/// The indicators after the sign are read wider than YAML has them, as `|0`
/// is, and so are the signs of a tag and an anchor: what is none to a reader
/// of YAML is no reason to show what is below it.
pub(crate) const BELOW: &str = r"^(?:![^ \t]*[ \t]+(?:&[^ \t]+[ \t]+)?|&[^ \t]+[ \t]+(?:![^ \t]*[ \t]+)?)?[|>][+0-9-]{0,2}(?:$|[ \t]+#)";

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
        known_tag: pattern(KNOWN_TAG)?,
        entry: pattern(ENTRY)?,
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
    known_tag: Regex,
    entry: Regex,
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

    /// The value in `line`, or what of it is on either side of the first single
    /// quote that a backslash is before, where it is between single quotes. A
    /// shell has the value end there, and another language does not: all of it
    /// goes but for the two signs, which are left for both to be read by, and
    /// the keys after it are looked for.
    fn parts(self, line: &[u8]) -> (Self, Option<Self>) {
        let Range { start, end } = self.value;
        let before = line.get(..start).unwrap_or_default();
        let text = line.get(self.value.clone()).unwrap_or_default();
        if !before.ends_with(b"'") {
            return (self, None);
        }
        let quote = scan::run(text, |byte| byte != b'\'');
        let first = text.get(..quote).unwrap_or_default();
        let escapes = scan::back(first, |byte| byte == b'\\');
        if quote == text.len() || escapes == quote {
            return (self, None);
        }
        let rest = start.saturating_add(quote).saturating_add(1)..end;
        let rest = Self {
            value: rest,
            ..self.clone()
        };
        let first = Self {
            value: start..start.saturating_add(escapes),
            ..self
        };
        (first, Some(rest))
    }
}

/// What a separator or a flag says of what follows it.
#[derive(Debug, Default)]
struct Read {
    /// The tag and the anchor before a value that may be passwords, and the
    /// value, in their order.
    found: Vec<Found>,
    /// The key, where its value may go on past the line.
    opener: Option<Opener>,
}

impl From<Found> for Read {
    fn from(found: Found) -> Self {
        Self {
            found: vec![found],
            opener: None,
        }
    }
}

impl Fields {
    pub(crate) fn new() -> Result<Self, RuleError> {
        PATTERNS.clone()
    }

    /// Where in `line`, a piece of one that stands at `place`, there is a value
    /// under one of `keys`, and which, and each key whose value may go on past
    /// the line. A name under one of `references` is no value.
    pub(crate) fn found(
        &self,
        line: &[u8],
        keys: &Keys,
        references: Option<&Keys>,
        place: Place,
    ) -> (Vec<Found>, Vec<Opener>) {
        let mut found = Vec::new();
        let mut openers = Vec::new();
        let mut answered = 0;
        let mut apostrophe = false;
        let mut tags = tags::Tags::default();
        let last = last_here(line);
        let site = Form::Flag.site(true, place.ends, last);
        let mut flags = flags::Flags::new(self, line, keys, references, site);
        // Where the query starts that every key after it is in, and the first
        // quote of each kind, if there is one.
        let first = |signs: &[u8]| scan::run(line, |byte| !signs.contains(&byte));
        let (query, double, single) = (first(b"?&"), first(b"\""), first(b"'"));
        for (at, byte) in line.iter().enumerate() {
            if *byte == b'<' {
                found.extend(tags.read(self, line, at, keys, references));
            }
            apostrophe ^= *byte == b'\'';
            // What is written within a value that goes is gone with it.
            if at < answered {
                continue;
            }
            let reads = match byte {
                b'=' | b':' => {
                    let behind = Behind {
                        here: last,
                        query: query < at,
                        quotes: Quotes {
                            double: double < at,
                            single: single < at,
                        },
                        apostrophe,
                    };
                    [self.separated(&mut flags, at, place, behind), None]
                }
                b'-' => flags.read(at),
                b'%' | b'\\' => {
                    let escaped = self.escaped(line, at, keys, references);
                    [escaped.map(Read::from), None]
                }
                _ => [None, None],
            };
            for read in reads.into_iter().flatten() {
                openers.extend(read.opener);
                for value in read.found {
                    let (first, rest) = value.parts(line);
                    answered = rest
                        .as_ref()
                        .map_or(first.value.end, |rest| rest.value.start);
                    let parts = std::iter::once(first).chain(rest);
                    found.extend(parts.filter(|part| !part.value.is_empty()));
                }
            }
        }
        found.extend(tags.unfinished(self, line));
        (found, openers)
    }

    /// What is said by the separator at `at` of the line of `flags`, where the name
    /// of a key is before it, and what is `behind` that.
    fn separated(
        &self,
        flags: &mut flags::Flags<'_>,
        at: usize,
        place: Place,
        behind: Behind,
    ) -> Option<Read> {
        let (line, keys, references) = (flags.line, flags.keys, flags.references);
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
        let from = at.saturating_add(separator).saturating_add(after);
        let spaced = closed < at || after > 0;
        let quoted = end < closed && !assigned;
        let written = Written::of(name, quoted, colon, spaced, behind);
        let form = Form::of(colon, after > 0);
        let indent = place.starts.then(|| indent(before.get(..start)?)).flatten();
        let header = colon && indent.is_some() && self.is_header(rest, place.ends);
        // With no blank before it, what looks like a tag begins the value, and
        // may hold another key.
        let tagged = header || (colon && after > 0);
        let Properties {
            words: given,
            at: first,
            stop,
        } = if tagged {
            self.before(rest, written, place, header, keys)
        } else {
            Properties::default()
        };
        // Before a flag that takes one, what looks like a tag or an anchor is the
        // value: the name of the command, or a password.
        let command = first > 0 && flags.takes(from.saturating_add(first));
        let placed =
            |range: &Range<usize>| from.saturating_add(range.start)..from.saturating_add(range.end);
        let mut read = Read {
            found: given
                .iter()
                .map(|word| Found::new(key, placed(word)))
                .collect(),
            opener: Some(Opener {
                key,
                at: from,
                form,
                indent,
                header,
                tagged: tagged && !command,
                stop,
            }),
        };
        let value = rest.get(first..)?;
        // Nothing is given here, or a note alone. What is below may be the
        // value.
        let noted = after > 0 && is_note(value, false);
        if header || command || stop.is_some() || value.is_empty() || noted {
            return Some(read);
        }
        let start = from.saturating_add(first);
        let site = form.site(after > 0, place.ends, behind.here);
        if let Some(here) = here_in(line, start, site) {
            let withheld = here.withheld(self, line).into_iter();
            read.found
                .extend(withheld.map(|part| Found::new(key, part)));
            return Some(read);
        }
        let look = scan::window(value);
        // `DB_PASSWORD= DB_HOST=localhost` sets nothing.
        let unset = assigned && closed == at && after > 0 && self.next.is_match(look);
        if unset || (matches!(written, Written::Colon { .. }) && self.is_sentence(name, look)) {
            read.opener = read.opener.filter(|_| value.starts_with(b"#"));
            return Some(read);
        }
        if let Some(noted) = self.noted(value, written, keys) {
            let noted = first..first.saturating_add(noted.end);
            read.found.push(Found::new(key, placed(&noted)));
            return Some(read);
        }
        // The quote that closes a quoted key says how many strings its JSON is
        // written in, and so where the string ends that all of it is in.
        let quote = matches!(written, Written::Quoted)
            .then(|| quoted_by(before.get(end..closed).unwrap_or_default()))
            .flatten()
            .map(|quote| end.saturating_add(quote.start)..end.saturating_add(quote.end));
        let found = self.valued(value, name, written, behind, quote);
        read.found.extend(
            found
                .filter(|(range, _)| {
                    let text = value.get(range.clone()).unwrap_or_default();
                    !is_no_value(keys, references, name, text)
                })
                .map(|(range, quote)| Found {
                    key,
                    value: placed(
                        &(first.saturating_add(range.start)..first.saturating_add(range.end)),
                    ),
                    quote,
                }),
        );
        Some(read)
    }

    /// The tag and the anchor that `rest`, what follows a key, begins with, and of them
    /// each word that is hidden. Any may be a password that looks like one.
    ///
    /// One that ends in the sign of a key is no name for an anchor, and goes. Of one
    /// that is a key its sign is left, and what is after that is the key's.
    fn before(
        &self,
        rest: &[u8],
        written: Written,
        place: Place,
        header: bool,
        keys: &Keys,
    ) -> Properties {
        let known = |end| rest.get(..end).is_some_and(|text| ends_in_name(text, keys));
        let mut read = self.properties(rest, place.ends, header, known);
        let stopped = |stop: usize| read.at.saturating_add(1)..stop.saturating_sub(1);
        let stopped = read.stop.map(stopped);
        read.words.extend(stopped);
        let sure = matches!(written, Written::Quoted | Written::Colon { sure: true });
        read.words.retain(|word| {
            let text = rest.get(word.clone()).unwrap_or_default();
            self.real(rest, word.clone()).is_some()
                && (sure || is_signed(text) || self.is_random(text))
        });
        read
    }

    /// Where the value is in `rest`, which follows the key called `name` and
    /// its separator, and the `quote` that closes the key where the marker is
    /// written between it.
    fn valued(
        &self,
        rest: &[u8],
        name: &[u8],
        written: Written,
        behind: Behind,
        quote: Option<Range<usize>>,
    ) -> Option<(Range<usize>, Option<Range<usize>>)> {
        let credentials = if is_authorization(name) {
            self.authorization(rest, written)
        } else {
            None
        };
        let level = quote.as_ref().map(|quote| quote.len().saturating_sub(1));
        let (value, whole) = credentials
            .map(|value| (value, false))
            .or_else(|| self.value(rest, written, behind.apostrophe, level))?;
        // After a quoted key the text is JSON, or written as JSON is, and a
        // marker in place of a number, a list or an object would leave it
        // neither. A value that starts past `rest`'s first byte is between
        // quotes, and a text. A list or an object whose bracket does not
        // close goes on past the line, and its marker is written as it is.
        if !matches!(written, Written::Quoted) || value.start > 0 {
            return Some((value, None));
        }
        let text = rest.get(value.clone())?;
        if LITERALS.iter().any(|literal| text == literal.as_bytes()) {
            return None;
        }
        let quote = quote.filter(|_| whole || self.number.is_match(text));
        Some((value, quote))
    }

    /// Where the value is in `rest`, which follows a key and its separator,
    /// and whether it is a list or an object that its bracket closes. `level`
    /// is the escapes of the quote that closes the key, where one does, and
    /// an `apostrophe` may be open before it.
    fn value(
        &self,
        rest: &[u8],
        written: Written,
        apostrophe: bool,
        level: Option<usize>,
    ) -> Option<(Range<usize>, bool)> {
        // Prose writes a word between backticks after a colon. One that none
        // closes on the line is a string that goes on. No string begins with more than
        // one.
        let around = Around {
            apostrophe,
            backtick: !rest.starts_with(b"``"),
            short: false,
        };
        if let Some((quote, start)) = scan::opening(rest, around) {
            let content = rest.get(start..)?;
            let closing = scan::closing(content, quote);
            let prose = matches!(written, Written::Colon { .. }) && quote.is_backtick();
            if !prose || closing.is_none() {
                let end = closing.map_or(content.len(), |closing| closing.start);
                return (end > 0).then(|| (start..start.saturating_add(end), false));
            }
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
            Written::Colon { sure } => pairs(rest).or_else(|| self.word(rest, sure, written)),
            Written::Assigned => self.word(rest, false, written),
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
            (None, Written::Assigned) => self.word(rest, known, written),
            (None, Written::Colon { sure }) => self.word(rest, known || sure, written),
            (None, Written::Quoted | Written::Joined { .. }) => self.word(rest, known, written),
        }?;
        Some(0..start.saturating_add(value.end))
    }

    /// The word `rest` begins with that ends in the sign of a key, and the `#` after it
    /// to the end, which is a note behind that word or the value of it: nothing says
    /// which. Where the word ends in one of `keys`, it is that key's.
    fn noted(&self, rest: &[u8], written: Written, keys: &Keys) -> Option<Range<usize>> {
        // What begins with one of these is read by what starts within it, and is not
        // read for each.
        let other = matches!(rest.first(), Some(b'[' | b'{' | b':' | b'=' | b'>'));
        if other || !matches!(written, Written::Colon { .. } | Written::Quoted) {
            return None;
        }
        let end = scan::run(rest, is_word);
        let (word, after) = rest.split_at_checked(end)?;
        let after = after.get(scan::run(after, is_space)..)?;
        let property = matches!(word.first(), Some(b'!' | b'&'));
        let either =
            is_signed(word) && is_note(after, property) && self.real(rest, 0..end).is_some();
        (either && !ends_in_name(word, keys)).then_some(0..rest.len())
    }

    /// The one word `rest` begins with, where it is a value: the last one, or
    /// `sure` to be, or random. Not where it reads as source code, in an
    /// assignment.
    fn word(&self, rest: &[u8], sure: bool, written: Written) -> Option<Range<usize>> {
        let (ends, code) = if matches!(written, Written::Assigned) {
            (SOURCE_ENDS, SOURCE)
        } else {
            (b"".as_slice(), b"".as_slice())
        };
        let end = scan::run(rest, is_word);
        let text = rest.get(..end)?;
        let stop = scan::back(text, |byte| b",;)}]".contains(&byte));
        let (word, after) = text.split_at_checked(stop)?;
        let source = |text: &[u8], signs: &[u8]| text.iter().any(|byte| signs.contains(byte));
        if word.is_empty() || source(after, ends) || source(scan::window(word), code) {
            return None;
        }
        // A line is read without the spaces it ends with, so a space is always
        // before something. In YAML that is a note where a `#` begins it, and
        // prose has one for a number, `see #12`. After a key it may begin the value of
        // that.
        let spaced = rest.get(end).copied().is_some_and(is_space);
        let noted = || {
            let next = rest.get(end..).unwrap_or_default();
            let next = next.get(scan::run(next, is_space)..).unwrap_or_default();
            let property = matches!(text.first(), Some(b'!' | b'&'));
            matches!(written, Written::Colon { .. }) && !is_signed(text) && is_note(next, property)
        };
        let last = !after.is_empty() || !spaced || noted();
        (sure || last || self.is_random(word))
            .then(|| self.real(rest, 0..stop))
            .flatten()
    }

    /// `value`, unless it is a place for one, or a word about one, or nothing.
    pub(crate) fn real(&self, rest: &[u8], value: Range<usize>) -> Option<Range<usize>> {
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
            scan::opening(look, Around::default()).is_none() && !random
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

impl Written {
    /// How the key called `name` is written, which is `quoted` or not, with a
    /// `colon` or another separator, `spaced` or not.
    fn of(name: &[u8], quoted: bool, colon: bool, spaced: bool, behind: Behind) -> Self {
        if quoted {
            Self::Quoted
        } else if colon {
            Self::Colon {
                sure: !spaced || is_sure(name),
            }
        } else if spaced {
            Self::Assigned
        } else {
            Self::Joined {
                behind,
                // A flag's value is one argument.
                sure: !name.starts_with(b"-") && is_sure(name),
            }
        }
    }
}

/// Whether `text` ends in the sign of a key before its value.
fn is_signed(text: &[u8]) -> bool {
    matches!(text.last(), Some(b':' | b'='))
}

/// Whether `text`, without the sign of a key it ends in, ends in the name of one of
/// `keys`.
fn ends_in_name(text: &[u8], keys: &Keys) -> bool {
    let text = text.split_last().map_or(text, |(_, before)| before);
    let end = scan::back(text, |byte| matches!(byte, b'\\' | b'"' | b'\'' | b']'));
    let name = text.get(..end).unwrap_or_default();
    position(name, scan::back(name, is_name), keys).is_some()
}

/// Whether `text` begins with a note, a `#` and a blank after it. After a
/// `property`, a word that begins as a tag or an anchor does, a `#` alone is
/// one.
fn is_note(text: &[u8], property: bool) -> bool {
    text.first() == Some(&b'#') && (property || text.get(1).copied().is_some_and(is_space))
}

/// What is before a key on its line that says where its value ends: a `?` or
/// an `&`, which puts it in a query, and a quote of either kind, which may
/// begin a string it is written in.
#[derive(Clone, Copy)]
struct Behind {
    /// Where the last `<<` of the line is, as [`last_here`] has it.
    here: Option<usize>,
    query: bool,
    quotes: Quotes,
    /// Whether an apostrophe before the key is open, which the next one may
    /// close.
    apostrophe: bool,
}

/// Which quotes are before a key on its line, each of which may begin the
/// string it is written in.
#[derive(Clone, Copy)]
struct Quotes {
    double: bool,
    single: bool,
}

impl Quotes {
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
/// nothing where that is more than a list's dashes, a mapping's `?` and `:`
/// and a quote.
fn indent(before: &[u8]) -> Option<usize> {
    let start = scan::back(before, |byte| matches!(byte, b'"' | b'\''));
    (scan::back(before, |byte| b" -?:\"'".contains(&byte)) == 0).then_some(start)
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
    let set = |byte: u8| !b" \t&;\\".contains(&byte) && !behind.quotes.ends(byte);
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
pub(crate) fn is_word(byte: u8) -> bool {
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
