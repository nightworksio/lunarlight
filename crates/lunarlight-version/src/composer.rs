//! A PHP package's version, as Composer reads and orders it.

use std::cmp::Ordering;
use std::fmt;

use lunarlight_bytes::leading_digits;

use crate::number::{MOST_SIGNED, number};
use crate::{Error, Limits, Standing, Step};

/// The words of a stability, in the order Composer's pattern tries them.
const STABILITIES: [&str; 9] = [
    "stable", "beta", "b", "RC", "alpha", "a", "patch", "pl", "p",
];

/// The flags a requirement may end a version with, which Composer takes off.
const FLAGS: [&str; 5] = ["stable", "RC", "beta", "alpha", "dev"];

/// The names Composer reads as the default branch, without `dev-`.
const DEFAULT_BRANCHES: [&str; 3] = ["master", "trunk", "default"];

/// The number a branch's `x` stands for, which sorts after every release
/// of the branch.
const ANY: &str = "9999999";

/// What PHP's `trim` takes off.
const PHP_SPACE: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\u{b}'];

/// A part of a normalized version, as PHP's `version_compare` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Piece {
    Number(u64),
    /// A word, by the rank `version_compare` gives it.
    Word(i8),
}

/// The rank `version_compare` gives a number against a word, and the end
/// of a version against a word.
const NUMBER: i8 = 4;

/// A version as Composer reads one: `1.2.3`, `v1.2`, `1.0.0-beta2`,
/// `2010-01-02`, `2.x-dev`, or a branch, `dev-main`.
///
/// It is read as Composer's `VersionParser::normalize` reads it, and holds
/// the normalized form that writes, `1.2.0.0`, `1.0.0.0-beta2`,
/// `2.9999999.9999999.9999999-dev`, `dev-main`: up to four numbers, padded
/// with zeros, then a stability, `dev`, `alpha`, `beta`, `RC` or `patch`,
/// its numbers and `-dev`. Build metadata after `+` and a stability flag
/// after `@` are taken off, and `master`, `trunk` and `default` are the
/// branches `dev-master`, `dev-trunk` and `dev-default`. What Composer
/// reads only in a requirement, an alias with ` as `, is refused, as is any
/// space or NUL inside.
///
/// Two versions are ordered as Composer orders them, by PHP's
/// `version_compare` over the normalized forms: numbers by value, then
/// `dev` before `alpha`, `beta` and `RC`, those before the release, and
/// `patch` after it. A branch is ordered against nothing but itself: it
/// moves, so no number says where it stands. A number is held up to
/// 2⁶³ − 1, what PHP holds, and one past it refused.
///
/// `==` and [`Hash`] compare the normalized form, and
/// [`against`](Self::against) compares order, as `version_compare` does:
/// two forms it reads as one version are unequal and the same. A set of
/// versions keeps both; one that should keep one of each order compares by
/// `against`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Composer {
    normalized: String,
    pieces: Vec<Piece>,
    /// How many of the pieces are the release's numbers.
    release: usize,
    branch: bool,
    /// The stability, as its normalized word, where one is written.
    stability: Option<String>,
    dev: bool,
}

