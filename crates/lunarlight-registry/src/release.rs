//! What a registry lists of a package: its versions, each read in the
//! registry's scheme, with when it was published.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use jiff::Timestamp;
use lunarlight_http::Validators;
use lunarlight_version::{Limits as VersionLimits, Scheme, Standing, Step, Version};
use serde::ser::SerializeStruct as _;
use serde::{Serialize, Serializer};

use crate::elsewhere::Elsewhere;

/// What a flow found: the thing asked for, or that the registry has no such
/// package or namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered<T> {
    /// What the registry answered.
    Found(T),
    /// The registry has no such package or namespace: it answered `404`.
    /// A package that is still to be published is one, and so is one
    /// removed.
    Missing,
}

impl<T> Answered<T> {
    /// What was found, where something was.
    #[must_use]
    pub fn found(self) -> Option<T> {
        match self {
            Self::Found(found) => Some(found),
            Self::Missing => None,
        }
    }
}

/// One version of a package, as its registry lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    version: String,
    parsed: Option<Version>,
    published: Option<Timestamp>,
}

impl Release {
    /// The version `version` of a package whose registry writes versions in
    /// `scheme`, published at `published` where the registry says.
    pub(crate) fn new(version: String, scheme: Scheme, published: Option<Timestamp>) -> Self {
        let parsed = Version::read(scheme, &version, &VersionLimits::new()).ok();
        Self {
            version,
            parsed,
            published,
        }
    }

    /// The version as the registry writes it.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The version read in its registry's scheme, where it reads as one:
    /// an npm or a crates.io version as Semantic Versioning's, a Packagist
    /// one as Composer's, a Python one as PEP 440's, a Docker Hub tag as a
    /// tag. A version its scheme does not read, such as a Python release
    /// older than PEP 440, is nothing here, and is listed all the same.
    #[must_use]
    pub const fn parsed(&self) -> Option<&Version> {
        self.parsed.as_ref()
    }

    /// When it was published, where the registry says: a Python index's
    /// HTML page never does, and a package's metadata may leave a version
    /// out.
    #[must_use]
    pub const fn published(&self) -> Option<Timestamp> {
        self.published
    }

    /// Whether it is a pre-release, as its scheme reads one; never where
    /// the scheme does not read it, or says nothing of it, as of a tag.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        self.parsed.as_ref().is_some_and(Version::is_pre_release)
    }
}

/// The version as the registry writes it, when it was `published` as RFC
/// 3339 writes a moment, null where the registry does not say, and whether
/// it is a `pre_release`.
impl Serialize for Release {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut said = serializer.serialize_struct("Release", 3)?;
        said.serialize_field("version", &self.version)?;
        said.serialize_field("published", &self.published.map(|at| at.to_string()))?;
        said.serialize_field("pre_release", &self.is_pre_release())?;
        said.end()
    }
}

/// A package's versions, as one reading of its registry found them, the
/// most recently published first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Releases {
    read: Vec<Release>,
    whole: bool,
    reached: bool,
    elsewhere: Option<Elsewhere>,
    validators: Validators,
}

impl Releases {
    /// `releases` in the order they are given: the most recently published
    /// first, those the registry gives no time last, and among versions of
    /// one time the one written later first. A version listed twice, as
    /// two pages of a listing that moved may, is kept where it was first
    /// listed.
    pub(crate) fn new(mut releases: Vec<Release>, read: Read) -> Self {
        let mut seen = BTreeSet::new();
        releases.retain(|release| seen.insert(release.version.clone()));
        releases.sort_by(|one, two| {
            let time = |release: &Release| release.published.map(Reverse);
            match (time(one), time(two)) {
                (Some(one), Some(two)) => one.cmp(&two),
                (one, two) => two.is_some().cmp(&one.is_some()),
            }
            .then_with(|| two.version.cmp(&one.version))
        });
        Self {
            read: releases,
            whole: read.whole,
            reached: read.reached,
            elsewhere: read.elsewhere,
            validators: read.validators,
        }
    }

    /// Every version read, the most recently published first.
    #[must_use]
    pub fn releases(&self) -> &[Release] {
        &self.read
    }

    /// The most recently published version, where the registry says when
    /// any was: of versions it gives no time, as a Python index's HTML
    /// does, none is the newest.
    #[must_use]
    pub fn newest(&self) -> Option<&Release> {
        self.read
            .first()
            .filter(|release| release.published.is_some())
    }

