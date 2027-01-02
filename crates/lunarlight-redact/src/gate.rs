//! The gate a text passes before anyone is handed it, and the proof that it
//! did.
//!
//! A redactor removes what it knows, and what it does not know stays. So a
//! text that must not hold a secret is checked once more, for the secrets
//! the caller holds, before it is written. The gate shares no code with the
//! [`Redactor`]: a fault in what removes a secret must not also hide it. And
//! it reads a text in each of the ways [`Gate`] names, one within another.
//!
//! Every reading is one more place to look, and none takes the place of
//! another: a reading that is wrong of a text finds nothing in it, and the
//! right one is made beside it. So a way more to read can only find more, and
//! where two readings disagree the one that finds a secret is believed.

use std::collections::BTreeMap;
use std::fmt;

use aho_corasick::AhoCorasick;
use lunarlight_encoding::percent;
use lunarlight_encoding::{decode_base64_lenient, hex_digit};
use lunarlight_secret::Secret;
use serde::{Serialize, Serializer};

use crate::error::RuleError;
use crate::redactor::Redactor;
use crate::rules;

/// How often a text is decoded again, and read once more: a secret that is
/// escaped in JSON that is Base64 in JSON is three deep.
pub const MOST_LAYERS: usize = 3;

/// What looks for known secrets.
///
/// It reads a text as it is, and as these write one, each of them as many as
/// [`MOST_LAYERS`] deep:
///
/// - JSON, a URL, a form, and XML and HTML;
/// - Base64 in either alphabet and hexadecimal, broken in lines or not;
/// - quoted-printable, as a mail writes it;
/// - UTF-16 in either order, as PowerShell's `-EncodedCommand` holds it in
///   Base64, where three of its characters in a row are of Latin.
///
/// In each it looks for a secret broken over lines too, with or without
/// blanks before and after each break. Another encoding, such as Base32, is
/// not read, and a secret it was not given it does not find: it answers for
/// the secrets it holds.
///
/// Its `Debug` says how many secrets it holds, and none of them.
#[derive(Clone)]
pub struct Gate {
    secrets: AhoCorasick,
    /// How many it holds.
    count: usize,
    /// The length of the shortest, or nothing where there is none.
    shortest: Option<usize>,
}

impl fmt::Debug for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gate")
            .field("secrets", &self.count)
            .finish_non_exhaustive()
    }
}

