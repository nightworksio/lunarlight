//! How a Mastodon status is posted, as the caller says it.

use super::{MASTODON_LANGUAGES, Statuses, Visibility};
use crate::error::{Error, Kind};
use crate::vendor::Vendor;

impl Statuses {
    /// Public statuses in no language named, behind no warning, on a server
    /// that counts a web address as [`MASTODON_URL_LENGTH`](crate::MASTODON_URL_LENGTH).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            visibility: Visibility::Public,
            language: None,
            warning: None,
            url_length: crate::vendor::MASTODON_URL_LENGTH,
        }
    }

    /// The same, seen by those `visibility` says.
    #[must_use]
    pub fn visibility(self, visibility: Visibility) -> Self {
        Self { visibility, ..self }
    }

    /// The same, in the language `code` names.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLanguage`] where `code` is not one of
    /// [`MASTODON_LANGUAGES`], as it is written there: a server puts another
    /// language on a status whose code it does not know, and says nothing.
    pub fn language(self, code: &str) -> Result<Self, Error> {
        if !MASTODON_LANGUAGES.contains(&code) {
            return Err(Error::of(Kind::BadLanguage, Vendor::Mastodon));
        }
        Ok(Self {
            language: Some(code.to_owned()),
            ..self
        })
    }

    /// The same, each status shown behind the content warning `warning`,
    /// which Mastodon counts with the status. A warning of nothing but
    /// white space is none.
    #[must_use]
    pub fn warning(self, warning: &str) -> Self {
        let warning = warning.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            warning: (!warning.is_empty()).then_some(warning),
            ..self
        }
    }

    /// The same, each status shown behind `warning` as it is written, its
    /// white space untouched: for a caller whose warnings are written
    /// already. One of no character is none.
    #[must_use]
    pub fn warning_written(self, warning: &str) -> Self {
        Self {
            warning: (!warning.is_empty()).then(|| warning.to_owned()),
            ..self
        }
    }

    /// The same, on a server that counts a web address as `characters`,
    /// its `characters_reserved_per_url`.
    #[must_use]
    pub fn counting_urls_as(self, characters: usize) -> Self {
        Self {
            url_length: characters,
            ..self
        }
    }

    /// Who sees each status.
    #[must_use]
    pub const fn seen_by(&self) -> Visibility {
        self.visibility
    }

    /// The language each status is in, where one is named.
    #[must_use]
    pub fn language_code(&self) -> Option<&str> {
        self.language.as_deref()
    }

    /// The warning each status is shown behind, where there is one.
    #[must_use]
    pub fn content_warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    /// What the server counts a web address as.
    #[must_use]
    pub const fn url_length(&self) -> usize {
        self.url_length
    }
}

impl Default for Statuses {
    fn default() -> Self {
        Self::new()
    }
}
