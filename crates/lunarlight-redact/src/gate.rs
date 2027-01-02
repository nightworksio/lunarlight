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

use std::borrow::Cow;
use std::cell::LazyCell;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use aho_corasick::AhoCorasick;
use lunarlight_encoding::{decode_base64_lenient, hex_digit};
use lunarlight_secret::Secret;
use serde::{Serialize, Serializer};

use crate::error::RuleError;
use crate::redactor::Redactor;
use crate::rules;
use crate::scan::{is_space, looked};

/// How often a text is decoded again, and read once more: a secret that is
/// escaped in JSON that is Base64 in JSON is three deep.
pub const MOST_LAYERS: usize = 3;

/// What looks for known secrets.
///
/// It reads a text as it is, and as these write one, each of them as many as
/// [`MOST_LAYERS`] deep:
///
/// - JSON, a URL, a form, and XML and HTML;
/// - Base64 in either alphabet and hexadecimal, broken in lines or not, and the
///   lines indented or not;
/// - quoted-printable, as a mail writes it;
/// - UTF-16 in either order, as PowerShell's `-EncodedCommand` holds it in
///   Base64, where three of its characters in a row are of Latin.
///
/// In each it looks for a secret broken over lines too, at a blank of its own or
/// within a word, with or without blanks before and after each break, and an
/// escape may be broken so as well.
///
/// Another encoding, such as Base32, is not read, and a secret it was not given it
/// does not find: it answers for the secrets it holds. And whether a break is a fold
/// or of what is written is settled once for a whole reading, for a choice at each
/// would cost twice as much for each: where one text needs both, a secret in it may be
/// missed.
///
/// A secret of fewer than six signs stands across the lines of a text by chance. So in a
/// text of which no more than escapes were read it is looked for with a break at a blank
/// of its own, and within a word only with each break taken alike: that a text passes
/// proves less for such a secret, as it may be there folded.
///
/// Its `Debug` says how many secrets it holds, and none of them.
#[derive(Clone)]
pub struct Gate {
    /// The signs of each secret, without its blanks and breaks.
    secrets: AhoCorasick,
    /// Each of them, in the same order.
    sought: Vec<Sought>,
    /// How many it holds.
    count: usize,
    /// How many signs the shortest takes at the least in what each pass reads, or
    /// nothing where there is none.
    shortest: [Option<usize>; 2],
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
                .map(String::as_str)
                .filter(|value| !value.trim().is_empty())
        };
        let signs: Vec<_> = values().map(|value| signs(value.as_bytes())).collect();
        Ok(Self {
            secrets: rules::exact(&signs.iter().map(Vec::as_slice).collect::<Vec<_>>())?,
            sought: values().map(Sought::new).collect(),
            count: values().count(),
            shortest: PASSES.map(|pass| values().map(pass.least).min()),
        })
    }

    /// Whether `text` holds a secret, however it is written in it.
    ///
    /// That it holds none proves less for a secret of fewer than six signs, as [`Gate`]
    /// says.
    ///
    /// Its caller bounds the text: the time it takes grows with the length, and a text
    /// made for it has up to some nine hundred times its bytes read, where an ordinary
    /// one has a few times. Up to sixteen times its length is held meanwhile.
    #[must_use]
    pub fn finds(&self, text: &[u8]) -> bool {
        PASSES.iter().zip(self.shortest).any(|(pass, shortest)| {
            shortest.is_some_and(|shortest| {
                let mut read = Read::new(text.len());
                let plain = self.sought.iter().any(|secret| secret.short);
                self.found_in(text, plain)
                    || self.within(text, shortest, MOST_LAYERS, pass, &mut read, plain)
            })
        })
    }

    /// Whether a reading of `text`, or one of it in turn and so on `depth` deep, holds
    /// a secret, each read as `pass` does. Each reading is made when the ones before it
    /// found nothing, so no more than one a layer is held beside what was `read`.
    ///
    /// A text is `plain` where no more than escapes were read to come to it, and that
    /// makes a difference.
    fn within(
        &self,
        text: &[u8],
        shortest: usize,
        depth: usize,
        pass: &Pass,
        read: &mut Read,
        plain: bool,
    ) -> bool {
        let Some(left) = depth.checked_sub(1) else {
            return false;
        };
        let text = mended(text, pass.joins);
        for (reading, escaped) in readings(&text, shortest, pass) {
            let plain = plain && escaped;
            looked(reading.len());
            if read.holds(&reading, left, plain) {
                continue;
            }
            // Before its escapes are joined: a break is free in what stands between two
            // signs, and what is decoded may look like an escape that is broken.
            if self.found_in(&reading, plain)
                || self.within(&reading, shortest, left, pass, read, plain)
            {
                return true;
            }
            read.keep(reading, left, plain);
        }
        false
    }

    /// Whether `text` holds a secret. In one that is `plain` a few signs stand across the
    /// lines by chance, and no one who records it can take them out: so within a word of
    /// a short secret each break is read alike.
    fn found_in(&self, text: &[u8], plain: bool) -> bool {
        if plain {
            let mut passes = PASSES.iter();
            passes.any(|pass| self.holds(&(pass.lines)(text).joined, |secret, _, _| secret.short))
                || self.holds(text, Sought::broken_at_blanks)
        } else {
            self.holds(text, |_, _, _| true)
        }
    }

    /// Whether `text` holds a secret, as it is or folded, where it `may` stand.
    ///
    /// What a document folds is the same in the signs of a text, without its
    /// blanks and breaks, wherever a line is broken and however far the next is
    /// indented. So a secret is looked for by its signs, and what stands between
    /// them is compared where they are found.
    fn holds(&self, text: &[u8], may: May) -> bool {
        looked(text.len());
        let signs = signs(text);
        let between = LazyCell::new(|| Between::new(text));
        let mut wrong = 0;
        self.secrets
            .try_find_overlapping_iter(&signs)
            .into_iter()
            .flatten()
            .any(|found| {
                let at = found.start();
                let secret = self.sought.get(found.pattern().as_usize());
                secret.is_some_and(|secret| {
                    // Each is found in the order it ends in, so none ends before that gap.
                    let again = wrong > at;
                    let place = wrong.saturating_sub(at);
                    if again && !secret.fits(&between, at, place, |gap, own| gap == own) {
                        return false;
                    }
                    let found = secret.wrong_in(&between, at);
                    wrong = found.unwrap_or(at);
                    found.is_none() && may(secret, &between, at)
                })
            })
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
/// read again. Less is looked for in a plain text than in what bytes say, so what held
/// nothing as the one holds nothing as the other, and not the other way round.
struct Read {
    found_nothing: BTreeMap<Vec<u8>, Depths>,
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

    /// Whether `reading` was read `depth` deep or deeper, and for as much as one that is
    /// `plain` or not.
    fn holds(&self, reading: &[u8], depth: usize, plain: bool) -> bool {
        self.found_nothing
            .get(reading)
            .is_some_and(|read| read.bytes >= Some(depth) || (plain && read.plain >= Some(depth)))
    }

    /// Keeps `reading`, read `depth` deep, which it does not hold as deep.
    fn keep(&mut self, reading: Vec<u8>, depth: usize, plain: bool) {
        if let Some(read) = self.found_nothing.get_mut(&reading) {
            read.set(depth, plain);
        } else if let Some(room) = self.room.checked_sub(reading.len()) {
            let mut read = Depths::default();
            read.set(depth, plain);
            self.room = room;
            self.found_nothing.insert(reading, read);
        }
    }
}

/// How many layers below a reading were read, where any was.
#[derive(Default)]
struct Depths {
    /// As what bytes say.
    bytes: Option<usize>,
    /// As a plain text.
    plain: Option<usize>,
}

impl Depths {
    fn set(&mut self, depth: usize, plain: bool) {
        if plain {
            self.plain = Some(depth);
        } else {
            self.bytes = Some(depth);
        }
    }
}

/// What an escape says, and what is after it.
type Escaped<'t> = Option<(Vec<u8>, &'t [u8])>;

