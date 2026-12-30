//! A container image's tag, and the version it carries where it carries
//! one.

use std::fmt;

use crate::build::in_tag;
use crate::number::whole;
use crate::{BuildForm, Error, Limits, Standing, Step};

/// The most bytes a tag has, each a character of ASCII, as the OCI
/// distribution specification writes the grammar every registry takes:
/// public, so that a caller that refuses a longer tag before it reads one
/// names the same bound.
pub const MOST_TAG_BYTES: usize = 128;

/// A container image's tag, as a registry takes one: a letter, a digit or
/// `_`, then up to 127 of those, `.` and `-`.
///
/// A tag is a version where it reads as one: an optional `v`, then numbers
/// joined by dots, then an optional suffix after the first `-`, as in
/// `v3.3.0`, `4.0` or `4.0.20.3014-ls327`. What follows the hyphen in a tag
/// is a variant, not a pre-release: `4.0.15-ls123` is the release `4.0.15`
/// built again by someone else, not a version before it, and reading it as
/// earlier would make a downgrade look like an upgrade.
///
/// So tags are ordered by their numbers alone, a number they do not have
/// read as zero, so `4.0` precedes `4.0.1` and is the same as `4.0.0`. Two
/// tags of one release whose suffixes differ cannot be ordered, and nor can
/// a tag that is not a version, `latest` or `nightly`, against any but
/// itself. Where the caller knows how a builder counts its builds,
/// [`against_built`](Self::against_built) orders those of one release.
///
/// `==` and [`Hash`] compare the tag as it is written, and
/// [`against`](Self::against) compares order: `v1.0` and `1.0.0` are
/// unequal and the same version. A set of tags keeps both; one that should
/// keep one of each order compares by `against`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag {
    text: String,
    numbers: Option<Vec<u64>>,
    suffix: Option<String>,
}

impl Tag {
    /// `text` read as an image tag.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] past `limits`, [`Error::Empty`] for no text, and
    /// [`Error::Syntax`] where it is not a tag a registry takes, which is
    /// also where it is longer than [`MOST_TAG_BYTES`]. A tag that is not a
    /// version is read, as a tag whose [`release`](Self::release) is
    /// `None`.
    pub fn read(text: &str, limits: &Limits) -> Result<Self, Error> {
        limits.hold(text)?;
        let first = text
            .bytes()
            .next()
            .filter(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
        if first.is_none() {
            return Err(Error::Syntax { at: 0 });
        }
        if let Some(wrong) = text.bytes().position(|byte| !in_tag(byte)) {
            return Err(Error::Syntax { at: wrong });
        }
        if text.len() > MOST_TAG_BYTES {
            return Err(Error::Syntax { at: MOST_TAG_BYTES });
        }
        let (release, suffix) = match text.split_once('-') {
            Some((release, suffix)) => (release, Some(suffix.to_owned())),
            None => (text, None),
        };
        Ok(Self {
            text: text.to_owned(),
            numbers: numbers(release.strip_prefix('v').unwrap_or(release)),
            suffix,
        })
    }

    /// The tag as it was read.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The numbers of the release it carries, or `None` where it is not a
    /// version.
    #[must_use]
    pub fn release(&self) -> Option<&[u64]> {
        self.numbers.as_deref()
    }

    /// What follows the first `-`, where there is one: the variant a
    /// release was built as.
    #[must_use]
    pub fn suffix(&self) -> Option<&str> {
        self.suffix.as_deref()
    }

    /// How it stands against `other`.
    #[must_use]
    pub fn against(&self, other: &Self) -> Standing {
        if self.text == other.text {
            return Standing::Same;
        }
        let (Some(one), Some(two)) = (&self.numbers, &other.numbers) else {
            return Standing::Untellable;
        };
        match padded(one, two).find(|(one, two)| one != two) {
            Some((one, two)) => Standing::from(one.cmp(&two)),
            None if self.suffix == other.suffix => Standing::Same,
            None => Standing::Untellable,
        }
    }

    /// How it stands against `other`, two builds of one release ordered by
    /// the number their suffixes hold where both are of `form`: with
    /// `ls{build}`, `4.0.15-ls123` is earlier than `4.0.15-ls124`, and the
    /// same as `4.0.15-ls0123`.
    ///
    /// Tags of two releases are ordered by their releases, whatever their
    /// builds. A build of another form, and the release's own tag, which has
    /// no suffix, stay untellable against a build of this one: the form says
    /// nothing of either.
    #[must_use]
    pub fn against_built(&self, other: &Self, form: &BuildForm) -> Standing {
        // The step is a build where the release is one and the suffixes are
        // not.
        if self.step(other) != Step::Build {
            return self.against(other);
        }
        let build = |tag: &Self| form.build(tag.suffix()?);
        match (build(self), build(other)) {
            (Some(one), Some(two)) => Standing::from(one.cmp(&two)),
            _ => Standing::Untellable,
        }
    }

    /// How large the step to `other` is: the suffix alone moving is a
    /// [`Step::Build`], the same release built again.
    #[must_use]
    pub fn step(&self, other: &Self) -> Step {
        if self.text == other.text {
            return Step::Same;
        }
        let (Some(one), Some(two)) = (&self.numbers, &other.numbers) else {
            return Step::Untellable;
        };
        match padded(one, two).position(|(one, two)| one != two) {
            Some(index) => Step::of_number(index),
            None if self.suffix == other.suffix => Step::Same,
            None => Step::Build,
        }
    }
}

/// The tag as it was read.
impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The numbers a release is written as, or `None` where it is not numbers
/// joined by dots, or one is too large to hold: a release that cannot be
/// read whole is one whose order is not asserted.
pub(crate) fn numbers(release: &str) -> Option<Vec<u64>> {
    release.split('.').map(whole).collect()
}

/// The numbers of two releases side by side, the shorter's missing ones as
/// zero.
pub(crate) fn padded<'a>(one: &'a [u64], two: &'a [u64]) -> impl Iterator<Item = (u64, u64)> + 'a {
    let longest = one.len().max(two.len());
    (0..longest).map(|index| {
        let at = |numbers: &[u64]| numbers.get(index).copied().unwrap_or(0);
        (at(one), at(two))
    })
}

#[cfg(test)]
mod tests;
