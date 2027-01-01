//! What every answer of an OAuth service is read through: its status, its
//! size, and its body as one JSON object, each member once.

use std::time::Duration;

use lunarlight_http::{Response, TooLong};
use lunarlight_json::{Document, Limits, Node, Options, Value, parse_object};
use zeroize::Zeroize as _;

use crate::error::{Error, Reason};
use crate::token::MOST_ANSWER_BYTES;

/// How deep an answer may nest. A token answer and a provider's metadata
/// are flat objects of strings, numbers and lists; a member a service adds,
/// such as RFC 9396's `authorization_details`, nests a few levels more.
pub(crate) const MOST_DEPTH: usize = 16;

/// The longest error code a refusal is named by.
pub(crate) const MOST_CODE: usize = 64;

/// The body of `response`, where it is no refusal and is not too long.
///
/// # Errors
///
/// [`Reason::RateLimited`] for `429` and [`Reason::Busy`] for `503`, with
/// the wait the service asked for; [`Reason::Refused`] for any other status that is no success, named
/// by its error code where the body names one; and [`Reason::TooLarge`]
/// where the body of a success was dropped or is longer than
/// [`MOST_ANSWER_BYTES`], naming the least of the two limits, the one that
/// held.
pub(crate) fn body(response: &Response) -> Result<&[u8], Error> {
    body_within(response, MOST_ANSWER_BYTES)
}

/// The body of `response` as [`body`] answers it, of at most `most` bytes:
/// for an answer that is longer than a token's, as a set of keys may be.
///
/// # Errors
///
/// As [`body`] says, with `most` in place of [`MOST_ANSWER_BYTES`].
pub(crate) fn body_within(response: &Response, most: usize) -> Result<&[u8], Error> {
    if let Some(failure) = failure(response) {
        return Err(failure);
    }
    within(response, most).ok_or_else(|| TooLong::new(response.most.min(most)).into())
}

/// Why `response` is no success, where it is none: [`Reason::RateLimited`]
/// for `429` and [`Reason::Busy`] for `503`, with the wait the service asked
/// for, and [`Reason::Refused`] for any other status outside `2xx`, named by its
/// error code where the body names one.
pub(crate) fn failure(response: &Response) -> Option<Error> {
    if let Some(reason) = Reason::waited(response.status) {
        let wait = response.retry_after();
        return Some(Error::waiting(reason, response.status, wait));
    }
    (!(200..300).contains(&response.status)).then(|| {
        let body = within(response, MOST_ANSWER_BYTES).unwrap_or_default();
        refusal(response.status, body)
    })
}

/// The body of `response`, where it was kept and is no longer than `most`
/// bytes.
fn within(response: &Response, most: usize) -> Option<&[u8]> {
    response.body.as_deref().filter(|body| body.len() <= most)
}

/// What `read` makes of `response`, whose body is wiped once it is read:
/// an answer that gives a token or a code holds it in its body.
pub(crate) fn wiped<T>(mut response: Response, read: impl FnOnce(&Response) -> T) -> T {
    let read = read(&response);
    if let Some(body) = response.body.as_mut() {
        body.zeroize();
    }
    read
}

/// Why a success read as `status` gives no token or code where `root`
/// holds none: a refusal, where it names an error, as some services answer
/// one with `200`; [`Reason::Tokenless`] where it names none; and
/// [`Reason::Malformed`] where its `error` is there and is no string.
pub(crate) fn missing(root: &Node<'_>, status: u16) -> Error {
    match text(root, "error") {
        Ok(Some(code)) => Error::refused(Some(status), is_code(code).then_some(code), None),
        Ok(None) => Error::new(Reason::Tokenless),
        Err(error) => error,
    }
}

/// The refusal `body` answered with `status` names: its error code, where
/// it is a short word of lower-case letters and `_`, and the first of the
/// `error_codes` some services add. Its description is never read: it is
/// free text, and may repeat what it was sent.
pub(crate) fn refusal(status: u16, body: &[u8]) -> Error {
    let Ok(document) = object(body) else {
        return Error::refused(Some(status), None, None);
    };
    let root = document.root();
    let code = member(&root, "error")
        .and_then(|node| node.as_str())
        .filter(|code| is_code(code));
    let number = member(&root, "error_codes")
        .and_then(|node| match node.value() {
            Value::Array(list) => list.get(0),
            _ => None,
        })
        .and_then(|first| match first.value() {
            Value::Number(number) => number.parse::<u64>().ok(),
            _ => None,
        });
    Error::refused(Some(status), code, number)
}

/// Whether `code` names a refusal the way OAuth names one.
pub(crate) fn is_code(code: &str) -> bool {
    (1..=MOST_CODE).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

/// `body`, read as one JSON object in which no member is named twice.
///
/// A member named twice is read as the first by some readers and the last
/// by others, so an answer that has one means two things, and is refused.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is not UTF-8, not JSON, deeper than is
/// read, no object, or names a member twice.
pub(crate) fn object(body: &[u8]) -> Result<Document<'_>, Error> {
    let limits = Limits::default().bytes(MOST_ANSWER_BYTES).depth(MOST_DEPTH);
    parse_object(body, &Options::new().limits(limits)).map_err(|_| Error::new(Reason::Malformed))
}

/// The member `name` of the object `root`, where it has one that is not
/// `null`: a service that writes `null` means it has no value to give.
pub(crate) fn member<'a>(root: &Node<'a>, name: &str) -> Option<Node<'a>> {
    match root.value() {
        Value::Object(object) => object
            .get(name)
            .filter(|node| !matches!(node.value(), Value::Null)),
        _ => None,
    }
}

/// The member `name` of `root` as a count of whole seconds, where it has
/// one: none for a negative count, and the most a `Duration` holds for one
/// too large to be held. A number written as a string of digits is read
/// too, as some services write it so.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is there and is no whole number.
pub(crate) fn seconds(root: &Node<'_>, name: &str) -> Result<Option<Duration>, Error> {
    let Some(node) = member(root, name) else {
        return Ok(None);
    };
    let written = match node.value() {
        Value::Number(number) => number,
        Value::String(text) if !text.starts_with('-') => text,
        _ => return Err(Error::new(Reason::Malformed)),
    };
    let digits = written.strip_prefix('-').unwrap_or(written);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::new(Reason::Malformed));
    }
    if written.starts_with('-') {
        return Ok(Some(Duration::ZERO));
    }
    Ok(Some(Duration::from_secs(
        digits.parse::<u64>().unwrap_or(u64::MAX),
    )))
}

/// The text of the member `name` of `root`, where it has one.
///
/// # Errors
///
/// [`Reason::Malformed`] where the member is there and is no string.
pub(crate) fn text<'a>(root: &Node<'a>, name: &str) -> Result<Option<&'a str>, Error> {
    member(root, name)
        .map(|node| node.as_str().ok_or_else(|| Error::new(Reason::Malformed)))
        .transpose()
}

/// The strings of the list `node`.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is no list, or an item is no string.
pub(crate) fn strings(node: &Node<'_>) -> Result<Vec<String>, Error> {
    let malformed = || Error::new(Reason::Malformed);
    let Value::Array(list) = node.value() else {
        return Err(malformed());
    };
    list.items()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(malformed))
        .collect()
}

#[cfg(test)]
mod tests;
