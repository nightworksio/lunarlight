//! What every answer of an OAuth service is read through: its status, its
//! size, and its body as one JSON object, each member once.

use lunarlight_http::Response;
use lunarlight_json::{Document, Limits, Node, Options, Value, parse};

use crate::error::{Error, Reason};
use crate::token::MOST_ANSWER_BYTES;

/// How deep an answer may nest. A token answer and a provider's metadata
/// are flat objects of strings, numbers and lists; a member a service adds,
/// such as RFC 9396's `authorization_details`, nests a few levels more.
const MOST_DEPTH: usize = 16;

/// The longest error code a refusal is named by.
const MOST_CODE: usize = 64;

/// The body of `response`, where it is no refusal and is not too long.
///
/// # Errors
///
/// [`Reason::Busy`] for `429` and `503`, with the wait the service asked
/// for; [`Reason::Refused`] for any other status that is no success, named
/// by its error code where the body names one; and [`Reason::TooLarge`]
/// where the body of a success was dropped or is longer than
/// [`MOST_ANSWER_BYTES`].
pub(crate) fn body(response: &Response) -> Result<&[u8], Error> {
    if matches!(response.status, 429 | 503) {
        return Err(Error::busy(response.status, response.retry_after()));
    }
    let body = response
        .body
        .as_deref()
        .filter(|body| body.len() <= MOST_ANSWER_BYTES);
    if !(200..300).contains(&response.status) {
        return Err(refusal(response.status, body.unwrap_or_default()));
    }
    body.ok_or_else(|| Error::new(Reason::TooLarge))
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
        .filter(|code| is_code(code))
        .map(str::to_owned);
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
    let malformed = || Error::new(Reason::Malformed);
    let text = std::str::from_utf8(body).map_err(|_| malformed())?;
    let limits = Limits::default().bytes(MOST_ANSWER_BYTES).depth(MOST_DEPTH);
    let document = parse(text, &Options::new().limits(limits)).map_err(|_| malformed())?;
    let is_object = matches!(document.root().value(), Value::Object(_));
    if !is_object || document.duplicates().next().is_some() {
        return Err(malformed());
    }
    Ok(document)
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

#[cfg(test)]
mod tests;
