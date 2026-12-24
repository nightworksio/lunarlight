//! JSON values as PHP writes them when it decodes JSON into arrays: an
//! object is a map, in the order of its fields, and a list is a list. What
//! the bridge answers as JSON reaches PHP through here, as do the claims a
//! token makes of itself, and every secret a request names is lent to the
//! bridge through here, beside the request.

#[cfg(any(feature = "trace", feature = "webhook"))]
use std::borrow::Cow;
#[cfg(any(feature = "trace", feature = "webhook"))]
use std::ops::Deref;

use ext_php_rs::exception::PhpException;
#[cfg(any(
    feature = "crypto",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement"
))]
use ext_php_rs::{
    convert::IntoZval,
    types::{ZendHashTable, Zval},
};
#[cfg(any(feature = "trace", feature = "webhook"))]
use lunarlight_bridge::secret::Secret;
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::failure;

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "statement",
    feature = "webhook"
))]
/// The JSON the bridge answered, read.
///
/// # Errors
///
/// An `Error` where it is not JSON, which the bridge never answers.
pub(crate) fn read(answer: &str) -> Result<Value, PhpException> {
    typed(answer)
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// The JSON the bridge answered, or that it checked, read as the shape it
/// writes.
///
/// # Errors
///
/// An `Error` where it is not JSON of that shape, which the bridge never
/// answers.
pub(crate) fn typed<T: DeserializeOwned>(answer: impl AsRef<[u8]>) -> Result<T, PhpException> {
    // Made before it is known to be needed, as the bridge answers the
    // shapes it writes, and a closure for it would be code no answer runs.
    let unread = failure::failed(UNREAD, "it is not JSON of the shape the bridge writes");
    serde_json::from_slice(answer.as_ref()).or(Err(unread))
}

#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
/// What an answer of the bridge that cannot be read is refused with.
const UNREAD: &str = "the bridge's answer cannot be read";

#[cfg(any(feature = "locale", feature = "messageformat"))]
/// The JSON the bridge answered, as `json_decode($json, true)` reads it.
///
/// # Errors
///
/// As [`read`] and [`php`].
pub(crate) fn answer(answer: &str) -> Result<Zval, PhpException> {
    php(&read(answer)?)
}

#[cfg(any(
    feature = "crypto",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement"
))]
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
        Value::Number(number) => {
            // A number that is no whole number PHP holds is a float to
            // serde_json, which reads none of arbitrary precision here. So
            // the refusal is made before it is known to be needed, as a
            // closure for it would be code no number runs.
            if let Some(whole) = number.as_i64() {
                answer.set_long(whole);
            } else {
                let unheld = failure::failed("a number cannot be given to PHP", number);
                answer.set_double(number.as_f64().ok_or(unheld)?);
            }
        }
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

#[cfg(any(feature = "trace", feature = "webhook"))]
/// The secrets a request names by their places, the first being 0, in the
/// order it names them: each a handle the extension holds, lent, or one
/// made for the call from what PHP handed it. The bridge is handed them
/// beside the request, so no credential is written into its JSON, and a
/// held one is lent and never copied.
#[derive(Default)]
pub(crate) struct Lent<'a>(Vec<Cow<'a, Secret>>);

#[cfg(any(feature = "trace", feature = "webhook"))]
impl<'a> Lent<'a> {
    /// The place of `secret`, a handle the extension holds. Only webhook's
    /// classes hold one.
    #[cfg(feature = "webhook")]
    pub(crate) fn lend(&mut self, secret: &'a Secret) -> usize {
        self.add(Cow::Borrowed(secret))
    }

    /// The place of `secret`, made for this call.
    pub(crate) fn hand(&mut self, secret: Secret) -> usize {
        self.add(Cow::Owned(secret))
    }

    /// Every secret, in its place, as the bridge is handed them.
    pub(crate) fn all(&self) -> Vec<&Secret> {
        self.0.iter().map(Deref::deref).collect()
    }

    fn add(&mut self, secret: Cow<'a, Secret>) -> usize {
        let place = self.0.len();
        self.0.push(secret);
        place
    }
}
