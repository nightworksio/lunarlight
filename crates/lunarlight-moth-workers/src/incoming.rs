//! A request as a Worker hands it over, read into the `http` crate's types.

use std::fmt;

use http::header::{CONTENT_LENGTH, UPGRADE};
use http::request::Parts;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri};

/// Why the head of a request a Worker was handed is no `http` request.
///
/// The runtime hands over a method, a URL and headers that Fetch has read
/// already, so none of these is met in a Worker; each is answered `400`
/// all the same, rather than left to a conversion that cannot fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Unread {
    /// The method is no token.
    Method,
    /// The URL is no URI.
    Target,
    /// A header's name is no token, or its value holds a character past
    /// `U+00FF` or one no header may.
    Header,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Method => "the request's method is no token",
            Self::Target => "the request's URL is no URI",
            Self::Header => "a header of the request cannot be held as one",
        })
    }
}

/// The head of the request whose method, URL and headers a Worker handed
/// over, each as JavaScript's text.
///
/// A header's value is a byte string in Fetch, which JavaScript holds as a
/// text of one character for each byte. So each character is read back as
/// the byte of its own number, and a value past ASCII comes to the
/// application as the bytes it arrived as.
pub(crate) fn head(
    method: &str,
    url: &str,
    headers: impl IntoIterator<Item = (String, String)>,
) -> Result<Parts, Unread> {
    let (mut parts, ()) = Request::new(()).into_parts();
    parts.method = Method::from_bytes(method.as_bytes()).map_err(|_| Unread::Method)?;
    parts.uri = Uri::try_from(url).map_err(|_| Unread::Target)?;
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| Unread::Header)?;
        let bytes: Option<Vec<u8>> = value
            .chars()
            .map(|character| u8::try_from(u32::from(character)).ok())
            .collect();
        let value = bytes
            .and_then(|bytes| HeaderValue::from_bytes(&bytes).ok())
            .ok_or(Unread::Header)?;
        parts.headers.append(name, value);
    }
    Ok(parts)
}

/// Whether a request asks to be upgraded to a WebSocket: its `Upgrade`
/// header names `websocket`, in any case, among the protocols it lists.
///
/// The runtime checks the rest of the handshake as it hands a socket over,
/// so this is what tells a request for a socket from one for a page.
pub(crate) fn upgrades(head: &Parts) -> bool {
    head.headers
        .get_all(UPGRADE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|protocol| protocol.trim().eq_ignore_ascii_case("websocket"))
}

/// What of a body is read before its request is handed to the
/// application: all of it where the application has no body limit, and
/// otherwise one byte more than the limit at most, which is enough for the
/// application to refuse it.
///
/// A body is read in the chunks the runtime hands over, and each is
/// measured before it is copied, so a body far past the limit costs no
/// more than the limit and its one byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Taken {
    /// The application's body limit, where it names one.
    limit: Option<usize>,
    body: Vec<u8>,
}

impl Taken {
    /// Nothing taken yet, of a body the application reads `limit` bytes
    /// of at most, where it names a limit.
    pub(crate) fn new(limit: Option<usize>) -> Self {
        Self {
            limit,
            body: Vec::new(),
        }
    }

    /// Whether the body of a request with `headers` is read at all: one
    /// whose `Content-Length` announces more than the limit is not, and
    /// the application refuses it by that header alone.
    pub(crate) fn reads(&self, headers: &HeaderMap) -> bool {
        let announced = headers
            .get(CONTENT_LENGTH)
            .and_then(|length| length.to_str().ok())
            .and_then(|length| length.parse::<usize>().ok());
        match (self.limit, announced) {
            (Some(limit), Some(announced)) => announced <= limit,
            _ => true,
        }
    }

    /// How many bytes more are taken, where there is a bound: 0 once the
    /// body is past the limit, when reading stops.
    pub(crate) fn room(&self) -> Option<usize> {
        self.limit
            .map(|limit| limit.saturating_add(1).saturating_sub(self.body.len()))
    }

    /// Takes `bytes`, of which the caller copied no more than
    /// [`room`](Self::room) allowed; any past it are let go of.
    pub(crate) fn push(&mut self, bytes: &[u8]) {
        let kept = self.room().map_or(bytes.len(), |room| room.min(bytes.len()));
        self.body.extend_from_slice(bytes.get(..kept).unwrap_or_default());
    }

    /// The body as it was taken.
    pub(crate) fn body(self) -> Vec<u8> {
        self.body
    }
}

#[cfg(test)]
mod tests;
