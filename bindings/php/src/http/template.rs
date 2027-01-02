//! `Lunarlight\Http\PathTemplate`: a path such as `/notes/{id}`, checked,
//! matched against a path with its parameters named, and filled with
//! values written as text, below a base they cannot climb out of.
//!
//! A template names parameters and holds none of their values, so it is
//! shown; a value may be a token, so what fills one is a
//! `SensitiveParameter`.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::template;

use super::{FillError, TemplateError, held, maybe_text_from, text_from, text_of};
use crate::refusal::Refusal as _;

/// A path template: segments after a `/`, each of text and parameters in
/// braces, no two side by side and none named twice. The last may be
/// `{+name}`, which takes the rest of a path.
#[php_class]
#[php(name = "Lunarlight\\Http\\PathTemplate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct PathTemplate(pub(crate) Option<lunarlight_http::PathTemplate>);

#[php_impl]
impl PathTemplate {
    /// The most bytes of a template.
    const MOST_BYTES: i64 = 2048;

    /// `text` as a template.
    ///
    /// # Errors
    ///
    /// A `TemplateError` naming what is wrong with it.
    #[php(sensitive(text))]
    pub fn __construct(text: &str) -> Result<Self, PhpException> {
        lunarlight_http::PathTemplate::new(text)
            .map(|read| Self(Some(read)))
            .map_err(TemplateError::thrown)
    }

    /// `value` as a segment writes it: each byte escaped but letters,
    /// digits and `-._~`, so a value is never read as anything but itself.
    #[php(sensitive(value))]
    pub fn encode_segment(value: &str) -> String {
        template::encode_segment(value)
    }

    /// Whether `value` can be a whole segment of a path: not empty, `.` or
    /// `..`.
    #[php(sensitive(value))]
    pub fn is_segment_value(value: &str) -> bool {
        template::is_segment_value(value)
    }

    /// The template, as it was written.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_template(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::PathTemplate::as_str)
    }

    /// The names of its parameters, in the order they appear.
    ///
    /// # Errors
    ///
    /// As `template`.
    #[php(getter)]
    pub fn get_parameters(&self) -> Result<Vec<String>, PhpException> {
        Ok(held(self.0.as_ref())?
            .parameters()
            .map(str::to_owned)
            .collect())
    }

    /// The name of the parameter that takes the rest of a path, where the
    /// template ends in one, `/files/{+path}`, or `null`.
    ///
    /// # Errors
    ///
    /// As `template`.
    #[php(getter)]
    pub fn get_rest(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), lunarlight_http::PathTemplate::rest)
    }

    /// Each parameter's value as `path` writes it, by its name, or `null`
    /// where the path is none of the template's.
    ///
    /// # Errors
    ///
    /// As `template`, and memory for the array.
    #[php(sensitive(path))]
    pub fn matches(&self, path: &str) -> Result<Option<ZBox<ZendHashTable>>, PhpException> {
        let Some(values) = held(self.0.as_ref())?.matches(path) else {
            return Ok(None);
        };
        let mut matched = ZendHashTable::new();
        for (name, value) in values {
            matched.insert(name, value)?;
        }
        Ok(Some(matched))
    }

    /// The path the template is with `values`, a value by each parameter's
    /// name, each written as `encodeSegment()` writes it, and the rest of a
    /// path so between its `/`s.
    ///
    /// # Errors
    ///
    /// A `FillError` of `missing`, `unknown`, `empty` or `dot`, naming the
    /// parameter and never its value, and a `TypeError` where a value is no
    /// text.
    #[php(sensitive(values))]
    pub fn fill(&self, values: &ZendHashTable) -> Result<String, PhpException> {
        held(self.0.as_ref())?
            .fill(given(values)?)
            .map_err(FillError::thrown)
    }

    /// As `fill()`, the path put below `base`, a URL with no query and no
    /// fragment.
    ///
    /// # Errors
    ///
    /// As `fill()`, and a `FillError` of `base` where the base holds a
    /// query or a fragment.
    #[php(sensitive(base, values))]
    pub fn under(&self, base: &str, values: &ZendHashTable) -> Result<String, PhpException> {
        held(self.0.as_ref())?
            .under(base, given(values)?)
            .map_err(FillError::thrown)
    }
}

/// Each name and value of `values`, which PHP handed over by name.
///
/// # Errors
///
/// A `TypeError` where a value is no text.
fn given(values: &ZendHashTable) -> Result<Vec<(String, String)>, PhpException> {
    values
        .iter()
        .map(|(name, value)| Ok((name.to_string(), text_of(value)?)))
        .collect()
}
