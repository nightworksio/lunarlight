//! How much of what a registry answers is read.

use crate::registry::Registry;

/// The most bytes of an npm packument read, where the caller sets no
/// other: a package of thousands of versions, each with its manifest,
/// runs to tens of megabytes.
pub const MOST_PACKUMENT_BYTES: usize = 32 << 20;

/// The most bytes of a Python project's page read, where the caller sets
/// no other: a project of many versions lists a file for each platform of
/// each.
pub const MOST_PROJECT_BYTES: usize = 32 << 20;

/// The most bytes of a Packagist package's metadata read, where the caller
/// sets no other. It is minified, each version written as what changed
/// from the one before.
pub const MOST_METADATA_BYTES: usize = 16 << 20;

/// The most bytes of one page read, where the caller sets no other: a page
/// of a hundred of crates.io's versions or Docker Hub's tags, or of a
/// namespace's listing.
pub const MOST_PAGE_BYTES: usize = 4 << 20;

/// The most bytes of Docker Hub's answer to a token exchange read: a token
/// and little else.
pub const MOST_TOKEN_BYTES: usize = 64 << 10;

/// The most versions or packages one page asks for: crates.io and Docker
/// Hub list no more.
pub const MOST_PAGE: usize = 100;

/// The most pages of versions read back, where the caller sets no other.
pub const MOST_PAGES: usize = 4;

/// The most versions of a package read, where the caller sets no other.
/// Few packages list more; one that publishes a build for every commit
/// may, and its reader raises it.
pub const MOST_VERSIONS: usize = 20_000;

/// The most packages of a namespace read, where the caller sets no other.
pub const MOST_LISTED: usize = 10_000;

/// How much of what a registry answers is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    answer: Option<usize>,
    page: usize,
    pages: usize,
    versions: usize,
    listed: usize,
}

/// Each registry's own bytes, [`MOST_PAGE`], [`MOST_PAGES`],
/// [`MOST_VERSIONS`] and [`MOST_LISTED`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// The reader's own limits: each registry's own bytes of an answer, as
    /// [`Registry::most_answer`] says; pages of [`MOST_PAGE`]; at most
    /// [`MOST_PAGES`] of them read back; and [`MOST_VERSIONS`] of a
    /// package and [`MOST_LISTED`] of a namespace.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            answer: None,
            page: MOST_PAGE,
            pages: MOST_PAGES,
            versions: MOST_VERSIONS,
            listed: MOST_LISTED,
        }
    }

    /// The same limits, reading at most `bytes` of any answer.
    #[must_use]
    pub const fn answer(self, bytes: usize) -> Self {
        Self {
            answer: Some(bytes),
            ..self
        }
    }

    /// The same limits, asking for `items` on each page: at least one, and
    /// at most [`MOST_PAGE`].
    #[must_use]
    pub fn page(self, items: usize) -> Self {
        Self {
            page: items.clamp(1, MOST_PAGE),
            ..self
        }
    }

    /// The same limits, reading at most `pages` of versions back, and at
    /// least one.
    #[must_use]
    pub fn pages(self, pages: usize) -> Self {
        Self {
            pages: pages.max(1),
            ..self
        }
    }

    /// The same limits, reading at most `versions` of a package.
    #[must_use]
    pub const fn versions(self, versions: usize) -> Self {
        Self { versions, ..self }
    }

    /// The same limits, reading at most `packages` of a namespace.
    #[must_use]
    pub const fn listed(self, packages: usize) -> Self {
        Self {
            listed: packages,
            ..self
        }
    }

    /// The most bytes of any answer read, where it is set; each registry's
    /// own otherwise, which [`answer_on`](Self::answer_on) answers.
    #[must_use]
    pub const fn most_answer(self) -> Option<usize> {
        self.answer
    }

    /// The most bytes of `registry`'s answer read.
    #[must_use]
    pub const fn answer_on(self, registry: Registry) -> usize {
        match self.answer {
            Some(bytes) => bytes,
            None => registry.most_answer(),
        }
    }

    /// How many versions or packages a page asks for.
    #[must_use]
    pub const fn most_page(self) -> usize {
        self.page
    }

    /// The most pages of versions read back.
    #[must_use]
    pub const fn most_pages(self) -> usize {
        self.pages
    }

    /// The most versions of a package read.
    #[must_use]
    pub const fn most_versions(self) -> usize {
        self.versions
    }

    /// The most packages of a namespace read.
    #[must_use]
    pub const fn most_listed(self) -> usize {
        self.listed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_stay_within_what_a_registry_lists() {
        let limits = Limits::default();
        assert_eq!(limits, Limits::new());
        assert_eq!(limits.most_answer(), None);
        assert_eq!(limits.answer_on(Registry::Npm), MOST_PACKUMENT_BYTES);
        assert_eq!(limits.answer_on(Registry::Packagist), MOST_METADATA_BYTES);
        assert_eq!(limits.answer_on(Registry::PyPi), MOST_PROJECT_BYTES);
        assert_eq!(limits.answer_on(Registry::CratesIo), MOST_PAGE_BYTES);
        assert_eq!(limits.answer_on(Registry::DockerHub), MOST_PAGE_BYTES);
        assert_eq!(limits.most_page(), MOST_PAGE);
        assert_eq!(limits.most_pages(), MOST_PAGES);
        assert_eq!(limits.most_versions(), MOST_VERSIONS);
        assert_eq!(limits.most_listed(), MOST_LISTED);
        let set = limits.answer(9).page(500).pages(0).versions(3).listed(2);
        assert_eq!(set.most_answer(), Some(9));
        assert_eq!(set.answer_on(Registry::Npm), 9);
        assert_eq!(set.most_page(), MOST_PAGE);
        assert_eq!(set.most_pages(), 1);
        assert_eq!(set.most_versions(), 3);
        assert_eq!(set.most_listed(), 2);
        assert_eq!(limits.page(0).most_page(), 1);
        assert_eq!(limits.page(30).most_page(), 30);
        assert_eq!(limits.pages(7).most_pages(), 7);
    }
}
