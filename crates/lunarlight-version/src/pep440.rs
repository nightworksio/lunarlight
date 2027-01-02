//! A Python package's version, as PEP 440 writes one.

use std::cmp::Ordering;
use std::fmt;

use lunarlight_bytes::leading_digits;

use crate::number::{MOST_UNSIGNED, number};
use crate::{Error, Limits, Standing, Step};

/// What may stand between the parts of a version, and is read as nothing.
const SEPARATORS: [char; 3] = ['-', '_', '.'];

/// The words that start a pre-release, in the order PEP 440's own pattern
/// tries them, each with the letter it is normalized to.
const PRE: [(&str, Pre); 8] = [
    ("alpha", Pre::Alpha),
    ("a", Pre::Alpha),
    ("beta", Pre::Beta),
    ("b", Pre::Beta),
    ("preview", Pre::Candidate),
    ("pre", Pre::Candidate),
    ("c", Pre::Candidate),
    ("rc", Pre::Candidate),
];

/// The words that start a post-release, in the order the pattern tries them.
const POST: [&str; 3] = ["post", "rev", "r"];

/// The kind of a pre-release, in the order they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Pre {
    Alpha,
    Beta,
    Candidate,
}

impl Pre {
    const fn letter(self) -> &'static str {
        match self {
            Self::Alpha => "a",
            Self::Beta => "b",
            Self::Candidate => "rc",
        }
    }
}

/// A segment of a local version label.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Local {
    Number(u64),
    Word(String),
}

/// A version as PEP 440 writes one: an optional epoch, the release
/// numbers, and an optional pre-release, post-release, development release
/// and local label, as in `1!2.0.0rc1.post2.dev3+ubuntu.1`.
///
/// Every spelling the specification allows is read, and normalized as it
/// says: case does not matter, `alpha`, `beta`, `c`, `pre` and `preview`
/// are `a`, `b` and `rc`, `rev` and `r` are `post`, a `-`, `_` or `.`
/// between parts is nothing, a missing number is `0`, and space around the
/// version is taken off. [`Display`](fmt::Display) writes the normalized
/// form.
///
/// Versions are ordered as the specification orders them: by epoch, then
/// release, trailing zeros not counted, so `1.0` is the [`Standing::Same`]
/// as `1.0.0`; then a development release before its pre-releases, a
/// pre-release before its release, a post-release after it; then the local
/// label, a version with one after the version without, its segments
/// compared one by one, numbers by value above words in ASCII order.
///
/// Only ASCII is read: the specification's versions are ASCII, and a reader
/// that folded the case of other letters would read some of them as
/// letters of the pattern. A number is held up to 2⁶⁴ − 1, and one past it
/// refused.
///
/// `==` and [`Hash`] compare the normalized form, trailing zeros of the
/// release included, and [`against`](Self::against) compares order: `1.0`
/// and `1.0.0` are unequal and the same version. A set of versions keeps
/// both; one that should keep one of each order compares by `against`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pep440 {
    epoch: u64,
    release: Vec<u64>,
    pre: Option<(Pre, u64)>,
    post: Option<u64>,
    dev: Option<u64>,
    local: Vec<Local>,
}

impl Pep440 {
    /// `text` read as a PEP 440 version.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] past `limits`, [`Error::Empty`] for no text or
    /// only space, [`Error::TooLarge`] for a number past 2⁶⁴ − 1, and
    /// [`Error::Syntax`] for what is not a version as PEP 440 writes one.
    pub fn read(text: &str, limits: &Limits) -> Result<Self, Error> {
        limits.hold(text)?;
        let trimmed = text.trim_matches(space);
        if trimmed.is_empty() {
            return Err(Error::Empty);
        }
        let offset = text
            .len()
            .saturating_sub(text.trim_start_matches(space).len());
        let lowered = trimmed.to_ascii_lowercase();
        let mut reader = Reader {
            text: &lowered,
            at: 0,
            offset,
        };
        reader.version()
    }

    /// The epoch, `0` where none is written.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The release numbers, as many as were written.
    #[must_use]
    pub fn release(&self) -> &[u64] {
        &self.release
    }

    /// The pre-release, as its normalized letter, `a`, `b` or `rc`, and its
    /// number.
    #[must_use]
    pub fn pre_release(&self) -> Option<(&'static str, u64)> {
        self.pre.map(|(kind, number)| (kind.letter(), number))
    }

    /// The post-release's number.
    #[must_use]
    pub const fn post_release(&self) -> Option<u64> {
        self.post
    }

    /// The development release's number.
    #[must_use]
    pub const fn dev_release(&self) -> Option<u64> {
        self.dev
    }

