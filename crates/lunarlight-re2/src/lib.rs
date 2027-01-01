//! Layer 1, values: a regular expression in RE2's syntax, as Go's
//! `regexp/syntax` parses it with the flags `regexp.Compile` gives it,
//! written as the Rust expression that matches the same text.
//!
//! A forge's CODEOWNERS file and a query of a metric's labels are written
//! by people who test them against a program in Go. The `regex` crate reads
//! nearly the same syntax, and the edges where it differs change what
//! matches, so [`rust`] writes each part out rather than passing it on:
//!
//! - `\d`, `\s`, `\w` and `\b` are ASCII in Go and Unicode in Rust, so they
//!   are written as their ASCII classes, and `\b` as Rust's ASCII word
//!   boundary;
//! - inside a class, Go reads `[`, `&&`, `--` and `~~` as characters, which
//!   Rust reads as a nested class and set operations, so every member is
//!   written as an escape;
//! - Go reads `\Q…\E`, octal escapes and a `{` that opens no repetition,
//!   and Rust does not, so each is written as the characters it stands for;
//! - Rust reads `a**`, `x{2}{3}`, `\<` and the flags `x`, `u` and `R`, which
//!   Go refuses, so they are refused here too, as is `(a{40}){40}`, whose
//!   repetitions within one another make more than a thousand;
//! - Go takes a group's name that starts with a digit, and one name given
//!   to two groups, which Rust refuses, so every group is written as a
//!   plain `(`, its name answered beside the text by [`written`];
//! - Go repeats the item before flags set alone, as `a(?i)*`, and Rust
//!   repeats nothing after them, so such flags are written after the
//!   repetition that follows them.
//!
//! What this does not read is refused with a reason, never read another
//! way: a Unicode class, `\pL` or `\p{Greek}`, is refused, as its tables
//! are not carried.
//!
//! The answer is a text, and what compiles it is the caller's: the bounds
//! on the compiled expression are set where it is built. Writing one takes
//! time linear in its length. The answers of Go's own tests are in
//! `vectors/re2/`, for every implementation that reads them.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_re2::rust;
//! use regex::Regex;
//!
//! // A label's matcher is anchored at both ends.
//! let written = rust(r"^(?:\d{3}|[a[]+)$")?;
//! let expression = Regex::new(&written)?;
//! assert!(expression.is_match("404"));
//! assert!(expression.is_match("[a"));
//! assert!(!expression.is_match("٣٣٣"));
//!
//! let refused = rust("a**").unwrap_err();
//! assert_eq!(refused.kind(), "not_re2");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// Every place in an expression is counted within it, and an overflow there
// would panic in a debug build: each sum saturates, which cannot.
#![deny(clippy::arithmetic_side_effects)]

// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;

use std::fmt;
use std::fmt::Write as _;

use lunarlight_said::Message;

/// The most times Go lets a counted repetition repeat, and those within one
/// another together.
const MOST_REPEAT: u32 = 1000;

/// The POSIX classes Go reads inside a class, each also Rust's.
const NAMED: [&str; 14] = [
    "alnum", "alpha", "ascii", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
    "space", "upper", "word", "xdigit",
];

/// What the expression so far ends with, which says whether a repetition
/// may follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing to repeat: the start, `(` or `|`.
    Nothing,
    /// Something to repeat.
    Item,
    /// A repetition whose operator is at this place, which Go refuses to
    /// repeat again.
    Repeat(usize),
}

/// The Rust expression that matches what Go's `expression` matches.
///
/// Every group that captures is written as a plain `(`, a named one too, so
/// the groups are numbered as Go numbers them; [`written`] also answers the
/// names Go gives them.
///
/// # Errors
///
/// What Go says is wrong with it, in Go's words, where Go refuses it, and
/// where it holds a Unicode class, which is not read.
pub fn rust(expression: &str) -> Result<String, Error> {
    written(expression).map(Written::into_text)
}

/// The Rust expression that matches what Go's `expression` matches, with the
/// name Go gives each of its groups.
///
/// # Errors
///
/// As [`rust`]'s.
pub fn written(expression: &str) -> Result<Written, Error> {
    let characters: Vec<char> = expression.chars().collect();
    let mut parser = Parser {
        characters: &characters,
        at: 0,
        out: String::with_capacity(expression.len().saturating_mul(2)),
        names: vec![None],
        open: Vec::new(),
        last: Last::Nothing,
        times: 1,
        most: 1,
        unnamed: false,
        held: String::new(),
    };
    parser.parse()?;
    Ok(Written {
        text: parser.out,
        names: parser.names,
    })
}

