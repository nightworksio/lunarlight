//! What PHP's strings are to the engines, and back; its integers are
//! `number`'s.
//!
//! A string is taken one of two ways, by what the engine does with it. A
//! text an engine parses, an address, a size, a length of time or an
//! identifier, is a `&str`, and one that is no UTF-8 is a `TypeError`
//! before the engine reads it, as no such text is any of them. A text an
//! engine carries, redacts, scans or writes into something else is its
//! bytes, as PHP's strings are, read as UTF-8 with U+FFFD for each piece
//! that is none where the engine reads text.

#[cfg(any(feature = "secret", feature = "webpush"))]
use std::borrow::Cow;

#[cfg(any(feature = "http", feature = "redact"))]
use ext_php_rs::binary::Binary;
#[cfg(any(feature = "secret", feature = "webpush"))]
use ext_php_rs::binary_slice::BinarySlice;
#[cfg(any(feature = "http", feature = "redact"))]
use ext_php_rs::convert::IntoZval;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "http",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::exception::PhpException;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "http",
    feature = "ical",
    feature = "named",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use ext_php_rs::types::Zval;

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
use crate::failure;

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "named",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// The bytes of `value`, which is a string: PHP's strings are bytes, and
/// need not be UTF-8.
pub(crate) fn bytes(value: &Zval) -> Option<&[u8]> {
    value.zend_str().map(ext_php_rs::types::ZendStr::as_bytes)
}

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// `value` as PHP's `(string)` writes it, by PHP's own conversion, so that
/// what it accepts and what it refuses are PHP's.
///
/// # Errors
///
/// Whatever PHP throws for a value that has no text.
pub(crate) fn text(value: &Zval) -> Result<Vec<u8>, PhpException> {
    if let Some(bytes) = bytes(value) {
        return Ok(bytes.to_vec());
    }
    let written = failure::call("strval", vec![value])?;
    // `strval` answers a string or throws.
    let text = bytes(&written).map(<[u8]>::to_vec);
    text.ok_or("the value has no text")
        .map_err(failure::type_error)
}

#[cfg(any(feature = "http", feature = "redact"))]
/// `bytes` as a PHP string.
///
/// # Errors
///
/// None in practice: memory for the string.
pub(crate) fn string(bytes: Vec<u8>) -> Result<Zval, PhpException> {
    Binary::from(bytes)
        .into_zval(false)
        .map_err(PhpException::from)
}

#[cfg(feature = "webhook")]
/// The value of the backed enum case `value`, or `value` itself where it is
/// the text of one: a class takes the case, or the name the case has in
/// every language.
///
/// # Errors
///
/// A `TypeError` where `value` is neither a case of `class` nor text.
pub(crate) fn backed(value: &Zval, class: &str) -> Result<String, PhpException> {
    if let Some(text) = value.str() {
        return Ok(text.to_owned());
    }
    value
        .object()
        .filter(|object| object.get_class_name().is_ok_and(|name| name == class))
        // Read from its table: a case's `value` is read-only, and reading it
        // as a property asks for it in a way that could change it.
        .and_then(|object| {
            object
                .get_properties()
                .ok()?
                .get("value")?
                .str()
                .map(str::to_owned)
        })
        .ok_or_else(|| failure::type_error(format!("a case of {class} or its value was expected")))
}

/// `bytes` as text, each piece that is not UTF-8 replaced by U+FFFD: a text
/// PHP hands over as bytes, borrowed as it is where it is UTF-8, as a
/// component only reads it, and refused by the component as any text it
/// refuses where it is not.
#[cfg(any(feature = "secret", feature = "webpush"))]
pub(crate) fn lossy(bytes: BinarySlice<'_, u8>) -> Cow<'_, str> {
    String::from_utf8_lossy(bytes.into())
}
