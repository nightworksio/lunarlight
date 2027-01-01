//! A version of any of the schemes, and the bound on reading one.

use std::fmt;

use crate::{Composer, Error, Pep440, SemVer, Standing, Step, Tag, TagForm};

/// How a version is written, which is what says how it is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Scheme {
    /// Semantic Versioning 2.0.0.
    SemVer,
    /// Composer's versions of PHP packages.
    Composer,
    /// PEP 440's versions of Python packages.
    Pep440,
    /// A container image's tag.
    Tag,
}

impl Scheme {
    /// The scheme's name, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SemVer => "semver",
            Self::Composer => "composer",
            Self::Pep440 => "pep440",
            Self::Tag => "tag",
        }
    }
}

/// What a version is read within.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    length: usize,
}

impl Limits {
    /// The reader's own limits: at most 256 bytes, space around a version
    /// included, as npm reads a version: longer than any a registry carries.
    #[must_use]
    pub const fn new() -> Self {
        Self { length: 256 }
    }

    /// The same limits, reading a version of at most `length` bytes, space
    /// around it included.
    #[must_use]
    pub const fn length(mut self, length: usize) -> Self {
        self.length = length;
        self
    }

    /// The most bytes a version may have.
    #[must_use]
    pub const fn most_length(self) -> usize {
        self.length
    }

    /// Whether `text` is within the limits and is not empty.
    pub(crate) fn hold(self, text: &str) -> Result<(), Error> {
        if text.len() > self.length {
            return Err(Error::TooLong { limit: self.length });
        }
        if text.is_empty() {
            return Err(Error::Empty);
        }
        Ok(())
    }
}

/// 256 bytes.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// A version of one of the schemes.
///
/// `==` and [`Hash`] compare what each scheme holds of the text, as its
/// type says, and [`against`](Self::against) compares order: two spellings
/// of one version are unequal and the same. A set of versions keeps both;
/// one that should keep one of each order compares by `against`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Version {
    /// A Semantic Versioning 2.0.0 version.
    SemVer(SemVer),
    /// A Composer version.
    Composer(Composer),
    /// A PEP 440 version.
    Pep440(Pep440),
    /// An image tag.
    Tag(Tag),
}

impl Version {
    /// `text` read as a version of `scheme`.
    ///
    /// # Errors
    ///
    /// Where it is longer than `limits`, empty, or not a version of that
    /// scheme. An image tag is read wherever it is a tag, a version or not.
    pub fn read(scheme: Scheme, text: &str, limits: &Limits) -> Result<Self, Error> {
        Ok(match scheme {
            Scheme::SemVer => Self::SemVer(SemVer::read(text, limits)?),
            Scheme::Composer => Self::Composer(Composer::read(text, limits)?),
            Scheme::Pep440 => Self::Pep440(Pep440::read(text, limits)?),
            Scheme::Tag => Self::Tag(Tag::read(text, limits)?),
        })
    }

    /// The scheme it is written in.
    #[must_use]
    pub const fn scheme(&self) -> Scheme {
        match self {
            Self::SemVer(_) => Scheme::SemVer,
            Self::Composer(_) => Scheme::Composer,
            Self::Pep440(_) => Scheme::Pep440,
            Self::Tag(_) => Scheme::Tag,
        }
    }

    /// How it stands against `other`: untellable where `other` is of
    /// another scheme, or the scheme gives the two no order.
    #[must_use]
    pub fn against(&self, other: &Self) -> Standing {
        match (self, other) {
            (Self::SemVer(one), Self::SemVer(two)) => one.against(two),
            (Self::Composer(one), Self::Composer(two)) => one.against(two),
            (Self::Pep440(one), Self::Pep440(two)) => one.against(two),
            (Self::Tag(one), Self::Tag(two)) => one.against(two),
            _ => Standing::Untellable,
        }
    }

    /// How it stands against `other`, two image tags ordered as
    /// [`Tag::against_by`] orders them by `form`. A version of any other
    /// scheme stands as [`against`](Self::against) says: its scheme says
    /// what orders it.
    #[must_use]
    pub fn against_by(&self, other: &Self, form: &TagForm) -> Standing {
        match (self, other) {
            (Self::Tag(one), Self::Tag(two)) => one.against_by(two, form),
            _ => self.against(other),
        }
    }

    /// How large the step to `other` is, two image tags measured as
    /// [`Tag::step_by`] measures them by `form`, and any other version as
    /// [`step`](Self::step) does.
    #[must_use]
    pub fn step_by(&self, other: &Self, form: &TagForm) -> Step {
        match (self, other) {
            (Self::Tag(one), Self::Tag(two)) => one.step_by(two, form),
            _ => self.step(other),
        }
    }

    /// How large the step to `other` is: untellable where `other` is of
    /// another scheme, or either is not a version its scheme can measure.
    #[must_use]
    pub fn step(&self, other: &Self) -> Step {
        match (self, other) {
            (Self::SemVer(one), Self::SemVer(two)) => one.step(two),
            (Self::Composer(one), Self::Composer(two)) => one.step(two),
            (Self::Pep440(one), Self::Pep440(two)) => one.step(two),
            (Self::Tag(one), Self::Tag(two)) => one.step(two),
            _ => Step::Untellable,
        }
    }

    /// Whether it is a pre-release: `SemVer`'s with a pre-release, Composer's
    /// of any stability but stable, PEP 440's with a pre-release or a
    /// development release. A tag says nothing of it, so is never one.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        match self {
            Self::SemVer(version) => version.is_pre_release(),
            Self::Composer(version) => version.is_pre_release(),
            Self::Pep440(version) => version.is_pre_release(),
            Self::Tag(_) => false,
        }
    }
}

/// The version as its scheme writes it: `SemVer` and a tag as they were
/// read, Composer and PEP 440 normalized.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SemVer(version) => version.fmt(f),
            Self::Composer(version) => version.fmt(f),
            Self::Pep440(version) => version.fmt(f),
            Self::Tag(version) => version.fmt(f),
        }
    }
}

#[cfg(test)]
mod tests;
