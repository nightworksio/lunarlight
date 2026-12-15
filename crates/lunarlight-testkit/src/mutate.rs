//! Damaged copies of good files, the same ones from the same seed.
//!
//! A reader is written for the files its author has seen. What breaks it is the
//! file that is nearly right: cut off, with a line twice, with a quote too many.
//! A [`Mutator`] makes those from files that are right, a few edits each, and
//! [`Mutator::check`] holds every copy to a property. For a format the property
//! is [`round_trips`]: the reader never panics, and what it reads its writer
//! gives back byte for byte, or it refuses.
//!
//! Every copy is a function of the seed, the round and the input, so a failure
//! names its seed and round, and [`Mutator::mutant`] makes that copy again
//! for the test that pins it.
//!
//! The work is bounded by count, not by time, so there is no clock to read and
//! every host runs the same copies: inputs × rounds copies, each a few edits of
//! at most [`Mutator::longest`] bytes.
//!
//! ```
//! use lunarlight_testkit::mutate::{Mutator, round_trips};
//! use lunarlight_testkit::round_trip;
//!
//! // A format of lines of text that gives back what it reads.
//! let lines = round_trip(
//!     |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
//!     |text: &String| Ok(text.clone().into_bytes()),
//! );
//! let tried = Mutator::new(0x5eed)
//!     .text()
//!     .check([("two.txt", b"one\ntwo\n".as_slice())], round_trips(&lines))
//!     .unwrap();
//! assert_eq!(tried.mutants(), 64);
//! ```

use std::fmt;

use crate::mix::{below, next};
use crate::round_trip::{RoundTrip, guarded, refused_or_returned};

/// What is put into a copy unless the mutator is given a dictionary of its own:
/// the signs the common text formats give a meaning to, and a few characters
/// that readers tend to forget.
pub const SIGNS: [&str; 37] = [
    "<",
    ">",
    "/>",
    "</",
    "&",
    "&amp;",
    "&#0;",
    "\"",
    "'",
    "\\",
    "\\n",
    "{",
    "}",
    "[",
    "]",
    ",",
    ":",
    ";",
    "=",
    "#",
    "/*",
    "*/",
    "//",
    "<!--",
    "-->",
    "<![CDATA[",
    "]]>",
    "\n",
    "\r\n",
    "\t",
    " ",
    "@",
    "?",
    "%",
    "é😀",
    "\u{0}",
    "\u{feff}",
];

/// How many bytes, or characters, an edit cuts out or swaps at most.
const MOST_CUT: usize = 8;

/// How many bytes, or characters, an edit repeats at most.
const MOST_REPEATED: usize = 64;

/// How much of a copy a failure shows.
const SHOWN: usize = 240;

/// The masks of the bits of a byte, the lowest first.
const BITS: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// One kind of edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Cuts out a few bytes.
    Delete,
    /// Repeats a few bytes, right after themselves.
    Duplicate,
    /// Swaps two short runs of bytes.
    Swap,
    /// Cuts off the end.
    Truncate,
    /// Puts in a word of the dictionary.
    Insert,
    /// Flips one bit of one byte.
    Flip,
    /// Cuts out a line.
    DeleteLine,
    /// Repeats a line, right after itself.
    DuplicateLine,
    /// Swaps two lines.
    SwapLines,
}

impl Operation {
    /// Every kind of edit, which is what a mutator makes unless it is told
    /// otherwise.
    pub const ALL: [Self; 9] = [
        Self::Delete,
        Self::Duplicate,
        Self::Swap,
        Self::Truncate,
        Self::Insert,
        Self::Flip,
        Self::DeleteLine,
        Self::DuplicateLine,
        Self::SwapLines,
    ];
}

/// Makes damaged copies of inputs, each a function of its seed, its round and
/// its input.
#[derive(Debug, Clone)]
pub struct Mutator {
    seed: u64,
    rounds: u64,
    edits: usize,
    longest: usize,
    text: bool,
    operations: Vec<Operation>,
    dictionary: Vec<Vec<u8>>,
}

