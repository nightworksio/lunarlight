//! `Lunarlight\JsonLd\Limits`: how much of a page is read, how deep, how
//! far its data is walked, and the limits each block's JSON is read
//! within.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::json::Limits as JsonLimits;
use crate::number::{limit, whole};

/// How much of a page is read, how deep its elements are read, how far
/// into each block a node is taken, and the limits each block's JSON is
/// read within.
///
/// A page is a stranger's text, and reading its HTML costs time in its
/// bytes times the depth of its elements: both are bounded, and a page past
/// its bytes is not read at all. Every count of bytes is of the bytes the
/// page was fetched as.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Limits(pub(super) lunarlight_jsonld::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a page that are read, unless the limits say
    /// otherwise: 10 MiB, past the largest page a site serves.
    const PAGE_BYTES: i64 = 10_485_760;

    /// How deep the elements of a page are read, unless the limits say
    /// otherwise: a page built by a tool nests a few dozen, and one whose
    /// tags a template left open a few hundred.
    const HTML_DEPTH: i64 = 512;

    /// How many members below a block's own value a node is taken, unless
    /// the limits say otherwise: past a few steps an object is a detail of
    /// a detail.
    const DEPTH: i64 = 6;

    /// The crate's own limits: each its constant, and `json`'s own limits,
    /// a mebibyte and 128 deep, for each block.
    pub fn __construct() -> Self {
        Self(lunarlight_jsonld::Limits::new())
    }

    /// The same limits, reading no page of more than `bytes` bytes: one is
    /// not read, has no blocks, and stops with `too_large` at the byte past
    /// the bound.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn page_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.page_bytes(limit(bytes)?)))
    }

    /// The same limits, reading the elements of a page at most `depth`
    /// deep. A page nested deeper stops being read at the element past it,
    /// and keeps every block before it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn html_depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.html_depth(limit(depth)?)))
    }

    /// The same limits, taking a node at most `depth` members below its
    /// block's own value: 0 takes what a block states at its top, its
    /// arrays and its `@graph` flattened.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The same limits, reading each block's JSON within `limits`, its
    /// bytes and its depth. A block past them is skipped.
    pub fn json(&self, limits: &JsonLimits) -> Self {
        Self(self.0.json(limits.0))
    }

    /// The most bytes of a page that are read.
    pub fn most_page_bytes(&self) -> i64 {
        whole(self.0.most_page_bytes())
    }

    /// How deep the elements of a page are read.
    pub fn most_html_depth(&self) -> i64 {
        whole(self.0.most_html_depth())
    }

    /// How many members below a block's own value a node is taken.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }

    /// The limits each block's JSON is read within.
    pub fn json_limits(&self) -> JsonLimits {
        JsonLimits(self.0.json_limits())
    }
}
