//! What a Worker knows of a request that the core does not: which header names
//! its client, and whether it asks for a WebSocket.

use http::HeaderName;
use http::header::UPGRADE;
use http::request::Parts;
use lunarlight_moth::handover::TrustedHeaders;

/// The header Cloudflare names a request's client in: its edge writes it
/// over whatever the client sent, so it says where a request that came
/// through the edge came from. A request another Worker sends over a
/// service binding does not pass the edge, and carries what that Worker
/// put in it.
const CONNECTING_IP: HeaderName = HeaderName::from_static("cf-connecting-ip");

/// What a Worker believes of a request's headers: the client its
/// `CF-Connecting-IP` names, and nothing else.
pub(crate) fn trusted() -> TrustedHeaders {
    TrustedHeaders::none().client(CONNECTING_IP)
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