impl Composer {
    /// `text` read as Composer reads a version.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] past `limits`, [`Error::Empty`] for no text or
    /// only space, [`Error::TooLarge`] for a number past 2⁶³ − 1, and
    /// [`Error::Syntax`] for what Composer does not read as a version.
    pub fn read(text: &str, limits: &Limits) -> Result<Self, Error> {
        limits.hold(text)?;
        let trimmed = text.trim_matches(PHP_SPACE);
        if trimmed.is_empty() {
            return Err(Error::Empty);
        }
        let offset = text
            .len()
            .saturating_sub(text.trim_start_matches(PHP_SPACE).len());
        if let Some(space) = trimmed.find(|c: char| c.is_whitespace() || c == '\0') {
            return Err(Error::Syntax {
                at: offset.saturating_add(space),
            });
        }
        let mut version = without_flag(trimmed);
        if DEFAULT_BRANCHES.contains(&version) {
            return Ok(Self::branch(format!("dev-{version}")));
        }
        if version
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("dev-"))
        {
            let name = version.get(4..).unwrap_or_default();
            return Ok(Self::branch(format!("dev-{name}")));
        }
        if let Some((before, after)) = version.split_once('+')
            && !before.is_empty()
            && !before.contains(',')
            && !after.is_empty()
        {
            version = before;
        }
        let read = classical(version)
            .or_else(|| dated(version))
            .or_else(|| numbered_branch(version))
            .ok_or_else(|| Error::Syntax {
                at: offset.saturating_add(stopped(version)),
            })?;
        Self::numbered(read, offset)
    }

    /// The normalized form, as Composer writes it.
    #[must_use]
    pub fn normalized(&self) -> &str {
        &self.normalized
    }

    /// Whether it is a branch, `dev-` and a name, which has no order.
    #[must_use]
    pub const fn is_branch(&self) -> bool {
        self.branch
    }

    /// Whether its stability is not stable: a branch, `-dev`, `alpha`,
    /// `beta` or `RC`. A `patch` is stable.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        self.branch
            || self.dev
            || self
                .stability
                .as_deref()
                .is_some_and(|word| ["alpha", "beta", "RC"].contains(&word))
    }

    /// How it stands against `other`: untellable where either is a branch
    /// and they are not the same one.
    #[must_use]
    pub fn against(&self, other: &Self) -> Standing {
        if self.branch || other.branch {
            return if self.normalized == other.normalized {
                Standing::Same
            } else {
                Standing::Untellable
            };
        }
        Standing::from(self.order(other).0)
    }

    /// How large the step to `other` is.
    #[must_use]
    pub fn step(&self, other: &Self) -> Step {
        if self.branch || other.branch {
            return if self.normalized == other.normalized {
                Step::Same
            } else {
                Step::Untellable
            };
        }
        let (ordering, index) = self.order(other);
        if ordering.is_eq() {
            Step::Same
        } else if index < self.release.max(other.release) {
            Step::of_number(index)
        } else if self.is_post() && other.is_post() {
            Step::Post
        } else {
            Step::PreRelease
        }
    }

    /// Whether it is a release or a `patch` of one, with no `-dev`.
    fn is_post(&self) -> bool {
        !self.dev && self.stability.as_deref().is_none_or(|word| word == "patch")
    }

    /// The order of the two, as `version_compare` gives it, and the index
    /// of the piece that decided it.
    ///
    /// A version that runs out of pieces first is compared as though it
    /// went on with `#`, which `version_compare` ranks above every word of
    /// a pre-release, below every number and below `patch`: `1.0` is
    /// before `1.0.0`, and after `1.0-beta`.
    fn order(&self, other: &Self) -> (Ordering, usize) {
        let longest = self.pieces.len().max(other.pieces.len());
        for index in 0..longest {
            // Below the longest, one of the two has a piece at least.
            let ordering = match (self.pieces.get(index), other.pieces.get(index)) {
                (Some(one), Some(two)) => pieces(*one, *two),
                (Some(one), None) => past_end(*one),
                (None, two) => two.map_or(Ordering::Equal, |two| past_end(*two).reverse()),
            };
            if ordering.is_ne() {
                return (ordering, index);
            }
        }
        (Ordering::Equal, longest)
    }

    fn branch(normalized: String) -> Self {
        Self {
            normalized,
            pieces: Vec::new(),
            release: 0,
            branch: true,
            stability: None,
            dev: true,
        }
    }

    /// A version that is not a branch, from what the patterns read.
    fn numbered(read: Read, offset: usize) -> Result<Self, Error> {
        let mut normalized = read.release.join(".");
        let mut stability = None;
        let mut dev = read.dev;
        if let Some((word, numbers)) = read.stability {
            if word == "stable" {
                // Composer returns the release at once for a stability
                // written `stable`, whatever follows it.
                dev = false;
            } else {
                let expanded = expanded(&word);
                normalized.push('-');
                normalized.push_str(&expanded);
                normalized.push_str(numbers.trim_start_matches(['.', '-']));
                stability = Some(expanded);
            }
        }
        if dev {
            normalized.push_str("-dev");
        }
        let pieces = canonical(&normalized, offset)?;
        Ok(Self {
            normalized,
            pieces,
            release: read.release.len(),
            branch: false,
            stability,
            dev,
        })
    }
}

/// The normalized form.
impl fmt::Display for Composer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.normalized)
    }
}

/// What the patterns read of a version that is not a branch.
#[derive(Debug, PartialEq, Eq)]
struct Read {
    /// The release's numbers, as they are written.
    release: Vec<String>,
    /// The stability's word, as written, and the numbers after it.
    stability: Option<(String, String)>,
    dev: bool,
}

/// `version` without a stability flag, `@dev` or `@beta`, at its end.
fn without_flag(version: &str) -> &str {
    let Some((before, flag)) = version.rsplit_once('@') else {
        return version;
    };
    if FLAGS.iter().any(|known| known.eq_ignore_ascii_case(flag)) {
        before
    } else {
        version
    }
}