/// What reads the escape a text starts with.
type Reads = fn(&[u8]) -> Escaped<'_>;

/// What reads each escape, by the sign it starts with.
type Escapes = &'static [(u8, Reads)];

/// Of how many signs a secret is that may be folded anywhere in a text that is not
/// decoded.
const LONG: usize = 6;

/// How many characters of `value` are signs. No encoding writes one in less than a
/// sign.
fn signed(value: &str) -> usize {
    value
        .chars()
        .filter(|sign| !matches!(sign, ' ' | '\t' | '\r' | '\n'))
        .count()
}

/// What a secret has between its signs.
#[derive(Clone)]
struct Sought {
    /// What is before each of the signs, and after the last.
    gaps: Vec<Vec<u8>>,
    /// Before which of the signs, but for the first, it has a blank or a break of its
    /// own.
    within: Vec<usize>,
    short: bool,
}

/// Whether a secret whose signs a text has from a place on may be meant there.
type May = fn(&Sought, &Between<'_>, usize) -> bool;

/// Whether a gap of a text is one of the secret's own, where neither has a break.
type Alike = fn(&[u8], &[u8]) -> bool;

impl Sought {
    fn new(value: &str) -> Self {
        let gaps: Vec<_> = gaps(value.as_bytes()).map(<[u8]>::to_vec).collect();
        let last = gaps.len().saturating_sub(1);
        let own = |place: &usize| gaps.get(*place).is_some_and(|gap| !gap.is_empty());
        Self {
            within: (1..last).filter(own).collect(),
            gaps,
            short: signed(value) < LONG,
        }
    }

    /// Whether the gap a text has at the `place` of the secret, whose signs it has from
    /// `at` on, may be the secret's: a gap with a break in it may be a fold, at a blank
    /// of the secret or within a word, a break of the secret's own may be left out, as
    /// where a value a file ends is written in a line, and any other gap is the secret's
    /// own.
    fn fits(&self, between: &Between<'_>, at: usize, place: usize, alike: Alike) -> bool {
        looked(1);
        let gap = between.gaps.get(at.saturating_add(place));
        let gap = gap.copied().unwrap_or_default();
        let own = self.gaps.get(place).map(Vec::as_slice).unwrap_or_default();
        is_broken(gap) || is_broken(own) || alike(gap, own)
    }

    /// Whether the secret is long, or the text, which has its signs from `at` on, has a
    /// break in them only where the secret has a blank of its own.
    fn broken_at_blanks(&self, between: &Between<'_>, at: usize) -> bool {
        let last = self.gaps.len().saturating_sub(1);
        let broken = |place: usize| {
            let gap = between.gaps.get(at.saturating_add(place));
            gap.is_some_and(|gap| is_broken(gap))
        };
        !self.short || (1..last).all(|place| self.within.contains(&place) || !broken(place))
    }

    /// Nothing where the signs of the secret, which a text has from `at` on, are the
    /// secret, and otherwise the gap of the text that is not the secret's, or `at` where
    /// it is none between the signs or not known.
    ///
    /// A stranger may write both the secret and the text, so that the signs stand at
    /// nearly every place. So the blanks where the secret has none are counted and not
    /// looked for, which leaves a place to cost no more than the secret has blanks; and
    /// the gap that was wrong is the first one looked at in the next.
    fn wrong_in(&self, between: &Between<'_>, at: usize) -> Option<usize> {
        let last = self.gaps.len().saturating_sub(1);
        let mut within = self.within.iter().copied();
        if let Some(wrong) =
            within.find(|place| !self.fits(between, at, *place, |gap, own| gap == own))
        {
            return Some(at.saturating_add(wrong));
        }
        let blanks =
            |from: usize, to: usize| between.blanks(at.saturating_add(from)..at.saturating_add(to));
        let own = self
            .within
            .iter()
            .map(|place| blanks(*place, place.saturating_add(1)));
        let stands = blanks(1, last) == own.sum::<usize>()
            && self.fits(between, at, 0, <[u8]>::ends_with)
            && self.fits(between, at, last, <[u8]>::starts_with);
        (!stands).then_some(at)
    }
}

/// What stands between the signs of a text.
struct Between<'t> {
    /// What is before each of them, and after the last.
    gaps: Vec<&'t [u8]>,
    /// How many of the gaps before each are of blanks alone.
    blanks: Vec<usize>,
}

