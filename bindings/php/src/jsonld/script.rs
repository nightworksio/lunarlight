//! `Lunarlight\JsonLd\Script`, JSON written into a page so that no value of
//! it can end its element.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::json::{JsonError, Limits};
use crate::thrown::made_by_factories;

/// JSON written into a page. Its methods are static, and nothing makes
/// one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\Script")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Script;

#[php_impl]
impl Script {
    /// `json`, a JSON text, as the text of a script element: each `<`
    /// written as `\u003c` and each `&` as `\u0026`, which JSON reads back
    /// as themselves and which can only stand in a string, so that no value
    /// can end the element, open a comment in it or read as a reference,
    /// and a byte order mark before it left out. It is read
    /// first, within `limits`, or `json`'s own.
    ///
    /// # Errors
    ///
    /// `json`'s `JsonError` where the text is not one JSON value, or is
    /// past the limits: a text that is not JSON is not written as though it
    /// were. No trace shows `json`, which may say what a page tells no one
    /// else.
    #[php(sensitive(json))]
    pub fn text(json: &str, limits: Option<&Limits>) -> Result<String, PhpException> {
        let limits = Limits::or_own(limits);
        lunarlight_jsonld::script_text(json, limits).map_err(JsonError::thrown)
    }

    /// `json` as a whole `<script type="application/ld+json">` element, its
    /// text written by `text()`.
    ///
    /// # Errors
    ///
    /// A `JsonError`, as `text()` throws one. No trace shows `json`.
    #[php(sensitive(json))]
    pub fn element(json: &str, limits: Option<&Limits>) -> Result<String, PhpException> {
        let limits = Limits::or_own(limits);
        lunarlight_jsonld::script(json, limits).map_err(JsonError::thrown)
    }
}
