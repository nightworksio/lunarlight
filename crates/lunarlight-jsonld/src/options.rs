//! How deep a page is read, how far its data is walked, and which
//! vocabularies name a type by a full IRI.

use lunarlight_json::Limits;

/// How deep the elements of a page are read by default: 512. A page built
/// by a tool nests a few dozen elements, and one whose tags a template left
/// open a few hundred; reading costs time in the text times this, so a
/// page nested deeper on purpose stops there.
pub const HTML_DEPTH: usize = 512;

/// How many members deep a node is taken by default: 6. A page names the
/// thing it is about at the top of a block or of its `@graph`, and the
/// parts of that thing a step or two below it, as a recipe under a web
/// page's `mainEntity` and its rating under the recipe; past a few steps
/// an object is a detail of a detail.
pub const DEPTH: usize = 6;

/// The vocabularies a type is named in by a full IRI by default:
/// schema.org's, which the data a page holds for search engines is written
/// in, at both of the addresses its own documents give it.
pub const VOCABULARIES: &[&str] = &["https://schema.org/", "http://schema.org/"];

/// How a page is read: how deep its elements, how far into each block a
/// node is taken, the limits each block's JSON is read within, and the
/// vocabularies whose full IRIs name a type by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    html_depth: usize,
    depth: usize,
    json: Limits,
    vocabularies: Vec<String>,
}

impl Options {
    /// [`HTML_DEPTH`], [`DEPTH`], `json`'s own limits, a megabyte and 128
    /// deep for each block, and [`VOCABULARIES`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            html_depth: HTML_DEPTH,
            depth: DEPTH,
            json: Limits::new(),
            vocabularies: VOCABULARIES.iter().map(|&iri| iri.to_owned()).collect(),
        }
    }

    /// The elements of the page are read at most `depth` deep. A page
    /// nested deeper stops being read at the element past it, and keeps
    /// every block before it.
    #[must_use]
    pub fn html_depth(self, depth: usize) -> Self {
        Self {
            html_depth: depth,
            ..self
        }
    }

    /// A node is taken at most `depth` members below a block's own value:
    /// 0 takes only what a block states at its top, its arrays and its
    /// `@graph` flattened.
    #[must_use]
    pub fn depth(self, depth: usize) -> Self {
        Self { depth, ..self }
    }

    /// Each block is read as JSON within `limits`, and one past them is
    /// skipped.
    #[must_use]
    pub fn json(self, limits: Limits) -> Self {
        Self {
            json: limits,
            ..self
        }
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

    /// How deep the elements of a page are read.
    #[must_use]
    pub const fn most_html_depth(&self) -> usize {
        self.html_depth
    }

    /// How many members below a block's own value a node is taken.
    #[must_use]
    pub const fn most_depth(&self) -> usize {
        self.depth
    }

    /// The limits each block's JSON is read within.
    #[must_use]
    pub const fn json_limits(&self) -> Limits {
        self.json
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
