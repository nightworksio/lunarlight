//! An answer read whole within its limits.

use lunarlight_http::{Response, TooLong};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::api::{Limits, Service};
use crate::error::{Error, Kind};
use crate::refusal;

/// `text` read as one JSON value within `limits`: first by the bounded
/// reader, which no depth or length makes recurse and which refuses a key
/// written twice, then as a value.
///
/// # Errors
///
/// [`Kind::TooLong`] past the most bytes, [`Kind::TooDeep`] past the
/// depth, and [`Kind::Malformed`] where it is no JSON or holds a key twice:
/// two readers of such an object could each keep another value.
pub(crate) fn json(text: &str, limits: &Limits) -> Result<Value, Kind> {
    let options = lunarlight_json::Options::new().limits(
        lunarlight_json::Limits::default()
            .bytes(limits.most_answer())
            .depth(limits.most_depth()),
    );
    lunarlight_json::parse_unique(text, &options).map_err(|error| match error.reason() {
        lunarlight_json::Kind::TooLarge { .. } => Kind::TooLong,
        lunarlight_json::Kind::TooDeep { .. } => Kind::TooDeep,
        _ => Kind::Malformed,
    })?;
    // The bounded reader took the text, and its depth is no more than the
    // most a caller may set, which is less than the 128 containers this
    // reader refuses.
    serde_json::from_str(text).map_err(|_| Kind::Malformed)
}

/// The shape `T` that `response` holds, which `service` answered, read
/// within `limits`, each struct from an object alone.
///
/// # Errors
///
/// The refusal it is where it did not succeed, as [`refusal::refused`]
/// tells it; [`Kind::TooLong`] where it is longer than was read, naming the
/// limit that held; [`Kind::TooDeep`] where it nests deeper than is read;
/// [`Kind::Malformed`] where it is not JSON of that shape, or holds a key
/// twice.
pub(crate) fn answer<T: DeserializeOwned>(
    response: &Response,
    service: Service,
    limits: &Limits,
) -> Result<T, Error> {
    if !response.succeeded() {
        return Err(refusal::refused(response, service, limits));
    }
    let body = response
        .body
        .as_deref()
        .ok_or_else(|| Error::from(TooLong::new(response.most)))?;
    let text = std::str::from_utf8(body).map_err(|_| Error::new(Kind::Malformed))?;
    let value = json(text, limits).map_err(|kind| match kind {
        Kind::TooLong => Error::from(TooLong::new(limits.most_answer())),
        kind => Error::new(kind),
    })?;
    lunarlight_json::strict::from_value(value).map_err(|_| Error::new(Kind::Malformed))
}

#[cfg(test)]
mod tests;
