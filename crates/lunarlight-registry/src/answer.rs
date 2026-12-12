//! What a registry answered: a body to read, or a refusal told by its kind.

use jiff::Timestamp;
use lunarlight_http::{Headers, Request, Response, status};
use lunarlight_json::strict;
use lunarlight_secret::withheld::Quoted;
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::error::{Error, Kind};

/// The most characters of what a registry said of a refusal that are
/// kept: a sentence or two, and never a page.
pub const MOST_SAID: usize = 512;

/// The body of `response` where it answered what was asked, a success read
/// whole; else the refusal it is.
///
/// # Errors
///
/// As [`refused`] says, and [`Kind::TooLong`] where the body was longer
/// than the request reads.
pub(crate) fn checked(response: &Response) -> Result<&[u8], Error> {
    if !response.succeeded() {
        return Err(refused(response));
    }
    response
        .body
        .as_deref()
        .ok_or_else(|| Error::new(Kind::TooLong))
}

/// `body` read as `T`, each struct from an object alone, as every other
/// language's reader asks for an object by its keys.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not.
pub(crate) fn json<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    strict::from_slice(body)
        .ok()
        .ok_or_else(|| Error::new(Kind::Malformed))
}

/// A moment, as a registry writes one: RFC 3339's, with any offset.
///
/// # Errors
///
/// Where it is not a text that writes one, which the answer it is in is
/// [`Kind::Malformed`] for.
pub(crate) fn moment<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Timestamp, D::Error> {
    let text = String::deserialize(deserializer)?;
    text.parse().map_err(D::Error::custom)
}

/// A moment as [`moment`] reads one, where it is written and not `null`.
///
/// # Errors
///
/// As [`moment`] says, where it is written.
pub(crate) fn moment_if_any<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Timestamp>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|text| text.parse().map_err(D::Error::custom))
        .transpose()
}

/// What an error body says, by the shapes the registries write it in: npm's
/// `error`, Docker Hub's `message` or `detail`, and crates.io's `errors`,
/// each with its `detail`.
#[derive(Deserialize)]
struct Said {
    error: Option<Value>,
    message: Option<Value>,
    detail: Option<Value>,
    errors: Option<Vec<Value>>,
}

/// What `response`'s body says of the refusal, where it says anything as a
/// registry writes it. At most [`MOST_SAID`] characters of it are kept,
/// withheld before they are cut.
fn said(response: &Response) -> Option<Quoted> {
    let said: Said = strict::from_slice(response.body.as_deref()?).ok()?;
    let first = said
        .errors
        .and_then(|errors| errors.into_iter().next())
        .and_then(|error| error.get("detail").cloned());
    let text = [said.error, said.message, said.detail, first]
        .into_iter()
        .flatten()
        .find_map(|value| match value {
            Value::String(text) => Some(text),
            _ => None,
        })?;
    let excerpt = Quoted::excerpt(&text, MOST_SAID);
    (!excerpt.as_str().trim().is_empty()).then_some(excerpt)
}

/// The refusal `response` is, which did not succeed: the rate limit
/// reached, with how long until it resets where the registry said, by its
/// `Retry-After` or else its reset; a credential missing or refused; one
/// without the permission; or any other status. Each keeps what the
/// registry said.
pub(crate) fn refused(response: &Response) -> Error {
    let said = said(response);
    if response.rate_limited() {
        return Error::answered(Kind::RateLimited, response.status, said)
            .waiting(response.rate_limit_wait());
    }
    let kind = match response.status {
        status::UNAUTHORIZED => Kind::Unauthorized,
        status::FORBIDDEN => Kind::Forbidden,
        _ => Kind::Answered,
    };
    Error::answered(kind, response.status, said)
}

/// What a request asks only for a change since, and what an answer gives
/// to ask that with: its `ETag` and its `Last-Modified`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Validators {
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
}

impl Validators {
    /// None: a request asked with them asks for its answer whatever it is.
    pub(crate) const fn none() -> Self {
        Self {
            etag: None,
            last_modified: None,
        }
    }

    /// `etag` and `last_modified`, each where an earlier answer gave it.
    pub(crate) fn given(etag: Option<&str>, last_modified: Option<&str>) -> Self {
        Self {
            etag: etag.map(ToOwned::to_owned),
            last_modified: last_modified.map(ToOwned::to_owned),
        }
    }

    /// The validators `response` carries, each where a request can carry it
    /// back: a registry that answers an `ETag` past ASCII, as RFC 9110's
    /// grammar of one lets it, would otherwise make every request asked
    /// with it one that no client sends, where without it the request asks
    /// for the answer whatever it is.
    pub(crate) fn of(response: &Response) -> Self {
        let header = |name| {
            let value = response.headers.get(name)?.expose().to_string();
            Headers::unwritable(name, &value).is_none().then_some(value)
        };
        Self {
            etag: header("etag"),
            last_modified: header("last-modified"),
        }
    }

    /// `request`, asking only for what changed since these.
    pub(crate) fn asked(&self, request: Request) -> Request {
        request.conditional(self.etag.as_deref(), self.last_modified.as_deref())
    }
}

#[cfg(test)]
mod tests;
