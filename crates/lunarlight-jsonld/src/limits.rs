//! How much of a page is read, how deep, and how far its data is walked.

/// How many bytes of a page are read by default: 10 MiB. The HTML of a page
/// a site serves is tens or hundreds of kilobytes, and that of the largest,
/// a long article or a shop's listing with its data inline, a few
/// megabytes; a page past this one is not read at all, since reading costs
/// time in its bytes times the depth of its elements.
pub const PAGE_BYTES: usize = 10 * 1024 * 1024;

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

/// How much of a page is read, how deep its elements are read, how far
/// into each block a node is taken, and the limits each block's JSON is
/// read within.
///
/// A page is a stranger's text, and the reader of its HTML scans back over
/// the elements that are open, so a page costs time in its bytes times the
/// depth of its elements: both are bounded, and a page past its bytes is
/// not read at all. The JSON of a block is held to `json`'s own limits, and
/// the walk of it to a depth of members.
///
/// ```
/// use lunarlight_jsonld::Limits;
///
/// let limits = Limits::new().page_bytes(1 << 20).depth(2);
/// assert_eq!(limits.most_page_bytes(), 1 << 20);
/// assert_eq!(limits.most_html_depth(), lunarlight_jsonld::HTML_DEPTH);
/// assert_eq!(limits.most_depth(), 2);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    page_bytes: usize,
    html_depth: usize,
    depth: usize,
    json: lunarlight_json::Limits,
}

impl Limits {
    /// [`PAGE_BYTES`], [`HTML_DEPTH`], [`DEPTH`], and `json`'s own limits,
    /// a megabyte and 128 deep, for each block.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            page_bytes: PAGE_BYTES,
            html_depth: HTML_DEPTH,
            depth: DEPTH,
            json: lunarlight_json::Limits::new(),
        }
    }

    /// A page of more than `page_bytes` bytes is not read: it has no
    /// blocks, and stops with `too_large` at the byte past the bound.
    #[must_use]
    pub const fn page_bytes(self, page_bytes: usize) -> Self {
        Self { page_bytes, ..self }
    }

    /// The elements of the page are read at most `html_depth` deep. A page
    /// nested deeper stops being read at the element past it, and keeps
    /// every block before it.
    #[must_use]
    pub const fn html_depth(self, html_depth: usize) -> Self {
        Self { html_depth, ..self }
    }

    /// A node is taken at most `depth` members below a block's own value:
    /// 0 takes only what a block states at its top, its arrays and its
    /// `@graph` flattened.
    #[must_use]
    pub const fn depth(self, depth: usize) -> Self {
        Self { depth, ..self }
    }

    /// Each block is read as JSON within `limits`, its bytes and its depth,
    /// and one past them is skipped.
    #[must_use]
    pub const fn json(self, limits: lunarlight_json::Limits) -> Self {
        Self {
            json: limits,
            ..self
        }
    }

    /// The most bytes of a page that are read.
    #[must_use]
    pub const fn most_page_bytes(self) -> usize {
        self.page_bytes
    }

    /// How deep the elements of a page are read.
    #[must_use]
    pub const fn most_html_depth(self) -> usize {
        self.html_depth
    }

    /// How many members below a block's own value a node is taken.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }

    /// The limits each block's JSON is read within.
    #[must_use]
    pub const fn json_limits(self) -> lunarlight_json::Limits {
        self.json
    }
}

/// [`Limits::new`].
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
