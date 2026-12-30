//! The versions of `OpenAPI` a contract is written in.

/// A version of `OpenAPI` a document is written in, by
/// [`Contract::openapi_in`](crate::Contract::openapi_in).
///
/// A version's third number is the text of its specification alone, which
/// no reader is to tell apart, so each is written as one that is published.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Version {
    /// `OpenAPI` 3.1, which a contract is written in unless it is asked
    /// for another: what most tools read.
    V3_1,
    /// `OpenAPI` 3.2, which says of a stream what each of its events is, in
    /// `itemSchema`.
    V3_2,
}

impl Version {
    /// Every version, the oldest first.
    pub const ALL: [Self; 2] = [Self::V3_1, Self::V3_2];

    /// The version as a document names it in `openapi`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V3_1 => "3.1.1",
            Self::V3_2 => "3.2.1",
        }
    }

    /// The version a document that names `written` is of, where it is one
    /// of these.
    pub(crate) fn read(written: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|version| written.starts_with(version.prefix()))
    }

    /// What each document of the version names it by first.
    const fn prefix(self) -> &'static str {
        match self {
            Self::V3_1 => "3.1.",
            Self::V3_2 => "3.2.",
        }
    }
}

#[cfg(test)]
mod tests;
