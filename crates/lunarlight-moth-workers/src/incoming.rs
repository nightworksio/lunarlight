//! What a Worker knows of a request that the core does not: which header names
//! its client, and whether it asks for a WebSocket.

use http::HeaderName;
use http::header::UPGRADE;
use http::request::Parts;
use lunarlight_moth::handover::{Received, Target, TrustedHeaders, Unreceived};

/// The header Cloudflare names a request's client in: its edge writes it
/// over whatever the client sent, so it says where a request that came
/// through the edge came from. A request another Worker sends over a
/// service binding does not pass the edge, and carries what that Worker
/// put in it.
const CONNECTING_IP: HeaderName = HeaderName::from_static("cf-connecting-ip");

/// The head of the request whose method, URL and headers a Worker handed
/// over, each as JavaScript's text, with the client its `CF-Connecting-IP`
/// names beside it.
///
/// The runtime hands over what Fetch has read already, so none of what
/// [`Unreceived`] names is met in a Worker; each is answered `400` all the
/// same, rather than left to a conversion that cannot fail. The URL has the
/// scheme the client used, so no header is asked for one.
pub(crate) fn head(
    method: String,
    url: String,
    headers: impl IntoIterator<Item = (String, String)>,
) -> Result<Parts, Unreceived> {
    let received = Received::of(method, Target::Url(url));
    headers
        .into_iter()
        .fold(received, |received, (name, value)| {
            received.text(name, &value)
        })
        .head(&TrustedHeaders::none().client(CONNECTING_IP))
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