impl Gate {
    /// A gate for `secrets`. A blank one is left out: it is in every text.
    ///
    /// # Errors
    ///
    /// [`RuleError::Known`] where they are too many, or too long, to be
    /// looked for at once.
    pub fn new(secrets: &[Secret<String>]) -> Result<Self, RuleError> {
        let values = || {
            secrets
                .iter()
                .map(Secret::expose)
                .filter(|value| !value.trim().is_empty())
                .map(String::as_bytes)
        };
        Ok(Self {
            secrets: rules::exact(&values().collect::<Vec<_>>())?,
            count: values().count(),
            shortest: values().map(<[u8]>::len).min(),
        })
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[must_use]
    pub fn finds(&self, text: &[u8]) -> bool {
        let mut read = Read::new(text.len());
        self.shortest
            .is_some_and(|shortest| self.within(text, shortest, MOST_LAYERS, &mut read))
    }

    /// Whether `text`, or a reading of it `depth` deep, holds a secret. Each
    /// reading is made when the ones before it found nothing, so no more than
    /// one a layer is held beside what was `read`.
    fn within(&self, text: &[u8], shortest: usize, depth: usize, read: &mut Read) -> bool {
        if self.secrets.is_match(text) || unbroken(text).any(|whole| self.secrets.is_match(&whole))
        {
            return true;
        }
        let Some(left) = depth.checked_sub(1) else {
            return false;
        };
        for reading in readings(text, shortest) {
            if read.holds(&reading, left) {
                continue;
            }
            if self.within(&reading, shortest, left, read) {
                return true;
            }
            read.keep(reading, left);
        }
        false
    }

    /// `text`, as checked: the proof that the gate found no secret in it.
    ///
    /// # Errors
    ///
    /// [`Leak`] where it holds one, which says nothing of which or where.
    pub fn check(&self, text: &str) -> Result<Checked, Leak> {
        if self.finds(text.as_bytes()) {
            Err(Leak)
        } else {
            Ok(Checked(text.to_owned()))
        }
    }

    /// `text` as `redactor` writes it, and then checked: what a caller that
    /// writes a text where others read it does.
    ///
    /// # Errors
    ///
    /// [`Leak`] where the redactor left a secret in it.
    pub fn redacted(&self, redactor: &Redactor, text: &str) -> Result<Checked, Leak> {
        self.check(&redactor.text(text))
    }
}

/// A text the [`Gate`] found no secret in.
///
/// It has no `From`, no `Default` and no `Deserialize`: the one way to one is
/// through a gate, so a type that holds its texts as `Checked` holds nothing
/// that was not checked. It serialises as the text.
///
/// ```compile_fail
/// let checked = lunarlight_redact::Checked(String::from("anything"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Checked(String);

impl Checked {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text, owned.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl AsRef<str> for Checked {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Checked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Checked {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// Why a text is not [`Checked`]: the gate found a secret in it.
///
/// It says neither which nor where, so that passing it on tells nobody what
/// the secret is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leak;

impl Leak {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        "leak"
    }
}

impl fmt::Display for Leak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the text holds a known secret")
    }
}

impl std::error::Error for Leak {}

/// The readings no secret was found in, each with how many layers below it
/// were read, so that what two orders of the same escapes come to is read
/// once.
///
/// What is found in a text is settled by the text and by how deep it is read,
/// and reading deeper finds no less. So a reading that held nothing holds
/// nothing again as deep or less deep, and one that is to be read deeper is
/// read again.
struct Read {
    found_nothing: BTreeMap<Vec<u8>, usize>,
    /// How many bytes more are kept. A reading past it is not kept, and is
    /// read again where it comes again, which costs time and loses nothing.
    room: usize,
}

impl Read {
    /// How many times the text's own length is kept at the most.
    const MOST: usize = 16;

    fn new(length: usize) -> Self {
        Self {
            found_nothing: BTreeMap::new(),
            room: length.saturating_mul(Self::MOST),
        }
    }

    /// Whether `reading` was read `depth` deep or deeper.
    fn holds(&self, reading: &[u8], depth: usize) -> bool {
        self.found_nothing
            .get(reading)
            .is_some_and(|read| *read >= depth)
    }