/// A Rust expression written from one of Go's, and the names of its groups.
///
/// A name changes nothing about what matches, and Go takes names the `regex`
/// crate refuses: one that starts with a digit, and one name given to two
/// groups. So no name is written into the text, and a caller that fills in
/// `$name`, as Go's `Expand` does, looks it up here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    text: String,
    names: Vec<Option<String>>,
}

impl Written {
    /// The Rust expression.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The Rust expression, taken out.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// The name of each group, in the order the groups open, as Go's
    /// `SubexpNames` lists them: the first is the whole match's, which has
    /// none, so a group's number is its place here. A group with no name
    /// has `None`.
    #[must_use]
    pub fn names(&self) -> &[Option<String>] {
        &self.names
    }
}

/// Why an expression is not RE2's, in Go's words, or is not read here.
///
/// The words quote the part of the expression they are about, as Go's do. An
/// expression may come from a stranger, so `Debug` leaves the words out, and
/// a caller that logs the sentence says so by asking for it.
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    why: Why,
    /// The part of the expression it is about, which the words quote.
    written: String,
}

/// What of Go's words an error says.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    Group,
    Opened,
    Nested,
    Argument,
    Count,
    Capture,
    Perl,
    Trailing,
    Escape,
    Bracket,
    Class,
    Unicode,
}

impl Error {
    /// The refusal of the part `written` of an expression, for `why`.
    const fn of(why: Why, written: String) -> Self {
        Self { why, written }
    }

    /// The one kind of refusal there is: `not_re2`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_re2"
    }
}

/// Go's sentences, such as ``missing closing ]: `[a` ``.
impl Error {
    fn message(&self) -> Message<'_> {
        let written = self.written.as_str();
        match self.why {
            Why::Group => messages::group(written),
            Why::Opened => messages::opened(written),
            Why::Nested => messages::nested(written),
            Why::Argument => messages::argument(written),
            Why::Count => messages::count(written),
            Why::Capture => messages::capture(written),
            Why::Perl => messages::perl(written),
            Why::Trailing => messages::trailing(),
            Why::Escape => messages::escape(written),
            Why::Bracket => messages::bracket(written),
            Why::Class => messages::class(written),
            Why::Unicode => messages::unicode(written),
        }
    }
}

lunarlight_said::says!(Error);

/// Its kind alone: the sentence quotes the expression.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error").field("kind", &self.kind()).finish()
    }
}

impl std::error::Error for Error {}

struct Parser<'text> {
    characters: &'text [char],
    at: usize,
    out: String,
    /// The name of each group that captures, the whole match's first.
    names: Vec<Option<String>>,
    /// The groups that are open, each with what `most` was before it.
    open: Vec<u32>,
    last: Last,
    /// How often the last item repeats what is in it, repetitions within one
    /// another multiplied: `(a{10}){20}` repeats two hundred times.
    times: u32,
    /// The most that an item before it in the same group repeats.
    most: u32,
    /// Whether no `:]` is left, so that it is looked for in vain once and
    /// not at each `[:`.
    unnamed: bool,
    /// Flags set alone, `(?i)`, not yet written: a repetition after them
    /// repeats the item before them, so they are written after it.
    held: String,
}

