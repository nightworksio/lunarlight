//! What a service answered.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;

use crate::headers::Headers;
use crate::status;

/// One response, as a value.
///
/// A refusal is still an answer: a status code of any kind is a response,
/// and the caller decides what it means. Its `Debug` shows its body by its
/// length alone, because a service that issues a credential issues it there.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    /// The status code, whatever it was.
    pub status: u16,
    /// The headers it answered with, in the order they arrived.
    ///
    /// A request may ask for a representation, and only these say which one
    /// came back. A caller that asked for a document and was handed a web
    /// page would otherwise read the page as the document.
    pub headers: Headers,
    /// The body, or nothing where it was longer than the request reads.
    ///
    /// Absent rather than cut short: half a document reads as a broken one,
    /// and an empty body is an answer of its own.
    pub body: Option<Vec<u8>>,
}

impl Response {
    /// The response `status`, with its headers and its whole body.
    #[must_use]
    pub fn new(status: u16, headers: Headers, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers,
            body: Some(body.into()),
        }
    }

    /// The response without its body, where that is longer than `most`.
    ///
    /// For an adapter whose host hands it whole bodies, and for a fake. One
    /// that reads a stream stops reading instead.
    #[must_use]
    pub fn within(mut self, most: usize) -> Self {
        self.body = self.body.filter(|body| body.len() <= most);
        self
    }

    /// Whether the status is a success, `2xx`.
    #[must_use]
    pub const fn succeeded(&self) -> bool {
        status::succeeded(self.status)
    }

    /// When the response was sent, as its `Date` names it.
    #[must_use]
    pub fn date(&self) -> Option<Timestamp> {
        http_date(&self.headers.get("date")?.expose())
    }

    /// How long its `Retry-After` asks to wait: the seconds it names, or the
    /// time from the response's `Date` to the date it names.
    ///
    /// The wait is the service's own word and has no ceiling. Whoever waits
    /// decides how long is too long.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        let after = self.headers.get("retry-after")?.expose();
        let after = after.trim();
        match after.parse::<f64>() {
            Ok(seconds) => Duration::try_from_secs_f64(seconds).ok(),
            Err(_) => self.until(http_date(after)?),
        }
    }

    /// The time from the response's `Date` to `at`, where `at` is not before
    /// it: a wait measured by the server's own clock, so a difference between
    /// its clock and this host's is not waited for.
    #[must_use]
    pub fn until(&self, at: Timestamp) -> Option<Duration> {
        Duration::try_from(at.duration_since(self.date()?)).ok()
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body = self.body.as_ref().map_or_else(
            || "longer than was read".to_owned(),
            |body| format!("{} bytes", body.len()),
        );
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("headers", &self.headers)
            .field("body", &format_args!("{body}"))
            .finish()
    }
}

/// The time an HTTP date names.
fn http_date(text: &str) -> Option<Timestamp> {
    jiff::fmt::rfc2822::parse(text)
        .ok()
        .map(|zoned| zoned.timestamp())
}

#[cfg(test)]
mod tests;
