//! `Lunarlight\JsonLd\Script`, JSON written into a page so that no value of
//! it can end its element, and `JsonError`, why a text is not written.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::Options;
use crate::entries::runtime_exception;
use crate::php::whole;
use crate::thrown::{Made, made_by_factories};

/// Why a text is not JSON that is written into a script: `json`'s refusal
/// of it, by its kind and its place. It holds nothing of the text. Only
/// the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\JsonLd\\JsonError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct JsonError {
    kind: &'static str,
    at: usize,
    line: usize,
}

#[php_impl]
impl JsonError {
    /// Where it is, in bytes from the start of the text.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The line of the text `$at` is on, counted from 1. It is no `$line`,
    /// which an exception holds for the line of PHP it was made on.
    #[php(getter)]
    pub fn get_json_line(&self) -> i64 {
        whole(self.line)
    }

    /// What is wrong, by the name `json`'s reader gives it in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl JsonError {
    /// The crate's refusal, to be thrown.
    fn thrown(error: &lunarlight_json::Error) -> PhpException {
        let fields = Self {
            kind: error.kind(),
            at: error.at(),
            line: error.line(),
        };
        Made::new(fields, error.to_string()).thrown()
    }
}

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
    /// written as `\u003c`, which JSON reads back as `<` and which can only
    /// stand in a string, so that no value can end the element or open a
    /// comment in it, and a byte order mark before it left out. It is read
    /// first, within the JSON limits of `options`, or the crate's own.
    ///
    /// # Errors
    ///
    /// A `JsonError` where the text is not one JSON value, or is past the
    /// limits: a text that is not JSON is not written as though it were.
    /// No trace shows `json`, which may say what a page tells no one else.
    #[php(sensitive(json))]
    pub fn text(json: &str, options: Option<&Options>) -> PhpResult<String> {
        let limits = Options::or_own(options).json_limits();
        lunarlight_jsonld::script_text(json, limits).map_err(|error| JsonError::thrown(&error))
    }

    /// `json` as a whole `<script type="application/ld+json">` element, its
    /// text written by `text()`.
    ///
    /// # Errors
    ///
    /// A `JsonError`, as `text()` throws one. No trace shows `json`.
    #[php(sensitive(json))]
    pub fn element(json: &str, options: Option<&Options>) -> PhpResult<String> {
        let limits = Options::or_own(options).json_limits();
        lunarlight_jsonld::script(json, limits).map_err(|error| JsonError::thrown(&error))
    }
}