impl<'t> Between<'t> {
    fn new(text: &'t [u8]) -> Self {
        let gaps: Vec<_> = gaps(text).collect();
        let blanks = gaps.iter().scan(0_usize, |blank, gap| {
            let before = *blank;
            *blank = before.saturating_add(usize::from(is_blank(gap)));
            Some(before)
        });
        Self {
            blanks: blanks.collect(),
            gaps,
        }
    }

    /// How many of the gaps at `places` are of blanks alone.
    fn blanks(&self, places: Range<usize>) -> usize {
        let before = |place: usize| self.blanks.get(place).copied().unwrap_or_default();
        before(places.end).saturating_sub(before(places.start))
    }
}

/// Whether `gap` has a break in it.
fn is_broken(gap: &[u8]) -> bool {
    gap.iter().copied().any(is_break)
}

/// Whether `gap` is of blanks, and has no break in it.
fn is_blank(gap: &[u8]) -> bool {
    !gap.is_empty() && !is_broken(gap)
}

/// A text with its lines joined or not, as each encoding of bytes is read in it.
struct Lines {
    /// As Base64 is read, which goes on over a break.
    joined: Rc<[u8]>,
    /// Read line by line as well as across the lines, where several runs are read as
    /// one: each is read from the same place of its own.
    hexadecimal: Vec<Rc<[u8]>>,
    /// A break is a character of UTF-16 as well, so one that may be a fold is read both
    /// ways.
    utf16: Vec<Rc<[u8]>>,
}