impl Parser<'_> {
    fn get(&self, at: usize) -> Option<char> {
        self.characters.get(at).copied()
    }

    /// The characters from `from` to `to`, as Go quotes them in an error.
    fn quoted(&self, from: usize, to: usize) -> String {
        self.characters
            .get(from..to.min(self.characters.len()))
            .unwrap_or_default()
            .iter()
            .collect()
    }

    fn parse(&mut self) -> Result<(), Error> {
        // Each step goes past a character at least.
        for _ in 0..self.characters.len() {
            let Some(character) = self.get(self.at) else {
                break;
            };
            if !self.repeats(character)? {
                self.release();
            }
            match character {
                '(' => self.group()?,
                '|' => {
                    self.out.push('|');
                    self.item();
                    self.last = Last::Nothing;
                    self.at = self.at.saturating_add(1);
                }
                ')' => {
                    let Some(before) = self.open.pop() else {
                        // Go quotes the whole expression, and not the `)`.
                        let whole = self.quoted(0, self.characters.len());
                        return Err(Error::of(Why::Opened, whole));
                    };
                    self.out.push(')');
                    self.times = self.times.max(self.most);
                    self.most = before;
                    self.last = Last::Item;
                    self.at = self.at.saturating_add(1);
                }
                '^' | '$' | '.' => {
                    self.out.push(character);
                    self.item();
                    self.at = self.at.saturating_add(1);
                }
                '[' => {
                    let class = self.class()?;
                    self.out.push_str(&class);
                    self.item();
                }
                '*' | '+' | '?' => self.repeat(self.at.saturating_add(1), self.times)?,
                '{' => {
                    if let Some((after, times)) = self.counted()? {
                        self.repeat(after, times)?;
                    } else {
                        literal(&mut self.out, '{');
                        self.item();
                        self.at = self.at.saturating_add(1);
                    }
                }
                '\\' => self.escape()?,
                other => {
                    literal(&mut self.out, other);
                    self.item();
                    self.at = self.at.saturating_add(1);
                }
            }
        }
        self.release();
        if !self.open.is_empty() {
            return Err(Error::of(Why::Group, self.quoted(0, self.characters.len())));
        }
        Ok(())
    }

    /// Goes on to an item that repeats nothing yet.
    fn item(&mut self) {
        self.most = self.most.max(self.times);
        self.times = 1;
        self.last = Last::Item;
    }

    /// Goes into a group.
    fn enter(&mut self) {
        self.item();
        self.open.push(self.most);
        self.most = 1;
        self.last = Last::Nothing;
    }

    /// Whether `character`, at `self.at`, starts a repetition.
    fn repeats(&self, character: char) -> Result<bool, Error> {
        match character {
            '*' | '+' | '?' => Ok(true),
            '{' => Ok(self.counted()?.is_some()),
            _ => Ok(false),
        }
    }

    /// Writes the flags that are held.
    fn release(&mut self) {
        self.out.push_str(&std::mem::take(&mut self.held));
    }

    /// A repetition operator, from `self.at` up to `after`, and the `?`
    /// after it that makes it lazy. With it the item repeats `times` times.
    fn repeat(&mut self, mut after: usize, times: u32) -> Result<(), Error> {
        if self.get(after) == Some('?') {
            after = after.saturating_add(1);
        }
        let written = self.quoted(self.at, after);
        match self.last {
            Last::Repeat(first) => {
                let both = self.quoted(first, after);
                return Err(Error::of(Why::Nested, both));
            }
            Last::Nothing => {
                return Err(Error::of(Why::Argument, written));
            }
            Last::Item => {}
        }
        if times > MOST_REPEAT {
            return Err(Error::of(Why::Count, written));
        }
        self.times = times;
        self.out.push_str(&written);
        self.last = Last::Repeat(self.at);
        self.at = after;
        Ok(())
    }

    /// Where a counted repetition at `self.at`, `{n}`, `{n,}` or `{n,m}`,
    /// ends, as Go's `parseRepeat` reads one, and how often the last item
    /// repeats with it; `None` where the `{` opens none and is a character.
    ///
    /// # Errors
    ///
    /// Where it repeats more than a thousand times, or its most is below its
    /// least, which Go refuses.
    fn counted(&self) -> Result<Option<(usize, u32)>, Error> {
        let Some((least, most, after)) = self.count() else {
            return Ok(None);
        };
        let past = |count: u32| count > MOST_REPEAT;
        if past(least) || most.is_some_and(|most| past(most) || most < least) {
            return Err(Error::of(Why::Count, self.quoted(self.at, after)));
        }
        let times = match most {
            // What is repeated no times is not there, whatever it repeats.
            Some(0) => 1,
            Some(most) => self.times.saturating_mul(most),
            None => self.times.saturating_mul(least.max(1)),
        };
        Ok(Some((after, times)))
    }

    /// A counted repetition's least, its most where it has one, and where
    /// it ends.
    fn count(&self) -> Option<(u32, Option<u32>, usize)> {
        let (least, mut at) = self.integer(self.at.saturating_add(1))?;
        let most = match self.get(at)? {
            ',' => {
                at = at.saturating_add(1);
                if self.get(at)? == '}' {
                    None
                } else {
                    let (most, after) = self.integer(at)?;
                    at = after;
                    Some(most)
                }
            }
            _ => Some(least),
        };
        (self.get(at)? == '}').then_some((least, most, at.saturating_add(1)))
    }

    /// The decimal number at `at`, at most `u32::MAX`, and where it ends;
    /// `None` where there is none, or it starts with a `0` that is not all
    /// of it, as Go reads no leading zero.
    fn integer(&self, at: usize) -> Option<(u32, usize)> {
        let digits: Vec<u32> = self
            .characters
            .get(at..)?
            .iter()
            .map_while(|character| character.to_digit(10))
            .collect();
        if digits.is_empty() || (digits.len() > 1 && digits.first() == Some(&0)) {
            return None;
        }
        let value = digits.iter().fold(0_u32, |read, digit| {
            read.saturating_mul(10).saturating_add(*digit)
        });
        Some((value, at.saturating_add(digits.len())))
    }

    /// A `(`: a group, a named group, or flags.
    fn group(&mut self) -> Result<(), Error> {
        let from = self.at;
        if self.get(from.saturating_add(1)) != Some('?') {
            self.out.push('(');
            self.names.push(None);
            self.enter();
            self.at = from.saturating_add(1);
            return Ok(());
        }
        let named = match (
            self.get(from.saturating_add(2)),
            self.get(from.saturating_add(3)),
        ) {
            (Some('P'), Some('<')) => Some(from.saturating_add(4)),
            (Some('<'), _) => Some(from.saturating_add(3)),
            _ => None,
        };
        // Go reads a name only where something is after the `<`, and takes one
        // that ends the expression for a flag it does not know.
        if let Some(begin) = named.filter(|begin| self.get(*begin).is_some()) {
            return self.named(begin);
        }
        self.flags()
    }

    /// A named group, its name starting at `begin`.
    fn named(&mut self, begin: usize) -> Result<(), Error> {
        let rest = self.characters.get(begin..).unwrap_or_default();
        let Some(length) = rest.iter().position(|character| *character == '>') else {
            return Err(Error::of(
                Why::Capture,
                self.quoted(self.at, self.characters.len()),
            ));
        };
        let name: String = rest.get(..length).unwrap_or_default().iter().collect();
        let end = begin.saturating_add(length).saturating_add(1);
        if name.is_empty()
            || !name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return Err(Error::of(Why::Capture, self.quoted(self.at, end)));
        }
        self.out.push('(');
        self.names.push(Some(name));
        self.enter();
        self.at = end;
        Ok(())
    }

    /// Flags, `(?i)`, or a group that sets them, `(?i:…)`, as Go's
    /// `parsePerlFlags` reads them: `i`, `m`, `s` and `U`, and after one
    /// `-` the flags to clear, at least one.
    fn flags(&mut self) -> Result<(), Error> {
        let mut set: Vec<char> = Vec::new();
        let mut cleared: Vec<char> = Vec::new();
        let mut clearing = false;
        let mut flagged = false;
        let mut at = self.at.saturating_add(2);
        let refused = |at: usize, parser: &Self| {
            Error::of(Why::Perl, parser.quoted(parser.at, at.saturating_add(1)))
        };
        loop {
            let Some(character) = self.get(at) else {
                return Err(refused(at, self));
            };
            match character {
                'i' | 'm' | 's' | 'U' => {
                    let into = if clearing { &mut cleared } else { &mut set };
                    if !into.contains(&character) {
                        into.push(character);
                    }
                    flagged = true;
                }
                '-' if !clearing => {
                    clearing = true;
                    flagged = false;
                }
                ':' | ')' if !clearing || flagged => {
                    set.retain(|flag| !cleared.contains(flag));
                    let mut flags: String = set.iter().collect();
                    if !cleared.is_empty() {
                        flags.push('-');
                        flags.extend(cleared.iter());
                    }
                    if character == ':' {
                        let _ = write!(self.out, "(?{flags}:");
                        self.enter();
                    } else {
                        if !flags.is_empty() {
                            let _ = write!(self.held, "(?{flags})");
                        }
                        if matches!(self.last, Last::Repeat(_)) {
                            self.last = Last::Item;
                        }
                    }
                    self.at = at.saturating_add(1);
                    return Ok(());
                }
                _ => return Err(refused(at, self)),
            }
            at = at.saturating_add(1);
        }
    }

    /// A `\` outside a class.
    fn escape(&mut self) -> Result<(), Error> {
        let from = self.at;
        let after = from.saturating_add(2);
        let written = match self.get(from.saturating_add(1)) {
            Some('A') => Some("\\A"),
            Some('z') => Some("\\z"),
            Some('b') => Some("(?-u:\\b)"),
            Some('B') => Some("(?-u:\\B)"),
            _ => None,
        };
        if let Some(written) = written {
            self.out.push_str(written);
            self.item();
            self.at = after;
            return Ok(());
        }
        match self.get(from.saturating_add(1)) {
            Some('Q') => {
                self.quote(after);
                Ok(())
            }
            Some('p' | 'P') => Err(unicode(self.quoted(from, after))),
            Some(group) if perl(group, false).is_some() => {
                self.out.push_str(&perl(group, false).unwrap_or_default());
                self.item();
                self.at = after;
                Ok(())
            }
            _ => {
                let (character, end) = self.escaped(from)?;
                literal(&mut self.out, character);
                self.item();
                self.at = end;
                Ok(())
            }
        }
    }

    /// `\Q…\E` from `from`: every character up to `\E`, or to the end,
    /// stands for itself.
    fn quote(&mut self, from: usize) {
        let mut at = from;
        while let Some(character) = self.get(at) {
            if character == '\\' && self.get(at.saturating_add(1)) == Some('E') {
                at = at.saturating_add(2);
                break;
            }
            literal(&mut self.out, character);
            self.item();
            at = at.saturating_add(1);
        }
        if matches!(self.last, Last::Repeat(_)) {
            self.last = Last::Item;
        }
        self.at = at;
    }

    /// The character the escape at `from` stands for, as Go's `parseEscape`
    /// reads one, and where it ends.
    fn escaped(&self, from: usize) -> Result<(char, usize), Error> {
        let Some(written) = self.get(from.saturating_add(1)) else {
            return Err(Error::of(Why::Trailing, String::new()));
        };
        let mut at = from.saturating_add(2);
        let invalid = |to: usize| Error::of(Why::Escape, self.quoted(from, to));
        let octal = |at: usize| self.get(at).and_then(|digit| digit.to_digit(8));
        let value = match written {
            '1'..='7' if octal(at).is_none() => return Err(invalid(at)),
            '0'..='7' => {
                let mut value = written.to_digit(8).unwrap_or_default();
                for _ in 0..2 {
                    let Some(digit) = octal(at) else { break };
                    value = value.saturating_mul(8).saturating_add(digit);
                    at = at.saturating_add(1);
                }
                value
            }
            'x' => {
                let (value, end) = self.hex(at).map_err(invalid)?;
                at = end;
                value
            }
            'a' => 0x07,
            'f' => 0x0c,
            'n' => 0x0a,
            'r' => 0x0d,
            't' => 0x09,
            'v' => 0x0b,
            punctuation if punctuation.is_ascii() && !punctuation.is_ascii_alphanumeric() => {
                u32::from(punctuation)
            }
            _ => return Err(invalid(at)),
        };
        let character = char::from_u32(value).ok_or_else(|| invalid(at))?;
        Ok((character, at))
    }

    /// The hexadecimal escape after `\x` at `at`: two digits, or any number
    /// of them in braces, at least one, at most `10FFFF`; and where it ends.
    ///
    /// # Errors
    ///
    /// Where it is none, with how far Go reads it, which its words quote:
    /// two characters whatever they are, and in braces to the first that is
    /// no digit or takes the number past the most.
    fn hex(&self, at: usize) -> Result<(u32, usize), usize> {
        let digit = |at: usize| self.get(at).and_then(|digit| digit.to_digit(16));
        let mut at = at;
        if self.get(at) != Some('{') {
            let end = at.saturating_add(2);
            let (high, low) = digit(at).zip(digit(at.saturating_add(1))).ok_or(end)?;
            return Ok((high.saturating_mul(16).saturating_add(low), end));
        }
        let mut value = None;
        loop {
            at = at.saturating_add(1);
            let end = at.saturating_add(1);
            if self.get(at) == Some('}') {
                return value.map(|value| (value, end)).ok_or(end);
            }
            let read = value.unwrap_or(0_u32).saturating_mul(16);
            let read = read.saturating_add(digit(at).ok_or(end)?);
            if read > u32::from(char::MAX) {
                return Err(end);
            }
            value = Some(read);
        }
    }

    /// A class from `self.at`, as Go's `parseClass` reads one, written as a
    /// Rust class whose every member is an escape.
    fn class(&mut self) -> Result<String, Error> {
        let from = self.at;
        let mut at = from.saturating_add(1);
        let mut class = String::from("[");
        if self.get(at) == Some('^') {
            class.push('^');
            at = at.saturating_add(1);
        }
        let missing =
            |parser: &Self| Error::of(Why::Bracket, parser.quoted(from, parser.characters.len()));
        let mut first = true;
        // Each step goes past a character at least.
        for _ in 0..self.characters.len() {
            let Some(character) = self.get(at) else { break };
            if character == ']' && !first {
                class.push(']');
                self.at = at.saturating_add(1);
                return Ok(class);
            }
            first = false;
            let named = character == '[' && self.get(at.saturating_add(1)) == Some(':');
            if let Some(end) = if named { self.named_class(at)? } else { None } {
                class.push_str(&self.quoted(at, end));
                at = end;
                continue;
            }
            let next = self.get(at.saturating_add(1));
            if character == '\\' {
                if let Some('p' | 'P') = next {
                    return Err(unicode(self.quoted(at, at.saturating_add(2))));
                }
                if let Some(within) = next.and_then(|group| perl(group, true)) {
                    class.push_str(&within);
                    at = at.saturating_add(2);
                    continue;
                }
            }
            let begin = at;
            let (low, after) = self.member(at).ok_or_else(|| missing(self))??;
            at = after;
            let mut high = low;
            let dash = self.get(at) == Some('-');
            if dash && self.get(at.saturating_add(1)).is_some_and(|end| end != ']') {
                let (end, after) = self
                    .member(at.saturating_add(1))
                    .ok_or_else(|| missing(self))??;
                if end < low {
                    return Err(Error::of(Why::Class, self.quoted(begin, after)));
                }
                high = end;
                at = after;
            }
            push(&mut class, low);
            if high != low {
                class.push('-');
                push(&mut class, high);
            }
        }
        Err(missing(self))
    }

    /// The POSIX class `[:name:]` at `at`, where it ends; `None` where no
    /// `:]` closes it, and its `[` is a member.
    fn named_class(&mut self, at: usize) -> Result<Option<usize>, Error> {
        if self.unnamed {
            return Ok(None);
        }
        let rest = self
            .characters
            .get(at.saturating_add(2)..)
            .unwrap_or_default();
        let Some(length) = rest.windows(2).position(|pair| pair == [':', ']']) else {
            self.unnamed = true;
            return Ok(None);
        };
        let end = at
            .saturating_add(2)
            .saturating_add(length)
            .saturating_add(2);
        let name: String = rest.get(..length).unwrap_or_default().iter().collect();
        let bare = name.strip_prefix('^').unwrap_or(&name);
        if NAMED.contains(&bare) {
            Ok(Some(end))
        } else {
            Err(Error::of(Why::Class, self.quoted(at, end)))
        }
    }

    /// The member of a class at `at`, a character or an escape, and where it
    /// ends; `None` where the class ends first.
    fn member(&self, at: usize) -> Option<Result<(char, usize), Error>> {
        let character = self.get(at)?;
        Some(if character == '\\' {
            self.escaped(at)
        } else {
            Ok((character, at.saturating_add(1)))
        })
    }
}

