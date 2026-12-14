//! `Lunarlight\JsonLd\Options`: how deep a page is read, how far its data
//! is walked, the limits each block's JSON is read within, and the
//! vocabularies whose full IRIs name a type by its name.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use crate::failure;
use crate::php::{count, whole};

/// How a page is read: how deep its elements, how far into each block a
/// node is taken, the limits each block's JSON is read within, and the
/// vocabularies whose full IRIs name a type by its name. Each method that
/// sets one answers new options.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Options(pub(super) lunarlight_jsonld::Options);

#[php_impl]
impl Options {
    /// How deep the elements of a page are read, unless the options say
    /// otherwise: a page built by a tool nests a few dozen, and one whose
    /// tags a template left open a few hundred.
    const HTML_DEPTH: i64 = 512;

    /// How many members below a block's own value a node is taken, unless
    /// the options say otherwise: past a few steps an object is a detail of
    /// a detail.
    const DEPTH: i64 = 6;

    /// The crate's own options: each depth its constant, `json`'s limits,
    /// a mebibyte and 128 deep for each block, and schema.org's
    /// vocabulary at both of its addresses.
    pub fn __construct() -> Self {
        Self(lunarlight_jsonld::Options::new())
    }

    /// The same options, reading the elements of a page at most `depth`
    /// deep. A page nested deeper stops being read at the element past it,
    /// and keeps every block before it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn html_depth(&self, depth: i64) -> PhpResult<Self> {
        Ok(Self(self.0.clone().html_depth(count(depth, "a limit")?)))
    }

    /// The same options, taking a node at most `depth` members below its
    /// block's own value: 0 takes what a block states at its top, its
    /// arrays and its `@graph` flattened.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> PhpResult<Self> {
        Ok(Self(self.0.clone().depth(count(depth, "a limit")?)))
    }

    /// The same options, reading each block's JSON, and the JSON a script
    /// is written from, within `bytes` bytes and `depth` arrays and
    /// objects open at once. A block past them is skipped.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below 0.
    pub fn json(&self, bytes: i64, depth: i64) -> PhpResult<Self> {
        let limits = lunarlight_jsonld::Limits::new()
            .bytes(count(bytes, "a limit")?)
            .depth(count(depth, "a limit")?);
        Ok(Self(self.0.clone().json(limits)))
    }

    /// The same options, naming a type written as an IRI that one of
    /// `iris` begins, followed by a name, by that name: with
    /// `https://schema.org/`, `https://schema.org/Recipe` is `Recipe`. They
    /// are tried in order, and none at all leaves every IRI as it is
    /// written.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of `iris` is not a string.
    pub fn vocabularies(&self, iris: &ZendHashTable) -> PhpResult<Self> {
        let iris: Option<Vec<String>> = iris
            .values()
            .map(|iri| iri.str().map(str::to_owned))
            .collect();
        let iris = iris.ok_or_else(|| failure::type_error("a list of strings was expected"))?;
        Ok(Self(self.0.clone().vocabularies(iris)))
    }

    /// How deep the elements of a page are read.
    pub fn most_html_depth(&self) -> i64 {
        whole(self.0.most_html_depth())
    }

    /// How many members below a block's own value a node is taken.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }

    /// The most bytes of a block's JSON that are read.
    pub fn most_json_bytes(&self) -> i64 {
        whole(self.0.json_limits().most_bytes())
    }

    /// The most arrays and objects of a block's JSON open at once.
    pub fn most_json_depth(&self) -> i64 {
        whole(self.0.json_limits().most_depth())
    }

    /// The vocabularies whose IRIs name a type by its name, in the order
    /// they are tried.
    pub fn vocabulary_iris(&self) -> Vec<String> {
        self.0.vocabulary_iris().to_vec()
    }

    /// The name a type written `written` stands for: what follows the first
    /// vocabulary that begins it, where something does, and otherwise
    /// itself, as a node names its types.
    pub fn term(&self, written: &str) -> String {
        self.0.term(written).to_owned()
    }
}

impl Options {
    /// The options PHP handed over, or the crate's own where it handed none.
    pub(super) fn or_own(options: Option<&Self>) -> lunarlight_jsonld::Options {
        options.map_or_else(lunarlight_jsonld::Options::new, |options| options.0.clone())
    }
}
