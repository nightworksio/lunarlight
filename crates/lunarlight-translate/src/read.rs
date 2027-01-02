//! An answer read whole within its limits.

use lunarlight_http::{Response, TooLong};
use lunarlight_json::strict::{self, Mark, ReadError};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::api::{Limits, Service};
use crate::error::{Error, Kind};
use crate::refusal;

/// `text` read as one JSON value within `limits`, by `json`'s reader of a
/// stranger's text: first by the bounded reader, which no depth or length
/// makes recurse and which refuses a key written twice, then as a value.
///
/// The depth is no more than the most a caller may set, which is less
/// than the 128 arrays and objects the value's reader refuses.
///
/// # Errors
///
/// As [`kind`] tells what the reader refuses.
pub(crate) fn json(text: &str, limits: &Limits) -> Result<Value, Kind> {
    let bounds = lunarlight_json::Limits::default()
        .bytes(limits.most_answer())
        .depth(limits.most_depth());
    strict::unique(text, bounds, Mark::Refused).map_err(kind)
}

/// What `unread` is of an answer: [`Kind::TooLong`] past the most bytes,
/// [`Kind::TooDeep`] past the depth, and [`Kind::Malformed`] where it is no
/// JSON, starts with a byte order mark, holds a number no double does, or
/// holds a key twice: two readers of such an object could each keep another
/// value.
fn kind(unread: ReadError) -> Kind {
    let ReadError::Json(error) = unread else {
        return Kind::Malformed;
    };
    match error.reason() {
        lunarlight_json::Kind::TooLarge { .. } => Kind::TooLong,
        lunarlight_json::Kind::TooDeep { .. } => Kind::TooDeep,
        _ => Kind::Malformed,
    }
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
    strict::from_value(value).map_err(|_| Error::new(Kind::Malformed))
}

#[cfg(test)]
mod tests;
