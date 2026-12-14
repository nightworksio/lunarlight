//! What PHP values are to the engines, and back.

#[cfg(feature = "redact")]
use ext_php_rs::binary::Binary;
#[cfg(feature = "redact")]
use ext_php_rs::convert::IntoZval;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "redact",
    feature = "webhook"
))]
use ext_php_rs::exception::PhpException;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "named",
    feature = "redact",
    feature = "webhook"
))]
use ext_php_rs::types::Zval;

#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "clock",
    feature = "crawl",
    feature = "glob",
    feature = "json",
    feature = "jsonld",
    feature = "named",
    feature = "redact",
    feature = "secret",
    feature = "units",
    feature = "webhook"
))]
use crate::failure;

#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "named",
    feature = "redact",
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
    feature = "redact",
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
    // Made before it is known to be needed, as `strval` answers a string
    // or throws, and a closure for it would be code no call runs.
    let none = failure::type_error("the value has no text");
    bytes(&written).map(<[u8]>::to_vec).ok_or(none)
}

#[cfg(feature = "redact")]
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

#[cfg(any(
    feature = "cbor",
    feature = "crawl",
    feature = "glob",
    feature = "json",
    feature = "jsonld",
    feature = "named"
))]
/// `count` as PHP's integer. A count of what PHP holds, a string's bytes or
/// a bound PHP set, is never past what one holds; past it, it is the most
/// one holds.
pub(crate) fn whole(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

#[cfg(any(
    feature = "cbor",
    feature = "crawl",
    feature = "glob",
    feature = "json",
    feature = "jsonld",
    feature = "named",
    feature = "secret",
    feature = "units"
))]
/// `given`, a count of `what` PHP set, such as a limit on what is read, as
/// the count it is.
///
/// # Errors
///
/// A `ValueError` that names `what` where it is below zero, which no count
/// is. It is made before it is known to be needed, as a closure for it
/// would be code no count PHP sets well runs.
pub(crate) fn count<T: TryFrom<i64>>(
    given: i64,
    what: &str,
) -> ext_php_rs::exception::PhpResult<T> {
    let below = failure::value_error(format!("{what} is a count from 0, not {given}"));
    T::try_from(given).or(Err(below))
}