    /// Keeps `reading`, read `depth` deep, which it does not hold as deep.
    fn keep(&mut self, reading: Vec<u8>, depth: usize) {
        if let Some(read) = self.found_nothing.get_mut(&reading) {
            *read = depth;
        } else if let Some(room) = self.room.checked_sub(reading.len()) {
            self.room = room;
            self.found_nothing.insert(reading, depth);
        }
    }
}

/// What reads the bytes of a text another way.
type Reads = fn(&[u8]) -> Vec<u8>;

/// Each escape, by the sign it starts with. A text without the sign has none
/// of them and reads as it is, so it is not read for it.
const ESCAPES: [(u8, Reads); 5] = [
    (b'\\', |text| decoded(text, escape)),
    (b'%', percent::decode),
    (b'&', |text| decoded(text, entity)),
    (b'+', spaced),
    (b'=', |text| decoded(text, printable)),
];

/// `text` read in each way a secret may be written in it, where that is
/// another text, each made as it is asked for. A secret is at least
/// `shortest` long.
///
/// A reading that is the text itself is left out: the text was looked
/// through, and is read deeper than the reading would be.
fn readings(text: &[u8], shortest: usize) -> impl Iterator<Item = Vec<u8>> {
    let escapes = ESCAPES
        .into_iter()
        .filter(move |(sign, _)| text.contains(sign))
        .map(move |(_, reads)| reads(text));
    let base64 = std::iter::once_with(move || runs(text, shortest, true, base64_sign))
        .flat_map(|runs| (0..4).map(move |skip| from_base64(&runs, skip)));
    // Read line by line as well as across its lines: where several runs are
    // read as one, each is read from the same place of its own.
    let broken = text.iter().copied().any(is_break);
    let digits = [false, true]
        .into_iter()
        .filter(move |joined| broken || !joined)
        .map(move |joined| runs(text, shortest, joined, hexadecimal))
        .flat_map(|runs| (0..2).map(move |skip| from_hex(&runs, skip)));
    escapes
        .chain(base64)
        .chain(digits)
        .chain(std::iter::once_with(move || from_utf16(text)).flatten())
        .filter(move |reading| !reading.is_empty() && reading.as_slice() != text)
}

/// Whether `byte` ends a line.
const fn is_break(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// Whether `byte` is a blank within a line.
const fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// `text` with its lines joined, as they are and without the blanks at the
/// ends of each, for a secret a mail, a terminal or a document folded over
/// them. Nothing where it is of one line.
///
/// They are looked through and read no deeper: an escape is read before the
/// lines are joined as well as after, and Base64, hexadecimal and
/// quoted-printable join their own.
fn unbroken(text: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    type Kept = fn(&[u8]) -> &[u8];
    let trimmed: [Kept; 2] = [
        |line| line,
        |line| {
            let start = line.iter().position(|byte| !is_blank(*byte));
            let end = line.iter().rposition(|byte| !is_blank(*byte));
            start
                .zip(end)
                .and_then(|(start, end)| line.get(start..=end))
                .unwrap_or_default()
        },
    ];
    let broken = text.iter().copied().any(is_break);
    trimmed
        .into_iter()
        .filter(move |_| broken)
        .map(move |trimmed| {
            text.split(|byte| is_break(*byte))
                .flat_map(trimmed)
                .copied()
                .collect()
        })
}

/// `text` with each `+` a space, as a form writes one.
fn spaced(text: &[u8]) -> Vec<u8> {
    let spaced = |byte: &u8| if *byte == b'+' { b' ' } else { *byte };
    text.iter().map(spaced).collect()
}

/// What an escape says, and what is after it.
type Escaped<'t> = Option<(Vec<u8>, &'t [u8])>;

/// `text` with what `one` reads in place of each escape it starts with.
fn decoded(mut text: &[u8], one: fn(&[u8]) -> Escaped<'_>) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    while let Some((first, after)) = text.split_first() {
        if let Some((said, after)) = one(text) {
            out.extend(said);
            text = after;
        } else {
            out.push(*first);
            text = after;
        }
    }
    out
}

/// The number `digits` write in hexadecimal, in either case; nothing where
/// one is no hexadecimal digit. Every escape the crate reads that names a
/// byte or a character by its number is read here.
pub(crate) fn hex(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |number, digit| {
        Some(
            number
                .saturating_mul(16)
                .saturating_add(u32::from(hex_digit(*digit)?)),
        )
    })
}

fn character(code: u32) -> Option<Vec<u8>> {
    Some(char::from_u32(code)?.to_string().into_bytes())
}

/// `\/` and `/`, as JSON writes a character.
fn escape(text: &[u8]) -> Escaped<'_> {
    match text {
        [b'\\', b'u', a, b, c, d, after @ ..] => Some((character(hex(&[*a, *b, *c, *d])?)?, after)),
        [b'\\', sign, after @ ..] => {
            let said = match sign {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                _ => *sign,
            };
            Some((vec![said], after))
        }
        _ => None,
    }
}

/// `&amp;` and `&#x2F;`, as XML and HTML write a character.
fn entity(text: &[u8]) -> Escaped<'_> {
    const LONGEST: usize = 8;
    let written = text.strip_prefix(b"&")?;
    let end = written
        .iter()
        .take(LONGEST)
        .position(|byte| *byte == b';')?;
    let (name, after) = written.split_at(end);
    let said = match std::str::from_utf8(name).ok()? {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        name => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(digits) => hex(digits.as_bytes())?,
                None => number.parse().ok()?,
            };
            character(code)?
        }
    };
    Some((said, after.strip_prefix(b";")?))
}