impl Mutator {
    /// A mutator of `seed`: 64 rounds of each input, up to four edits each, of
    /// every [`Operation`], putting in the [`SIGNS`], and no copy longer than
    /// 64 KiB.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            rounds: 64,
            edits: 4,
            longest: 64 * 1024,
            text: false,
            operations: Operation::ALL.to_vec(),
            dictionary: SIGNS.iter().map(|sign| sign.as_bytes().to_vec()).collect(),
        }
    }

    /// Makes `rounds` copies of each input in [`check`](Self::check). A suite
    /// that runs on every change keeps this low; a longer run raises it, and
    /// changes the seed.
    #[must_use]
    pub fn rounds(mut self, rounds: u64) -> Self {
        self.rounds = rounds;
        self
    }

    /// Makes from 1 to `most` edits to each copy. Zero is taken as one: a copy
    /// without an edit tells nothing.
    #[must_use]
    pub fn edits(mut self, most: usize) -> Self {
        self.edits = most.max(1);
        self
    }

    /// Keeps every copy to `bytes`, by cutting off what an edit adds beyond
    /// them. [`check`](Self::check) passes over a longer input, which would take
    /// long and say no more.
    #[must_use]
    pub fn longest(mut self, bytes: usize) -> Self {
        self.longest = bytes;
        self
    }

    /// Keeps every copy of a text a text: an edit cuts and puts in only between
    /// characters, puts in only the words that are UTF-8, and flips only the
    /// low seven bits of an ASCII byte. A reader of `&str` then tries what is
    /// in its format, and not whether bytes are text, which it is not asked.
    #[must_use]
    pub fn text(mut self) -> Self {
        self.text = true;
        self
    }

    /// Makes only these kinds of edit. Given none, it keeps the ones it had: a
    /// mutator without an edit would make nothing but the inputs.
    #[must_use]
    pub fn operations(mut self, operations: impl IntoIterator<Item = Operation>) -> Self {
        let chosen: Vec<Operation> = operations.into_iter().collect();
        if !chosen.is_empty() {
            self.operations = chosen;
        }
        self
    }

    /// Puts in these words, in place of the [`SIGNS`]: the keywords and the
    /// punctuation of a format, which find its corners sooner than signs of
    /// every format do. Given none, [`Operation::Insert`] edits nothing.
    #[must_use]
    pub fn dictionary<W: AsRef<[u8]>>(mut self, words: impl IntoIterator<Item = W>) -> Self {
        self.dictionary = words
            .into_iter()
            .map(|word| word.as_ref().to_vec())
            .collect();
        self
    }

    /// The copy of `input` that `round` makes. It is the same for the same
    /// mutator, input and round, on every host.
    #[must_use]
    pub fn mutant(&self, input: &[u8], round: u64) -> Mutant {
        // The round is mixed before it meets the seed: added as it is, two
        // rounds would give the same numbers one draw apart.
        let mut round = round;
        let mut state = self.seed ^ next(&mut round);
        let mut bytes = input.to_vec();
        let mut edits = Vec::new();
        for _ in 0..=below(&mut state, self.edits) {
            let chosen = self
                .operations
                .get(below(&mut state, self.operations.len()));
            if let Some(edit) =
                chosen.and_then(|operation| self.edit(*operation, &mut bytes, &mut state))
            {
                edits.push(edit);
            }
            if bytes.len() > self.longest {
                let at = self.cut_at_or_before(&bytes, self.longest);
                bytes.truncate(at);
                edits.push(format!("cut off at byte {at}, the longest a copy is"));
            }
        }
        Mutant { bytes, edits }
    }

    /// Holds a copy of each input, [`rounds`](Self::rounds) times over, to
    /// `property`, which says why a copy fails it. A property that panics fails
    /// too. Each input is named, so a failure says which one it was made from.
    ///
    /// # Errors
    ///
    /// The first copy that fails, with its seed and round, the edits that made
    /// it and why it failed. Also when there was nothing to copy: no input, or
    /// every input longer than [`longest`](Self::longest).
    pub fn check<'a>(
        &self,
        inputs: impl IntoIterator<Item = (&'a str, &'a [u8])>,
        property: impl Fn(&[u8]) -> Result<(), String>,
    ) -> Result<Tried, Failure> {
        let mut tried = Tried::default();
        for (name, input) in inputs {
            if input.len() > self.longest {
                tried.skipped.push(name.to_owned());
                continue;
            }
            tried.inputs = tried.inputs.saturating_add(1);
            for round in 0..self.rounds {
                let mutant = self.mutant(input, round);
                let verdict = guarded(|| property(&mutant.bytes))
                    .unwrap_or_else(|panic| Err(format!("the property panicked: {panic}")));
                if let Err(why) = verdict {
                    return Err(Failure::of(self.seed, name, round, &mutant, &why));
                }
                tried.mutants = tried.mutants.saturating_add(1);
            }
        }
        if tried.inputs > 0 {
            return Ok(tried);
        }
        Err(Failure(if tried.skipped.is_empty() {
            "there was nothing to copy: no input was given".to_owned()
        } else {
            format!(
                "there was nothing to copy: every input is longer than {} {}: {}",
                self.longest,
                if self.longest == 1 { "byte" } else { "bytes" },
                tried.skipped.join(", ")
            )
        }))
    }

    /// Makes one edit of the kind `operation` to `bytes`, and says what it did.
    /// `None` when there was no place for it, such as a swap of lines in a file
    /// of one line.
    fn edit(&self, operation: Operation, bytes: &mut Vec<u8>, state: &mut u64) -> Option<String> {
        match operation {
            Operation::Delete => {
                let (start, end) = span(state, &self.cuts(bytes), MOST_CUT)?;
                bytes.drain(start..end);
                Some(format!("deleted bytes {start}..{end}"))
            }
            Operation::Duplicate => {
                let (start, end) = span(state, &self.cuts(bytes), MOST_REPEATED)?;
                let part = bytes.get(start..end)?.to_vec();
                bytes.splice(start..start, part);
                Some(format!("repeated bytes {start}..{end}"))
            }
            Operation::Swap => {
                let cuts = self.cuts(bytes);
                let (start, middle) = span(state, &cuts, MOST_CUT)?;
                let later: Vec<usize> = cuts.into_iter().filter(|at| *at >= middle).collect();
                let (other, end) = span(state, &later, MOST_CUT)?;
                swap(bytes, (start, middle), (other, end))?;
                Some(format!(
                    "swapped bytes {start}..{middle} with {other}..{end}"
                ))
            }
            Operation::Truncate => {
                let cuts = self.cuts(bytes);
                let at = *cuts.get(below(state, cuts.len()))?;
                if at == bytes.len() {
                    return None;
                }
                bytes.truncate(at);
                Some(format!("cut off at byte {at}"))
            }
            Operation::Insert => {
                let words: Vec<&Vec<u8>> = self
                    .dictionary
                    .iter()
                    .filter(|word| !self.text || std::str::from_utf8(word).is_ok())
                    .collect();
                let word = *words.get(below(state, words.len()))?;
                let cuts = self.cuts(bytes);
                let at = *cuts.get(below(state, cuts.len()))?;
                bytes.splice(at..at, word.iter().copied());
                Some(format!(
                    "put in {:?} at byte {at}",
                    String::from_utf8_lossy(word)
                ))
            }
            Operation::Flip => {
                let places: Vec<usize> = (0..bytes.len())
                    .filter(|at| !self.text || bytes.get(*at).is_some_and(u8::is_ascii))
                    .collect();
                let at = *places.get(below(state, places.len()))?;
                let bit = below(state, if self.text { 7 } else { 8 });
                *bytes.get_mut(at)? ^= *BITS.get(bit)?;
                Some(format!("flipped bit {bit} of byte {at}"))
            }
            Operation::DeleteLine => {
                let lines = lines(bytes);
                let line = below(state, lines.len());
                let (start, end) = *lines.get(line)?;
                bytes.drain(start..end);
                Some(format!("deleted line {}", line.saturating_add(1)))
            }
            Operation::DuplicateLine => {
                let lines = lines(bytes);
                let line = below(state, lines.len());
                let (start, end) = *lines.get(line)?;
                let part = bytes.get(start..end)?.to_vec();
                bytes.splice(start..start, part);
                Some(format!("repeated line {}", line.saturating_add(1)))
            }
            Operation::SwapLines => {
                let lines = lines(bytes);
                let first = below(state, lines.len().checked_sub(1)?);
                let after = lines.len().checked_sub(first.checked_add(1)?)?;
                let second = first.saturating_add(1).saturating_add(below(state, after));
                swap(bytes, *lines.get(first)?, *lines.get(second)?)?;
                Some(format!(
                    "swapped lines {} and {}",
                    first.saturating_add(1),
                    second.saturating_add(1)
                ))
            }
        }
    }

    /// Where an edit may cut `bytes`: anywhere, or in a text only between
    /// characters.
    fn cuts(&self, bytes: &[u8]) -> Vec<usize> {
        (0..=bytes.len())
            .filter(|at| !self.text || bytes.get(*at).is_none_or(|byte| starts_character(*byte)))
            .collect()
    }

    /// The last place at or before `most` where `bytes` may be cut.
    fn cut_at_or_before(&self, bytes: &[u8], most: usize) -> usize {
        (0..=most)
            .rev()
            .find(|at| !self.text || bytes.get(*at).is_none_or(|byte| starts_character(*byte)))
            .unwrap_or(0)
    }
}