    /// The local label, normalized, or `None` where there is none.
    #[must_use]
    pub fn local(&self) -> Option<String> {
        (!self.local.is_empty()).then(|| {
            self.local
                .iter()
                .map(|segment| match segment {
                    Local::Number(number) => number.to_string(),
                    Local::Word(word) => word.clone(),
                })
                .collect::<Vec<_>>()
                .join(".")
        })
    }

    /// Whether it is a pre-release or a development release, which an
    /// installer passes over unless asked for one.
    #[must_use]
    pub const fn is_pre_release(&self) -> bool {
        self.pre.is_some() || self.dev.is_some()
    }

    /// Its order against `other`, as PEP 440 orders versions.
    #[must_use]
    pub fn order(&self, other: &Self) -> Ordering {
        self.epoch
            .cmp(&other.epoch)
            .then_with(|| released(&self.release, &other.release))
            .then_with(|| self.pre_key().cmp(&other.pre_key()))
            .then_with(|| self.post.cmp(&other.post))
            .then_with(|| dev_key(self.dev).cmp(&dev_key(other.dev)))
            .then_with(|| labelled(&self.local, &other.local))
    }

    /// How it stands against `other`: always an order.
    #[must_use]
    pub fn against(&self, other: &Self) -> Standing {
        Standing::from(self.order(other))
    }

    /// How large the step to `other` is, named by the first part, in the
    /// order versions are compared, that differs.
    #[must_use]
    pub fn step(&self, other: &Self) -> Step {
        if self.epoch != other.epoch {
            return Step::Epoch;
        }
        let longest = self.release.len().max(other.release.len());
        let at = |release: &[u64], index: usize| release.get(index).copied().unwrap_or(0);
        if let Some(index) =
            (0..longest).find(|index| at(&self.release, *index) != at(&other.release, *index))
        {
            return Step::of_number(index);
        }
        if self.pre != other.pre {
            Step::PreRelease
        } else if self.post != other.post {
            Step::Post
        } else if self.dev != other.dev {
            Step::PreRelease
        } else if labelled(&self.local, &other.local).is_ne() {
            Step::Build
        } else {
            Step::Same
        }
    }

    /// The pre-release as it orders: a development release of the release
    /// itself before everything, no pre-release after every one.
    fn pre_key(&self) -> (u8, Option<(Pre, u64)>) {
        match (self.pre, self.post, self.dev) {
            (None, None, Some(_)) => (0, None),
            (None, _, _) => (2, None),
            (Some(pre), _, _) => (1, Some(pre)),
        }
    }
}

/// Whether `c` is space the pattern takes off around a version: what
/// Python reads as space, which is Unicode's white space and the four
/// separators of ASCII, `\x1c` to `\x1f`.
fn space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// The development release as it orders: none after every one.
const fn dev_key(dev: Option<u64>) -> (bool, u64) {
    match dev {
        Some(number) => (false, number),
        None => (true, 0),
    }
}

/// Two releases ordered, a missing number as zero, so trailing zeros do
/// not count.
fn released(one: &[u64], two: &[u64]) -> Ordering {
    let longest = one.len().max(two.len());
    let at = |release: &[u64], index: usize| release.get(index).copied().unwrap_or(0);
    (0..longest)
        .map(|index| at(one, index).cmp(&at(two, index)))
        .find(|ordering| ordering.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// Two local labels ordered: none before any, then segment by segment, a
/// number above a word, and a label that runs out first before the other.
fn labelled(one: &[Local], two: &[Local]) -> Ordering {
    match (one.is_empty(), two.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (false, false) => {}
    }
    one.iter()
        .zip(two)
        .map(|pair| match pair {
            (Local::Number(one), Local::Number(two)) => one.cmp(two),
            (Local::Number(_), Local::Word(_)) => Ordering::Greater,
            (Local::Word(_), Local::Number(_)) => Ordering::Less,
            (Local::Word(one), Local::Word(two)) => one.cmp(two),
        })
        .find(|ordering| ordering.is_ne())
        .unwrap_or_else(|| one.len().cmp(&two.len()))
}

/// The normalized form.
impl fmt::Display for Pep440 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.epoch != 0 {
            write!(f, "{}!", self.epoch)?;
        }
        let release: Vec<String> = self.release.iter().map(u64::to_string).collect();
        f.write_str(&release.join("."))?;
        if let Some((kind, number)) = self.pre {
            write!(f, "{}{number}", kind.letter())?;
        }
        if let Some(number) = self.post {
            write!(f, ".post{number}")?;
        }
        if let Some(number) = self.dev {
            write!(f, ".dev{number}")?;
        }
        if let Some(local) = self.local() {
            write!(f, "+{local}")?;
        }
        Ok(())
    }
}