/// Why a Unicode class is not read.
fn unicode(written: String) -> Error {
    Error::of(Why::Unicode, written)
}

/// The ASCII class of Go's Perl class `\group`, written to stand alone or,
/// `within` a class, to be one of its members; `None` where `group` is none.
fn perl(group: char, within: bool) -> Option<String> {
    let (members, negated) = match group {
        'd' => ("0-9", false),
        'D' => ("0-9", true),
        's' => ("\\x{9}\\x{A}\\x{C}\\x{D}\\x{20}", false),
        'S' => ("\\x{9}\\x{A}\\x{C}\\x{D}\\x{20}", true),
        'w' => ("0-9A-Za-z_", false),
        'W' => ("0-9A-Za-z_", true),
        _ => return None,
    };
    Some(match (negated, within) {
        (false, true) => members.to_owned(),
        (false, false) => format!("[{members}]"),
        (true, _) => format!("[^{members}]"),
    })
}

/// `character` written to stand for itself in a Rust expression.
fn literal(out: &mut String, character: char) {
    if character.is_ascii_alphanumeric() {
        out.push(character);
    } else {
        push(out, character);
    }
}

/// `character` written as a hexadecimal escape, which stands for itself
/// anywhere, in a class too.
fn push(out: &mut String, character: char) {
    let _ = write!(out, "\\x{{{:X}}}", u32::from(character));
}

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why an
/// expression is not read into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tests;
