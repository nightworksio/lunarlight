//! `Lunarlight\Http\MediaType`, a `Content-Type` read as RFC 9110 writes
//! one, and `MediaReading`, how strictly.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::media;

use super::refusal::kinds;
use super::{held, listed, maybe_text_from, text_from};
use crate::thrown::made_by_factories;

kinds!(
    /// How a media type is read.
    MediaReading = "Lunarlight\\Http\\MediaReading", default Strict, into media::MediaReading, [
        /// As RFC 9110 writes one.
        Strict = "Strict": "strict",
        /// Also taking a parameter with no value, or an unquoted value no
        /// token holds, as some servers write them.
        Lenient = "Lenient": "lenient",
    ]
);

/// A media type: its type and subtype in lower case, its structured syntax
/// suffix, and its parameters, each name in lower case and its value as
/// written. It carries no credential, so it is shown. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\MediaType")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct MediaType(pub(crate) Option<lunarlight_http::MediaType>);

#[php_impl]
impl MediaType {
    /// JSON.
    const JSON: &str = media::JSON;
    /// A problem's document of RFC 9457.
    const PROBLEM: &str = media::PROBLEM;
    /// A form's fields.
    const FORM: &str = media::FORM;
    /// Bytes, of no other type.
    const OCTET_STREAM: &str = media::OCTET_STREAM;
    /// XML.
    const XML: &str = media::XML;
    /// Plain text.
    const TEXT: &str = media::TEXT;
    /// HTML.
    const HTML: &str = media::HTML;
    /// The most bytes of a field that is read.
    const MOST_BYTES: i64 = 1024;
    /// The most bytes of a type or a subtype (RFC 6838, section 4.2).
    const MOST_NAME_BYTES: i64 = 127;
    /// The most parameters read on one media type.
    const MOST_PARAMETERS: i64 = 16;

    /// `text` read strictly as a media type, or `null` where it is none.
    #[php(sensitive(text))]
    pub fn parse(text: &str) -> Option<Self> {
        lunarlight_http::MediaType::parse(text).map(|read| Self(Some(read)))
    }

    /// `text` read as a media type as `reading` says, or `null` where it is
    /// none.
    #[php(sensitive(text))]
    pub fn read(text: &str, reading: MediaReading) -> Option<Self> {
        lunarlight_http::MediaType::read(text, reading.read()).map(|read| Self(Some(read)))
    }

    /// Its type and subtype, in lower case: `application/json`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_essence(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::MediaType::essence)
    }

    /// Its type, in lower case: `application`.
    ///
    /// # Errors
    ///
    /// As `essence`.
    #[php(getter)]
    pub fn get_type(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::MediaType::kind)
    }

    /// Its subtype, in lower case: `problem+json`.
    ///
    /// # Errors
    ///
    /// As `essence`.
    #[php(getter)]
    pub fn get_subtype(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::MediaType::subtype)
    }

    /// Its structured syntax suffix, `json` of `problem+json`, or `null`.
    ///
    /// # Errors
    ///
    /// As `essence`.
    #[php(getter)]
    pub fn get_suffix(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), lunarlight_http::MediaType::suffix)
    }

    /// Each parameter, its name in lower case and its value as written,
    /// in order.
    ///
    /// # Errors
    ///
    /// As `essence`, and memory for the list.
    #[php(getter)]
    pub fn get_parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(held(self.0.as_ref())?.parameters().cloned())
    }

    /// It as a `Content-Type` writes it.
    ///
    /// # Errors
    ///
    /// As `essence`.
    #[php(getter)]
    pub fn get_written(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.to_string())
    }

    /// Whether it is JSON, by name or by its `+json` suffix.
    ///
    /// # Errors
    ///
    /// As `essence`.
    pub fn is_json(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_json())
    }

    /// Whether it is XML, by name or by its `+xml` suffix.
    ///
    /// # Errors
    ///
    /// As `essence`.
    pub fn is_xml(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_xml())
    }

    /// The value of the parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `essence`.
    pub fn parameter(&self, name: &str) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.parameter(name).map(str::to_owned))
    }
}
