//! An application's response, as a Worker sends it.

use std::fmt;

use http::StatusCode;
use http::header::CONTENT_ENCODING;
use lunarlight_http::isomorphic;
use lunarlight_moth::Response;

/// A response as a Worker's `Response` is made: its status, its headers as
/// JavaScript's text, and its body, none where its status has none.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Outgoing {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Option<Vec<u8>>,
}

/// The status and the names of the headers, and the body by its length: a
/// header or a body may carry a token the application hands out.
impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Outgoing")
            .field("status", &self.status)
            .field("headers", &names)
            .field("body", &self.body.as_ref().map(Vec::len))
            .finish()
    }
}

impl Outgoing {
    /// Whether its body is packed already, as its `Content-Encoding` says: the
    /// runtime packs a body it is told nothing of, and would pack it twice.
    pub(crate) fn is_packed(&self) -> bool {
        let coding = CONTENT_ENCODING.as_str();
        self.headers.iter().any(|(name, _)| name == coding)
    }
}

impl From<Response> for Outgoing {
    /// A status Fetch's `Response` cannot be made with, outside 200 to 599,
    /// is answered `500` with nothing else: the response the application
    /// meant cannot be sent, and a Worker that throws instead tells the
    /// client no more.
    ///
    /// Each header's value is written a character for each byte, as Fetch
    /// reads a byte string, so a value past ASCII leaves as the bytes the
    /// application wrote.
    fn from(response: Response) -> Self {
        let (parts, body) = response.into_parts();
        let status = parts.status.as_u16();
        if !(200..=599).contains(&status) {
            return Self {
                status: StatusCode::INTERNAL_SERVER_ERROR.as_u16(),
                headers: Vec::new(),
                body: None,
            };
        }
        let headers = parts
            .headers
            .iter()
            .map(|(name, value)| (name.as_str().to_owned(), isomorphic(value.as_bytes())))
            .collect();
        // Fetch makes no `Response` with a body for these statuses, and a
        // Worker that tried would throw.
        let bodiless = matches!(status, 204 | 205 | 304);
        Self {
            status,
            headers,
            body: (!bodiless).then_some(body),
        }
    }
}

#[cfg(test)]
mod tests;