/// `v?(\d{1,5}+)(\.\d++)?(\.\d++)?(\.\d++)?` and a modifier: a version
/// written as up to four numbers, the first of no more than five digits.
fn classical(version: &str) -> Option<Read> {
    let rest = without_v(version);
    let first = leading_digits(rest).min(5);
    if first == 0 {
        return None;
    }
    let mut release = vec![rest.get(..first)?.to_owned()];
    let mut rest = rest.get(first..)?;
    while release.len() < 4 {
        let Some(after) = rest.strip_prefix('.') else {
            break;
        };
        let length = leading_digits(after);
        if length == 0 {
            break;
        }
        release.push(after.get(..length)?.to_owned());
        rest = after.get(length..)?;
    }
    let (stability, dev) = modifier(rest)?;
    release.resize(4, "0".to_owned());
    Some(Read {
        release,
        stability,
        dev,
    })
}

/// `v?(\d{4}(?:[.:-]?\d{2}){1,6}(?:[.:-]?\d{1,3}){0,2})` and a modifier: a
/// version written as a date and a time, each part of which is a number.
///
/// Of the ways the pattern can read the date, the longest that leaves a
/// modifier after it is the one its greedy quantifiers find first.
fn dated(version: &str) -> Option<Read> {
    let rest = without_v(version);
    let mut ends = Vec::new();
    if leading_digits(rest) >= 4 {
        date_ends(rest, 4, 0, 0, &mut ends);
    }
    ends.sort_unstable();
    ends.dedup();
    ends.iter().rev().find_map(|end| {
        let (date, after) = rest.split_at_checked(*end)?;
        let (stability, dev) = modifier(after)?;
        let release = date
            .split(|c: char| !c.is_ascii_digit())
            .map(str::to_owned)
            .collect();
        Some(Read {
            release,
            stability,
            dev,
        })
    })
}

/// Every place a date can end, read from `at` of `text`, having read
/// `pairs` two-digit parts and `tails` parts of one to three digits.
fn date_ends(text: &str, at: usize, pairs: usize, tails: usize, ends: &mut Vec<usize>) {
    if pairs >= 1 {
        ends.push(at);
    }
    // A separator before the next part is passed over: read from the
    // separator itself, the part would start with no digit.
    let rest = text.get(at..).unwrap_or_default();
    let skip = usize::from(rest.starts_with(['.', ':', '-']));
    let run = leading_digits(rest.get(skip..).unwrap_or_default());
    let start = at.saturating_add(skip);
    if tails == 0 && pairs < 6 && run >= 2 {
        date_ends(
            text,
            start.saturating_add(2),
            pairs.saturating_add(1),
            0,
            ends,
        );
    }
    if pairs >= 1 && tails < 2 {
        for length in 1..=run.min(3) {
            date_ends(
                text,
                start.saturating_add(length),
                pairs,
                tails.saturating_add(1),
                ends,
            );
        }
    }
}

/// A branch named by numbers and `x`, as in `2.x-dev` or `1.0.*-dev`,
/// which Composer reads as the highest version the branch can hold.
fn numbered_branch(version: &str) -> Option<Read> {
    let lowered = version.to_ascii_lowercase();
    let before = lowered.strip_suffix("dev")?;
    let name = before.strip_suffix(['.', '-']).unwrap_or(before);
    let name = version.get(..name.len())?;
    let rest = without_v(name);
    let first = leading_digits(rest);
    if first == 0 {
        return None;
    }
    let mut release = vec![rest.get(..first)?.to_owned()];
    let mut rest = rest.get(first..)?;
    while !rest.is_empty() && release.len() < 4 {
        let after = rest.strip_prefix('.')?;
        let length = leading_digits(after);
        let part = if length > 0 {
            after.get(..length)?
        } else if after.starts_with(['x', 'X', '*']) {
            ANY
        } else {
            return None;
        };
        release.push(part.to_owned());
        rest = after.get(length.max(1)..)?;
    }
    if !rest.is_empty() {
        return None;
    }
    release.resize(4, ANY.to_owned());
    Some(Read {
        release,
        stability: None,
        dev: true,
    })
}

/// `[._-]?(?:(stable|beta|b|RC|alpha|a|patch|pl|p)((?:[.-]?\d+)*+)?)?([.-]?dev)?$`,
/// without regard to case: the stability, as written, with the numbers
/// after it, and whether `dev` ends the version. The first reading the
/// pattern tries that reaches the end is the one taken.
///
/// A separator at the start is taken: a reading that leaves it reaches the
/// end only where one that takes it does, since no stability starts with
/// one and `dev` takes one alone before it.
fn modifier(text: &str) -> Option<(Option<(String, String)>, bool)> {
    let rest = text.strip_prefix(['.', '_', '-']).unwrap_or(text);
    for word in STABILITIES {
        let Some(written) = rest.get(..word.len()) else {
            continue;
        };
        if !written.eq_ignore_ascii_case(word) {
            continue;
        }
        let after = rest.get(word.len()..)?;
        let numbers = stability_numbers(after);
        if let Some(dev) = dev_end(after.get(numbers..)?) {
            let numbers = after.get(..numbers)?.to_owned();
            return Some((Some((written.to_owned(), numbers)), dev));
        }
    }
    dev_end(rest).map(|dev| (None, dev))
}