/// `=2F`, and a `=` that ends a line, as quoted-printable writes a byte and
/// breaks a line that is too long: nothing of the break is of the text. A
/// mail may have put blanks before the break on its way (RFC 2045, section
/// 6.7).
fn printable(text: &[u8]) -> Escaped<'_> {
    let written = text.strip_prefix(b"=")?;
    if let [high, low, after @ ..] = written
        && let Some(byte) = hex(&[*high, *low])
    {
        return Some((vec![u8::try_from(byte).ok()?], after));
    }
    let blanks = written.iter().take_while(|byte| is_blank(**byte)).count();
    let broken = written.get(blanks..)?;
    let after = broken
        .strip_prefix(b"\r\n")
        .or_else(|| broken.strip_prefix(b"\n"))
        .or_else(|| broken.strip_prefix(b"\r"))?;
    Some((Vec::new(), after))
}

/// Each run in `text` of the bytes that are `sign`s, as the signs they are,
/// of `shortest` or more: a shorter one says no secret whole. Where the lines
/// are `joined`, a run goes on past the end of one.
fn runs(text: &[u8], shortest: usize, joined: bool, sign: fn(u8) -> Option<u8>) -> Vec<Vec<u8>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    // The end of the text ends a run as well.
    for byte in text.iter().copied().map(Some).chain([None]) {
        if let Some(sign) = byte.and_then(sign) {
            run.push(sign);
        } else if byte.is_none_or(|byte| !(joined && is_break(byte))) {
            if run.len() >= shortest {
                runs.push(std::mem::take(&mut run));
            }
            run.clear();
        }
    }
    runs
}

/// The character of Base64 that `byte` is, where it is one. A URL has signs
/// of its own for two of them.
const fn base64_sign(byte: u8) -> Option<u8> {
    match byte {
        b'-' | b'+' => Some(b'+'),
        b'_' | b'/' => Some(b'/'),
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => Some(byte),
        _ => None,
    }
}

/// `byte`, where it is a hexadecimal digit.
fn hexadecimal(byte: u8) -> Option<u8> {
    byte.is_ascii_hexdigit().then_some(byte)
}

/// What the `runs` of Base64 say, read from the character `skip` of each: a
/// run may start before the secret's own does, as after a `/`, and one of
/// four places is where that begins a byte.
fn from_base64(runs: &[Vec<u8>], skip: usize) -> Vec<u8> {
    runs.iter()
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| {
            // One character is not enough for a byte.
            let whole = run.len().saturating_sub(usize::from(run.len() % 4 == 1));
            let run = run.get(..whole).unwrap_or_default();
            // Read with or without its padding, and with bits set past the
            // last byte: nobody knows who wrote it.
            decode_base64_lenient(run).unwrap_or_default()
        })
        .collect()
}

/// What the `runs` of hexadecimal digits say, read from the digit `skip` of
/// each.
fn from_hex(runs: &[Vec<u8>], skip: usize) -> Vec<u8> {
    runs.iter()
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| run.as_chunks::<2>().0)
        .filter_map(|pair| u8::try_from(hex(pair)?).ok())
        .collect()
}

/// How many characters of Latin in a row say that a text is of UTF-16: each
/// has a zero for one of its two bytes. Fewer are found in any bytes that
/// say nothing, each of which would be read four times more.
const LATIN: usize = 3;

/// `text` read as UTF-16, in each order and from each of its first two bytes
/// that its zeros allow. What is no character reads as U+FFFD, so what
/// stands before or after the UTF-16 takes nothing from it.
fn from_utf16(text: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    let zeros = move |start: usize| {
        let mut row = 0_usize;
        text.iter().skip(start).step_by(2).any(|byte| {
            row = if *byte == 0 { row.saturating_add(1) } else { 0 };
            row == LATIN
        })
    };
    let read = move |start: usize, unit: fn([u8; 2]) -> u16| {
        let pairs = text.get(start..).unwrap_or_default().as_chunks::<2>().0;
        char::decode_utf16(pairs.iter().copied().map(unit))
            .map(|read| read.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
            .into_bytes()
    };
    // The zero is the second byte of a character in the one order, and the
    // first in the other.
    [0, 1]
        .into_iter()
        .filter(move |start| zeros(*start))
        .flat_map(move |start| {
            [
                read(start ^ 1, u16::from_le_bytes),
                read(start, u16::from_be_bytes),
            ]
        })
}

#[cfg(test)]
mod tests;
