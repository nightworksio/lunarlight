//! What Fetch is answered with, made of the application's answer.

use http::header::CONTENT_ENCODING;
use lunarlight_moth::Response;
use lunarlight_moth::handover::Sent;

/// `response`, as a `Response` of Fetch can be made of it.
///
/// The runtime writes an answer's framing itself and holds the answer to a
/// `HEAD` to no length, so what its `GET` would announce is told as the
/// application wrote it.
#[must_use]
pub fn fetched(response: Response) -> Sent {
    Sent::keeping_length(response).fetchable()
}

/// Whether the body of `sent` is packed already, as its `Content-Encoding`
/// says: a runtime that packs a body it is told nothing of, as a Worker's
/// does, would pack it twice.
#[must_use]
pub fn is_packed(sent: &Sent) -> bool {
    let coding = CONTENT_ENCODING.as_str();
    sent.fields.iter().any(|(name, _)| name == coding)
}

#[cfg(test)]
mod tests;
