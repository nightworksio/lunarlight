//! `Lunarlight\JsonLd\Options`: the limits a page is read within, and
//! the vocabularies whose full IRIs name a type by its name.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::Limits;
use crate::failure;

/// How a page is read: the `Limits` it is read within, and the
/// vocabularies whose full IRIs name a type by its name. Each method that
/// sets one answers new options.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Options(pub(super) lunarlight_jsonld::Options);

#[php_impl]
impl Options {
    /// The crate's own options: its own limits, and schema.org's
    /// vocabulary at both of its addresses.
    pub fn __construct() -> Self {
        Self(lunarlight_jsonld::Options::new())
    }

    /// The same options, reading a page within `limits`.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self(self.0.clone().limits(limits.0))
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
    pub fn vocabularies(&self, iris: &ZendHashTable) -> Result<Self, PhpException> {
        let iris: Option<Vec<String>> = iris
            .values()
            .map(|iri| iri.str().map(str::to_owned))
            .collect();
        let iris = iris.ok_or_else(|| failure::type_error("a list of strings was expected"))?;
        Ok(Self(self.0.clone().vocabularies(iris)))
    }

    /// The limits a page is read within.
    pub fn read_within(&self) -> Limits {
        Limits(self.0.read_within())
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