/// How a text and each reading of it are read, by what a break in it is.
///
/// Each encoding has an entry of its own in each pass, so the cost of a pass is the
/// number of them, and an encoding that reads the signs beside a break another way is
/// another entry or another pass. A text without an escape's sign has none of them and
/// reads as it is, so it is not read for it.
struct Pass {
    /// What is joined in a text before it is read.
    joins: Escapes,
    escapes: Escapes,
    lines: fn(&[u8]) -> Lines,
    /// How many signs write a secret at the least.
    least: fn(&str) -> usize,
}

/// A break is what is written: an escape is of one piece, and a run of Base64 or
/// hexadecimal goes on over a break and ends at a blank.
const STRICT: Pass = Pass {
    joins: &[],
    escapes: &[
        (b'\\', escape),
        (b'%', written),
        (b'&', entity),
        (b'+', spaced),
        (b'=', printable),
    ],
    lines: |text| {
        let own: Rc<[u8]> = Rc::from(text);
        let joined = joined(text, |line| line);
        Lines {
            joined: Rc::clone(&joined),
            hexadecimal: vec![Rc::clone(&own), joined],
            utf16: vec![own],
        }
    },
    least: str::len,
};

/// A break, with the blanks beside it, is a fold: it may stand within an escape, which
/// is joined, and within what an encoding of bytes writes, whose lines are joined
/// without those blanks.
///
/// A `=` right before a break is left, and read both ways: quoted-printable ends a
/// line with one, and a fold may stand between it and its digits.
const MENDED: Pass = Pass {
    joins: &[
        (b'\\', |text| over_breaks(text, escape)),
        (b'%', |text| over_breaks(text, written)),
        (b'&', |text| over_breaks(text, entity)),
        (b'=', |text| {
            let digits = !is_gap(*text.get(1)?);
            digits.then(|| over_breaks(text, written))?
        }),
    ],
    escapes: &[
        (b'\\', escape),
        (b'%', written),
        (b'&', entity),
        (b'+', spaced),
        (b'=', broken),
        (b'=', folded),
    ],
    lines: |text| {
        let joined = joined(text, trimmed);
        Lines {
            joined: Rc::clone(&joined),
            hexadecimal: vec![Rc::clone(&joined)],
            utf16: vec![Rc::from(text), joined],
        }
    },
    // A blank may be left out where a line ends, and UTF-16 has less bytes for some
    // characters.
    least: signed,
};

/// A sign before a break may begin an escape a fold broke, and may be none, as in
/// `100%` at the end of a line. So a text is read twice, and in the same way in every
/// layer: to choose in each would cost twice as much for each.
const PASSES: [Pass; 2] = [STRICT, MENDED];

