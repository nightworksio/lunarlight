//! What a page is read within, and which vocabularies name a type by a
//! full IRI.

use crate::limits::Limits;

/// The vocabularies a type is named in by a full IRI by default:
/// schema.org's, which the data a page holds for search engines is written
/// in, at both of the addresses its own documents give it.
pub const VOCABULARIES: &[&str] = &["https://schema.org/", "http://schema.org/"];

/// How a page is read: the [`Limits`] it is read within, and the
/// vocabularies whose full IRIs name a type by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    limits: Limits,
    vocabularies: Vec<String>,
}

impl Options {
    /// The crate's own [`Limits`] and [`VOCABULARIES`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            limits: Limits::new(),
            vocabularies: VOCABULARIES.iter().map(|&iri| iri.to_owned()).collect(),
        }
    }

    /// With `limits` in place of the crate's own.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// A type named by an IRI that one of `iris` begins, followed by a
    /// name, is that name: with `https://schema.org/`,
    /// `https://schema.org/Recipe` is `Recipe`. They are tried in order,
    /// and none at all leaves every IRI as it is written.
    #[must_use]
    pub fn vocabularies<I, S>(self, iris: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            vocabularies: iris.into_iter().map(Into::into).collect(),
            ..self
        }
    }

    /// The limits a page is read within.
    #[must_use]
    pub const fn read_within(&self) -> Limits {
        self.limits
    }

    /// The vocabularies whose IRIs name a type by its name, in the order
    /// they are tried.
    #[must_use]
    pub fn vocabulary_iris(&self) -> &[String] {
        &self.vocabularies
    }

    /// The name a type written `written` stands for: what follows the first
    /// vocabulary that begins it, where something does, and otherwise
    /// itself. [`Node::types`](crate::Node::types) names each type so, and
    /// [`Node::is`](crate::Node::is) the name it is asked, so a caller that
    /// keeps a node's types matches a name as they do.
    #[must_use]
    pub fn term<'w>(&self, written: &'w str) -> &'w str {
        self.vocabularies
            .iter()
            .find_map(|iri| {
                written
                    .strip_prefix(iri.as_str())
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or(written)
    }
}

/// [`Options::new`].
impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