/// How long the run `(?:[.-]?\d+)*+` at the start of `text` is: numbers,
/// each after an optional `.` or `-`, taken whole.
fn stability_numbers(text: &str) -> usize {
    let mut length = 0;
    loop {
        let rest = text.get(length..).unwrap_or_default();
        let skip = usize::from(rest.starts_with(['.', '-']));
        let run = leading_digits(rest.get(skip..).unwrap_or_default());
        if run == 0 {
            return length;
        }
        length = length.saturating_add(skip).saturating_add(run);
    }
}

/// `([.-]?dev)?$`: whether `text` is `dev` with an optional `.` or `-`
/// before it, `Some(false)` where it is nothing, and `None` otherwise.
fn dev_end(text: &str) -> Option<bool> {
    if text.is_empty() {
        return Some(false);
    }
    let dev = text.strip_prefix(['.', '-']).unwrap_or(text);
    dev.eq_ignore_ascii_case("dev").then_some(true)
}

/// `version` without a `v` or `V` before it.
fn without_v(version: &str) -> &str {
    version.strip_prefix(['v', 'V']).unwrap_or(version)
}

/// Where a version stops reading as one: after the `v`, the digits and the
/// dots it starts with.
fn stopped(version: &str) -> usize {
    let rest = without_v(version);
    let read = rest
        .bytes()
        .take_while(|byte| byte.is_ascii_digit() || *byte == b'.')
        .count();
    version
        .len()
        .saturating_sub(rest.len())
        .saturating_add(read)
}

/// The stability as Composer writes it in a normalized version.
fn expanded(word: &str) -> String {
    let lowered = word.to_ascii_lowercase();
    match lowered.as_str() {
        "a" => "alpha".to_owned(),
        "b" => "beta".to_owned(),
        "p" | "pl" => "patch".to_owned(),
        "rc" => "RC".to_owned(),
        _ => lowered,
    }
}

/// The parts of a normalized version as `version_compare` reads them: `-`,
/// `_` and `+` are `.`, and a `.` stands between digits and what is not.
fn canonical(normalized: &str, offset: usize) -> Result<Vec<Piece>, Error> {
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    let mut last: Option<char> = None;
    for c in normalized.chars() {
        let digit = c.is_ascii_digit();
        let breaks = last.is_some_and(|last| last.is_ascii_digit() != digit && last != '.');
        if (!c.is_ascii_alphanumeric() || (breaks && c != '.')) && !part.is_empty() {
            parts.push(std::mem::take(&mut part));
        }
        if c.is_ascii_alphanumeric() {
            part.push(c);
        }
        last = Some(c);
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
        .iter()
        .map(|part| {
            if leading_digits(part) == part.len() {
                number(part, offset, MOST_SIGNED).map(Piece::Number)
            } else {
                Ok(Piece::Word(rank(part)))
            }
        })
        .collect()
}

/// The rank `version_compare` gives a word: the first of its special forms
/// the word starts with, and below them all where it starts with none.
fn rank(word: &str) -> i8 {
    const FORMS: [(&str, i8); 9] = [
        ("dev", 0),
        ("alpha", 1),
        ("a", 1),
        ("beta", 2),
        ("b", 2),
        ("RC", 3),
        ("rc", 3),
        ("pl", 5),
        ("p", 5),
    ];
    FORMS
        .iter()
        .find(|(form, _)| word.starts_with(form))
        .map_or(-1, |(_, rank)| *rank)
}

/// How a piece stands against the `#` a version that ran out of pieces is
/// compared as: above it as a number, and as its rank says as a word.
fn past_end(piece: Piece) -> Ordering {
    match piece {
        Piece::Number(_) => Ordering::Greater,
        Piece::Word(rank) => rank.cmp(&NUMBER),
    }
}

/// Two pieces ordered: numbers by value, words by rank, and a number as
/// `version_compare` ranks it against a word.
fn pieces(one: Piece, two: Piece) -> Ordering {
    match (one, two) {
        (Piece::Number(one), Piece::Number(two)) => one.cmp(&two),
        (Piece::Word(one), Piece::Word(two)) => one.cmp(&two),
        (Piece::Number(_), Piece::Word(rank)) => NUMBER.cmp(&rank),
        (Piece::Word(rank), Piece::Number(_)) => rank.cmp(&NUMBER),
    }
}

#[cfg(test)]
mod tests;