/// `text` read in each way a secret may be written in it, where that is
/// another text, each made as it is asked for. A secret is at least
/// `shortest` long.
///
/// A reading that is what it was read from is left out: that was looked
/// through, and is read deeper than the reading would be. Each is with whether only an
/// escape was read for it.
fn readings(text: &[u8], shortest: usize, pass: &Pass) -> impl Iterator<Item = (Vec<u8>, bool)> {
    let mut lines = (pass.lines)(text);
    lines.hexadecimal.dedup();
    lines.utf16.dedup();
    let escapes = pass
        .escapes
        .iter()
        .filter(move |(sign, _)| text.contains(sign))
        .map(move |(sign, reads)| (decoded(text, *sign, *reads), true));
    let base64 = runs(&lines.joined, shortest, base64_sign);
    let base64 = (0..4).map(move |skip| from_base64(&base64, skip));
    let digits = lines.hexadecimal.into_iter().flat_map(move |source| {
        let runs = runs(&source, shortest, hexadecimal);
        (0..2).map(move |skip| from_hex(&runs, skip))
    });
    let bytes = base64
        .chain(digits)
        .chain(lines.utf16.into_iter().flat_map(from_utf16));
    escapes
        .chain(bytes.map(|reading| (reading, false)))
        .filter(move |(reading, _)| !reading.is_empty() && reading.as_slice() != text)
}

/// What is kept of a line.
type Kept = fn(&[u8]) -> &[u8];

/// The lines of `text` joined, each as it is `kept`.
fn joined(text: &[u8], kept: Kept) -> Rc<[u8]> {
    text.split(|byte| is_break(*byte))
        .flat_map(kept)
        .copied()
        .collect()
}

/// Whether `byte` ends a line.
const fn is_break(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// Whether `byte` is no sign, and may be of a fold.
fn is_gap(byte: u8) -> bool {
    is_space(byte) || is_break(byte)
}

/// `line` without the blanks it begins with.
fn flush(line: &[u8]) -> &[u8] {
    let blanks = line.iter().take_while(|byte| is_space(**byte)).count();
    looked(blanks);
    line.get(blanks..).unwrap_or_default()
}

/// `line` without the blanks at either end.
fn trimmed(line: &[u8]) -> &[u8] {
    let line = flush(line);
    let blanks = line
        .iter()
        .rev()
        .take_while(|byte| is_space(**byte))
        .count();
    line.get(..line.len().saturating_sub(blanks))
        .unwrap_or_default()
}

/// The signs of `text`, without its blanks and breaks.
fn signs(text: &[u8]) -> Vec<u8> {
    text.iter().copied().filter(|byte| !is_gap(*byte)).collect()
}

/// What is before each of the signs of `text`, and after the last.
fn gaps(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|byte| !is_gap(*byte))
}

/// `text` with what each of `joins` makes of an escape a break, and the blanks beside
/// it, stood in.
fn mended(text: &[u8], joins: Escapes) -> Cow<'_, [u8]> {
    let joins = joins.iter().filter(|_| is_broken(text));
    joins.fold(Cow::Borrowed(text), |text, (sign, one)| {
        Cow::Owned(decoded(&text, *sign, *one))
    })
}

/// `text` with what `one` reads in place of each escape it starts with at a `sign`.
fn decoded(mut text: &[u8], sign: u8, one: Reads) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    while let Some((first, after)) = text.split_first() {
        let read = if *first == sign { one(text) } else { None };
        if let Some((said, after)) = read {
            out.extend(said);
            text = after;
        } else {
            out.push(*first);
            text = after;
        }
    }
    out
}

/// How many signs the longest escape is of: `&#xFFFFF;`.
const MOST_SIGNS: usize = 9;

/// The escape `one` reads where `text` starts, as it is written in one piece, when a
/// break and the blanks beside it may stand between any two of its signs.
fn over_breaks(text: &[u8], one: Reads) -> Escaped<'_> {
    let mut signs = Vec::with_capacity(MOST_SIGNS);
    let mut rests = Vec::with_capacity(MOST_SIGNS);
    let mut rest = text;
    for _ in 0..MOST_SIGNS {
        let gap = rest.iter().take_while(|byte| is_gap(**byte)).count();
        looked(gap);
        let (gap, past) = rest.split_at(gap);
        if gap.iter().copied().any(is_break) {
            rest = past;
        }
        let Some((sign, after)) = rest.split_first() else {
            break;
        };
        signs.push(*sign);
        rests.push(after);
        rest = after;
    }
    let left = one(&signs)?.1.len();
    signs.truncate(signs.len().saturating_sub(left));
    let after = rests.get(signs.len().checked_sub(1)?).copied()?;
    Some((signs, after))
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
        [_, b'u', a, b, c, d, after @ ..] => Some((character(hex(&[*a, *b, *c, *d])?)?, after)),
        [_, sign, after @ ..] => {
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

/// `%2F` and `=2F`: the two digits after a sign, which write a byte.
fn written(text: &[u8]) -> Escaped<'_> {
    match text {
        [_, high, low, after @ ..] => Some((vec![u8::try_from(hex(&[*high, *low])?).ok()?], after)),
        _ => None,
    }
}

