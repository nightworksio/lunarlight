//! Semantic Versioning 2.0.0, as its grammar writes a version.

use std::cmp::Ordering;
use std::fmt;

use crate::number::{UNSIGNED, number};
use crate::{Error, Limits, Standing, Step};

/// A version as Semantic Versioning 2.0.0 writes one: three numbers, an
/// optional pre-release after `-` and optional build metadata after `+`.
///
/// It is read strictly, as the specification's grammar has it: no `v`
/// before it, no space around it, no number with a leading zero, no empty
/// identifier. A tag that adds a `v` is read as a [`Tag`](crate::Tag), or
/// read here once the caller has taken it off.
///
/// Precedence is the specification's (section 11): the numbers, then a
/// version with a pre-release before the one without, then the
/// pre-release's identifiers one by one, numbers by value below words in
/// ASCII order, and more identifiers after fewer. Build metadata takes no
/// part, so two versions that differ only there are the [`Standing::Same`],
/// a [`Step::Build`] apart.
///
/// `==` and [`Hash`] compare what is written, build metadata included, and
/// [`against`](Self::against) compares precedence: `1.0.0+a` and `1.0.0+b`
/// are unequal and the same version. A set of versions keeps both; one
/// that should keep one of each precedence compares by `against`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
    build: Vec<String>,
}

impl SemVer {
    /// `text` read as a `SemVer` version.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] past `limits`, [`Error::Empty`] for no text,
    /// [`Error::LeadingZero`] for a number written with one, and
    /// [`Error::TooLarge`] for one of the three numbers past 2⁶⁴ − 1, which
    /// is where the specification's readers stop. Anything else that is not
    /// its grammar is [`Error::Syntax`].
    pub fn read(text: &str, limits: &Limits) -> Result<Self, Error> {
        limits.hold(text)?;
        let (rest, build) = match text.split_once('+') {
            Some((rest, build)) => (rest, Some(build)),
            None => (text, None),
        };
        let (core, pre) = match rest.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (rest, None),
        };
        let mut at = 0_usize;
        let mut numbers = Vec::with_capacity(3);
        for part in core.split('.') {
            if numbers.len() == 3 {
                return Err(Error::Syntax {
                    at: at.saturating_sub(1),
                });
            }
            numbers.push(numeric(part, at)?);
            at = at.saturating_add(part.len()).saturating_add(1);
        }
        let &[major, minor, patch] = numbers.as_slice() else {
            return Err(Error::Syntax { at: core.len() });
        };
        let mut start = core.len().saturating_add(1);
        let pre = match pre {
            Some(pre) => identifiers(pre, start, true)?,
            None => Vec::new(),
        };
        start = rest.len().saturating_add(1);
        let build = match build {
            Some(build) => identifiers(build, start, false)?,
            None => Vec::new(),
        };
        Ok(Self {
            major,
            minor,
            patch,
            pre,
            build,
        })
    }

    /// The first number, which moves with a change that breaks.
    #[must_use]
    pub const fn major(&self) -> u64 {
        self.major
    }

    /// The second number, which moves with a change that adds.
    #[must_use]
    pub const fn minor(&self) -> u64 {
        self.minor
    }

    /// The third number, which moves with a fix.
    #[must_use]
    pub const fn patch(&self) -> u64 {
        self.patch
    }

    /// The pre-release's identifiers, in order; none for a release.
    #[must_use]
    pub fn pre_release(&self) -> &[String] {
        &self.pre
    }

    /// The build metadata's identifiers, in order.
    #[must_use]
    pub fn build(&self) -> &[String] {
        &self.build
    }

    /// Whether it has a pre-release.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        !self.pre.is_empty()
    }

    /// Its precedence against `other`, the specification's section 11.
    #[must_use]
    pub fn precedence(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    let pairs = self.pre.iter().zip(&other.pre);
                    pairs
                        .map(|(one, two)| identifier(one, two))
                        .find(|ordering| ordering.is_ne())
                        .unwrap_or_else(|| self.pre.len().cmp(&other.pre.len()))
                }
            })
    }

    /// How it stands against `other`: always an order.
    #[must_use]
    pub fn against(&self, other: &Self) -> Standing {
        Standing::from(self.precedence(other))
    }

    /// How large the step to `other` is.
    #[must_use]
    pub fn step(&self, other: &Self) -> Step {
        let numbers = [
            (self.major, other.major),
            (self.minor, other.minor),
            (self.patch, other.patch),
        ];
        if let Some(index) = numbers.iter().position(|(one, two)| one != two) {
            Step::of_number(index)
        } else if self.pre != other.pre {
            Step::PreRelease
        } else if self.build != other.build {
            Step::Build
        } else {
            Step::Same
        }
    }
}

/// The version as it was read, which is its one spelling.
impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        if !self.build.is_empty() {
            write!(f, "+{}", self.build.join("."))?;
        }
        Ok(())
    }
}

/// A numeric identifier of the version core: `0`, or digits that do not
/// start with `0`.
fn numeric(part: &str, at: usize) -> Result<u64, Error> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        let wrong = part
            .bytes()
            .position(|byte| !byte.is_ascii_digit())
            .unwrap_or_default();
        return Err(Error::Syntax {
            at: at.saturating_add(wrong),
        });
    }
    if part.len() > 1 && part.starts_with('0') {
        return Err(Error::LeadingZero { at });
    }
    number(part, at, UNSIGNED)
}

/// The dot-separated identifiers of a pre-release, which may not have a
/// number with a leading zero, or of build metadata, which may.
fn identifiers(text: &str, start: usize, pre: bool) -> Result<Vec<String>, Error> {
    let mut at = start;
    let mut found = Vec::new();
    for identifier in text.split('.') {
        let wrong = identifier
            .bytes()
            .position(|byte| !(byte.is_ascii_alphanumeric() || byte == b'-'));
        if identifier.is_empty() || wrong.is_some() {
            return Err(Error::Syntax {
                at: at.saturating_add(wrong.unwrap_or_default()),
            });
        }
        let digits = identifier.bytes().all(|byte| byte.is_ascii_digit());
        if pre && digits && identifier.len() > 1 && identifier.starts_with('0') {
            return Err(Error::LeadingZero { at });
        }
        found.push(identifier.to_owned());
        at = at.saturating_add(identifier.len()).saturating_add(1);
    }
    Ok(found)
}

/// Two pre-release identifiers ordered: numbers by value, which with no
/// leading zero is by length and then by digit, below words, which are in
/// ASCII order.
fn identifier(one: &str, two: &str) -> Ordering {
    let number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    match (number(one), number(two)) {
        (true, true) => one.len().cmp(&two.len()).then_with(|| one.cmp(two)),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => one.cmp(two),
    }
}

#[cfg(test)]
mod tests;