/// Whether `byte` starts a character of UTF-8, which every byte does but those
/// that go on one.
fn starts_character(byte: u8) -> bool {
    byte & 0xc0 != 0x80
}

/// A run between two of `cuts`, of 1 to `most` of them, that is not empty.
fn span(state: &mut u64, cuts: &[usize], most: usize) -> Option<(usize, usize)> {
    let first = below(state, cuts.len());
    let last = first
        .saturating_add(below(state, most).saturating_add(1))
        .min(cuts.len().checked_sub(1)?);
    let (start, end) = (*cuts.get(first)?, *cuts.get(last)?);
    (start < end).then_some((start, end))
}

/// Swaps the run `one` with the run `other`, which comes after it.
fn swap(bytes: &mut Vec<u8>, one: (usize, usize), other: (usize, usize)) -> Option<()> {
    let first = bytes.get(one.0..one.1)?.to_vec();
    let between = bytes.get(one.1..other.0)?.to_vec();
    let second = bytes.get(other.0..other.1)?.to_vec();
    bytes.splice(
        one.0..other.1,
        second.into_iter().chain(between).chain(first),
    );
    Some(())
}

/// Where each line of `bytes` starts and ends, its `\n` with it.
///
/// It does not go through `lunarlight_lines::split`, which reads text: a
/// damaged copy of a file is bytes that need not be text, and the lines here
/// are runs to cut and swap, which must add up to every byte. A `\r` before
/// the `\n` stays with its line, and a lone `\r` ends none.
fn lines(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut start = 0_usize;
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .map(|line| {
            let range = (start, start.saturating_add(line.len()));
            start = range.1;
            range
        })
        .collect()
}

