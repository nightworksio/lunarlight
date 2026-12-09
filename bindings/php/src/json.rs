//! JSON values as PHP writes them when it decodes JSON into arrays: an
//! object is a map, in the order of its fields, and a list is a list. What
//! the bridge answers as JSON reaches PHP through here.

use ext_php_rs::exception::PhpException;
#[cfg(any(feature = "messageformat", feature = "redact", feature = "statement"))]
use ext_php_rs::{
    convert::IntoZval,
    types::{ZendHashTable, Zval},
};
use serde_json::Value;

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement"
))]
/// The JSON the bridge answered, read.
///
/// # Errors
///
/// An `Error` where it is not JSON, which the bridge never answers.
pub(crate) fn read(answer: &str) -> Result<Value, PhpException> {
    serde_json::from_str(answer).map_err(unreadable)
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement"
))]
/// That what the bridge answered cannot be read as JSON of the shape it
/// writes, which it never answers: an `Error`.
pub(crate) fn unreadable(error: serde_json::Error) -> PhpException {
    crate::failure::failed("the bridge's answer cannot be read", error)
}

#[cfg(feature = "messageformat")]
/// The JSON the bridge answered, as `json_decode($json, true)` reads it.
///
/// # Errors
///
/// As [`read`] and [`php`].
pub(crate) fn answer(answer: &str) -> Result<Zval, PhpException> {
    php(&read(answer)?)
}

#[cfg(any(feature = "messageformat", feature = "redact", feature = "statement"))]
/// `value` as `json_decode($json, true)` reads it.
///
/// # Errors
///
/// An `Error` for a number that is neither a whole number PHP holds nor a
/// float, and memory for the arrays.
pub(crate) fn php(value: &Value) -> Result<Zval, PhpException> {
    let mut answer = Zval::new();
    match value {
        Value::Null => answer.set_null(),
        Value::Bool(flag) => answer.set_bool(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => answer.set_long(whole),
            None => answer.set_double(number.as_f64().ok_or_else(|| {
                crate::failure::failed("a number cannot be given to PHP", number)
            })?),
        },
        Value::String(text) => answer.set_string(text, false)?,
        Value::Array(items) => {
            let mut list = ZendHashTable::new();
            for item in items {
                list.push(php(item)?)?;
            }
            return list.into_zval(false).map_err(PhpException::from);
        }
        Value::Object(fields) => {
            let mut map = ZendHashTable::new();
            for (name, field) in fields {
                // A name that is a whole number in decimal, such as `"0"`,
                // is that number's key, as `json_decode` makes it: PHP
                // looks up `$map["0"]` by the number, and would not find
                // a key that is the text.
                map.insert(name.as_str(), php(field)?)?;
            }
            return map.into_zval(false).map_err(PhpException::from);
        }
    }
    Ok(answer)
}