/// A version in lower case, read from the start, as PEP 440's pattern
/// reads one.
struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// How far the trimmed text starts into what the caller handed over.
    offset: usize,
}

impl Reader<'_> {
    fn version(&mut self) -> Result<Pep440, Error> {
        self.word("v");
        let mut epoch = 0;
        let start = self.at;
        if let Some(number) = self.number()? {
            if self.word("!") {
                epoch = number;
            } else {
                self.at = start;
            }
        }
        let mut release = vec![self.number()?.ok_or_else(|| self.wrong())?];
        loop {
            let before = self.at;
            if !self.word(".") {
                break;
            }
            let Some(number) = self.number()? else {
                self.at = before;
                break;
            };
            release.push(number);
        }
        let pre = self.pre()?;
        let post = self.post()?;
        let dev = self.dev()?;
        let local = self.local()?;
        if self.at != self.text.len() {
            return Err(self.wrong());
        }
        Ok(Pep440 {
            epoch,
            release,
            pre,
            post,
            dev,
            local,
        })
    }

    /// `[-_.]? word [-_.]? number?`, for the first of `words` that is
    /// there, or nothing where none is.
    fn labelled<T: Copy>(&mut self, words: &[(&str, T)]) -> Result<Option<(T, u64)>, Error> {
        let start = self.at;
        self.separator();
        let Some(found) = words.iter().find(|(word, _)| self.rest().starts_with(word)) else {
            self.at = start;
            return Ok(None);
        };
        self.at = self.at.saturating_add(found.0.len());
        self.separator();
        Ok(Some((found.1, self.number()?.unwrap_or(0))))
    }

    fn pre(&mut self) -> Result<Option<(Pre, u64)>, Error> {
        self.labelled(&PRE)
    }

    /// `-N`, or a word of [`POST`] with its optional number.
    fn post(&mut self) -> Result<Option<u64>, Error> {
        let start = self.at;
        if self.word("-") {
            if let Some(number) = self.number()? {
                return Ok(Some(number));
            }
            self.at = start;
        }
        let words = POST.map(|word| (word, ()));
        Ok(self.labelled(&words)?.map(|((), number)| number))
    }

    fn dev(&mut self) -> Result<Option<u64>, Error> {
        Ok(self.labelled(&[("dev", ())])?.map(|((), number)| number))
    }

    /// `+` and segments of letters and digits, joined by `-`, `_` or `.`.
    fn local(&mut self) -> Result<Vec<Local>, Error> {
        if !self.word("+") {
            return Ok(Vec::new());
        }
        let mut segments = Vec::new();
        loop {
            let length = self
                .rest()
                .bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .count();
            if length == 0 {
                return Err(self.wrong());
            }
            let start = self.at;
            let end = start.saturating_add(length);
            let segment = self.text.get(start..end).unwrap_or_default();
            segments.push(if leading_digits(segment) == length {
                Local::Number(number(segment, self.place(start), MOST_UNSIGNED)?)
            } else {
                Local::Word(segment.to_owned())
            });
            self.at = end;
            if !self.rest().starts_with(SEPARATORS) {
                return Ok(segments);
            }
            self.at = self.at.saturating_add(1);
        }
    }

    /// A number, where digits start here.
    fn number(&mut self) -> Result<Option<u64>, Error> {
        let length = leading_digits(self.rest());
        if length == 0 {
            return Ok(None);
        }
        let start = self.at;
        let end = start.saturating_add(length);
        let value = number(
            self.text.get(start..end).unwrap_or_default(),
            self.place(start),
            MOST_UNSIGNED,
        )?;
        self.at = end;
        Ok(Some(value))
    }

    /// An optional `-`, `_` or `.`.
    fn separator(&mut self) {
        if self.rest().starts_with(SEPARATORS) {
            self.at = self.at.saturating_add(1);
        }
    }

    /// Whether `word` is here, taking it where it is.
    fn word(&mut self, word: &str) -> bool {
        let found = self.rest().starts_with(word);
        if found {
            self.at = self.at.saturating_add(word.len());
        }
        found
    }

    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Where `at` of the trimmed text is in the caller's.
    const fn place(&self, at: usize) -> usize {
        self.offset.saturating_add(at)
    }

    fn wrong(&self) -> Error {
        Error::Syntax {
            at: self.place(self.at),
        }
    }
}

#[cfg(test)]
mod tests;