/// [`Mutator::check`]'s property for a format: it never panics, and it gives
/// back byte for byte what it reads, or refuses it.
pub fn round_trips<F: RoundTrip>(format: &F) -> impl Fn(&[u8]) -> Result<(), String> + '_ {
    move |bytes| refused_or_returned(format, bytes)
}

/// A damaged copy, and the edits that made it, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    bytes: Vec<u8>,
    edits: Vec<String>,
}

impl Mutant {
    /// The copy.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The copy, for the test that keeps it.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// What each edit did, as a phrase. A place is a byte's offset in the copy
    /// as it was before that edit, and a line counts from 1.
    #[must_use]
    pub fn edits(&self) -> &[String] {
        &self.edits
    }
}

/// What [`Mutator::check`] tried.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tried {
    inputs: usize,
    mutants: u64,
    skipped: Vec<String>,
}

impl Tried {
    /// How many inputs copies were made of.
    #[must_use]
    pub fn inputs(&self) -> usize {
        self.inputs
    }

    /// How many copies held.
    #[must_use]
    pub fn mutants(&self) -> u64 {
        self.mutants
    }

    /// The inputs that were passed over, longer than the longest copy.
    #[must_use]
    pub fn skipped(&self) -> &[String] {
        &self.skipped
    }
}

/// A copy that failed its property, said so that it can be made again: its
/// input, seed and round, its edits, as much of it as can be read, and why.
#[derive(Clone, PartialEq, Eq)]
pub struct Failure(String);

impl Failure {
    fn of(seed: u64, name: &str, round: u64, mutant: &Mutant, why: &str) -> Self {
        let bytes = mutant.bytes();
        let shown = bytes.get(..SHOWN).unwrap_or(bytes);
        let more = if shown.len() < bytes.len() { "…" } else { "" };
        Self(format!(
            "a copy of `{name}`, seed {seed:#x}, round {round}: {why}\n  \
             edits: {}\n  \
             copy ({} {}): {:?}{more}\n  \
             made again by the same Mutator's `mutant(input, {round})`",
            mutant.edits().join("; "),
            bytes.len(),
            if bytes.len() == 1 { "byte" } else { "bytes" },
            String::from_utf8_lossy(shown),
        ))
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The message, so that a test that unwraps a failure shows it as it reads.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests;