/// `+`, as a form writes a space.
fn spaced(text: &[u8]) -> Escaped<'_> {
    Some((vec![b' '], text.get(1..)?))
}

/// `&amp;` and `&#x2F;`, as XML and HTML write a character.
fn entity(text: &[u8]) -> Escaped<'_> {
    const MOST_ENTITY: usize = 8;
    let written = text.strip_prefix(b"&")?;
    let end = written
        .iter()
        .take(MOST_ENTITY)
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
    written(text).or_else(|| {
        let broken = flush(text.get(1..)?);
        let after = broken
            .strip_prefix(b"\r\n")
            .or_else(|| broken.strip_prefix(b"\n"))
            .or_else(|| broken.strip_prefix(b"\r"))?;
        Some((Vec::new(), after))
    })
}

/// As [`printable`], with the break left where a line ends in a `=`: what stands
/// between two signs may hold any blanks beside a break, so the next line may be
/// indented.
fn broken(text: &[u8]) -> Escaped<'_> {
    let (said, after) = printable(text)?;
    let said = if said.is_empty() { vec![b'\n'] } else { said };
    Some((said, after))
}

/// As [`broken`], where the break a `=` stands before is one within an escape if
/// digits are after it.
fn folded(text: &[u8]) -> Escaped<'_> {
    over_breaks(text, written)
        .and_then(|(signs, after)| Some((written(&signs)?.0, after)))
        .or_else(|| broken(text))
}

/// Each run in `text` of the bytes that are `sign`s, as the signs they are,
/// of `shortest` or more: a shorter one says no secret whole.
fn runs(text: &[u8], shortest: usize, sign: fn(u8) -> Option<u8>) -> Vec<Vec<u8>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    // The end of the text ends a run as well.
    for byte in text.iter().copied().map(Some).chain([None]) {
        if let Some(sign) = byte.and_then(sign) {
            run.push(sign);
        } else {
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

/// How two bytes make a unit of UTF-16.
type Unit = fn([u8; 2]) -> u16;

/// `text` read as UTF-16, in each order and from each of its first two bytes
/// that its zeros allow. What is no character reads as U+FFFD, so what
/// stands before or after the UTF-16 takes nothing from it.
fn from_utf16(text: Rc<[u8]>) -> impl Iterator<Item = Vec<u8>> {
    let looked_through = Rc::clone(&text);
    // The zero is the second byte of a character in the one order, and the
    // first in the other.
    let orders: [(usize, Unit); 2] = [(1, u16::from_le_bytes), (0, u16::from_be_bytes)];
    [0, 1]
        .into_iter()
        .flat_map(move |start| orders.map(|(other, unit)| (start, start ^ other, unit)))
        .filter(move |(zeros, _, _)| has_zeros(&looked_through, *zeros))
        .map(move |(_, start, unit)| units(&text, start, unit))
}

/// Whether every other byte of `text` from `start` on is zero [`LATIN`] times in a
/// row.
fn has_zeros(text: &[u8], start: usize) -> bool {
    let mut row = 0_usize;
    text.iter().skip(start).step_by(2).any(|byte| {
        row = if *byte == 0 { row.saturating_add(1) } else { 0 };
        row == LATIN
    })
}

/// What the units `text` holds from `start` on say, each of two bytes that `unit` puts
/// together.
fn units(text: &[u8], start: usize, unit: Unit) -> Vec<u8> {
    let pairs = text.get(start..).unwrap_or_default().as_chunks::<2>().0;
    char::decode_utf16(pairs.iter().copied().map(unit))
        .map(|read| read.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect::<String>()
        .into_bytes()
}

#[cfg(test)]
mod tests;
