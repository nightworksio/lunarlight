//! A request as a Worker hands it over, read into the `http` crate's types.

use std::fmt;

use http::header::UPGRADE;
use http::request::Parts;
use http::{HeaderName, HeaderValue, Method, Request, Uri};
use lunarlight_http::isomorphic_bytes;
use lunarlight_moth::Peer;

/// The header Cloudflare names a request's client in: its edge writes it
/// over whatever the client sent, so it says where a request that came
/// through the edge came from. A request another Worker sends over a
/// service binding does not pass the edge, and carries what that Worker
/// put in it.
const CONNECTING_IP: &str = "cf-connecting-ip";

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
/// over, each as JavaScript's text, with the [`Peer`] its
/// `CF-Connecting-IP` names beside it, for the application's rate limits.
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
        let value = isomorphic_bytes(&value)
            .ok()
            .and_then(|bytes| HeaderValue::from_bytes(&bytes).ok())
            .ok_or(Unread::Header)?;
        parts.headers.append(name, value);
    }
    if let Some(peer) = Peer::from_header(&parts.headers, CONNECTING_IP) {
        parts.extensions.insert(peer);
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

#[cfg(test)]
mod tests;