    /// The highest version read, as its scheme orders versions, and a
    /// pre-release only where `pre_releases` says. A version its scheme
    /// does not read or gives no order, a Composer branch or a tag that is
    /// no version, such as `latest`, is passed over: being wrong about
    /// which is later is what ordering is for. Of two tags of one release
    /// that cannot be told apart, the release's own tag, with no suffix,
    /// is the higher, as `2.11.7` is of it and `2.11.7-alpine`; of two
    /// with suffixes, as builds tagged `-ls123` and `-ls124`, the one read
    /// first, the more recently published, is kept.
    #[must_use]
    pub fn highest(&self, pre_releases: bool) -> Option<&Release> {
        let mut highest: Option<(&Release, &Version)> = None;
        for release in &self.read {
            let Some(version) = release.parsed.as_ref().filter(|version| ordered(version)) else {
                continue;
            };
            if !pre_releases && version.is_pre_release() {
                continue;
            }
            highest = match highest {
                Some((_, best))
                    if version.against(best) != Standing::Later && !plainer(version, best) =>
                {
                    highest
                }
                _ => Some((release, version)),
            };
        }
        highest.map(|(release, _)| release)
    }

    /// Whether every version the registry lists was read: it answered
    /// them all at once, or the last page of its listing was read, and
    /// not where the registry counts more than its pages listed.
    #[must_use]
    pub const fn whole(&self) -> bool {
        self.whole
    }

    /// Whether the versions were read back to the moment they were asked
    /// for since, so that every version published since it was read. Never
    /// where none was given.
    ///
    /// It is told by the time the registry orders its listing by, as only
    /// that says what the pages after hold: a yanked version of crates.io
    /// counts, and of a Docker Hub tag, listed by when it was last updated,
    /// an earlier push does not.
    #[must_use]
    pub const fn reached(&self) -> bool {
        self.reached
    }

    /// The next page outside the API that ended the reading, where one did
    /// before the moment the versions were read back to was reached:
    /// versions published since it may be on the pages from there on, which
    /// were not read.
    #[must_use]
    pub const fn elsewhere(&self) -> Option<&Elsewhere> {
        self.elsewhere.as_ref()
    }

    /// The `ETag` the registry answered the first request with, which the
    /// next reading asks with.
    #[must_use]
    pub fn etag(&self) -> Option<&str> {
        self.validators.etag()
    }

    /// The `Last-Modified` the registry answered the first request with,
    /// which the next reading asks with.
    #[must_use]
    pub fn last_modified(&self) -> Option<&str> {
        self.validators.last_modified()
    }
}

/// Whether `version` has a place in its scheme's order: a Composer branch
/// moves, and a tag that is no version, such as `latest`, names none.
fn ordered(version: &Version) -> bool {
    match version {
        Version::Composer(composer) => !composer.is_branch(),
        Version::Tag(tag) => tag.release().is_some(),
        _ => true,
    }
}

/// Whether `version` is the release `best` is a build of, tagged with no
/// suffix where `best` has one: the two cannot be ordered, and the
/// release's own tag is the one a reader of the highest means.
fn plainer(version: &Version, best: &Version) -> bool {
    match (version, best) {
        (Version::Tag(tag), Version::Tag(built)) => {
            tag.suffix().is_none() && built.suffix().is_some() && version.step(best) == Step::Build
        }
        _ => false,
    }
}

/// A page of a package's versions, as its registry's reader read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Page {
    /// The versions found on it.
    pub(crate) found: Vec<Release>,
    /// How many it lists, those left out among them.
    pub(crate) listed: usize,
    /// How many the whole listing holds, where the registry says.
    pub(crate) counted: Option<u64>,
    /// The earliest moment on it of those the listing is ordered by, where
    /// it is ordered by any: everything on the pages after it is as early or
    /// earlier. It is no version's publication where the two differ.
    pub(crate) oldest: Option<Timestamp>,
    /// Where the page after it is, as the registry names it, where there is
    /// one.
    pub(crate) next: Option<String>,
}

impl Page {
    /// The page of a registry that answers every version at once, `found`.
    pub(crate) fn whole(found: Vec<Release>) -> Self {
        let oldest = found.iter().filter_map(Release::published).min();
        Self {
            listed: found.len(),
            counted: None,
            found,
            oldest,
            next: None,
        }
    }
}

/// What a reading says of itself, beside the versions it found.
#[derive(Debug, Clone, Default)]
pub(crate) struct Read {
    pub(crate) whole: bool,
    pub(crate) reached: bool,
    pub(crate) elsewhere: Option<Elsewhere>,
    pub(crate) validators: Validators,
}

/// Whether a registry that counted `counted` holds more than the `listed` its
/// pages listed, the last of which names no next.
pub(crate) fn holds_more(counted: Option<u64>, listed: usize) -> bool {
    counted.is_some_and(|counted| u64::try_from(listed).is_ok_and(|listed| listed < counted))
}

#[cfg(test)]
mod tests;
