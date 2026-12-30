//! A request upgraded to a WebSocket: the handshake a route of
//! `App::socket` reads and answers as RFC 6455 §4.2 has a server do, and the
//! work its host runs over the socket once it has sent the `101`.
//!
//! The socket the work is handed is `lunarlight-socket`'s `WebSocket`
//! port, the one a client opens through, so that what speaks a protocol
//! over one speaks it on either side: text and binary messages, a ping its
//! host answers itself, and a close with a code. The host keeps the rules a
//! socket's frames are held to through `lunarlight-socket`'s `frame`, where
//! it frames them itself, and the numbers here, where its runtime frames
//! them.

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use http::header::{
    CONNECTION, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_PROTOCOL,
    SEC_WEBSOCKET_VERSION, UPGRADE,
};
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use lunarlight_crypto::Hash;
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::is_token;
use lunarlight_port::Boxed;
use lunarlight_socket::DynWebSocket;

use crate::answer::{Answer, Answered, Response, empty};
use crate::extract::Extract;
use crate::held::{self, Connection, Holds};
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// The most bytes of one message a socket reads unless its handler says
/// otherwise: a longer one closes it with `1009`, before it is held whole.
/// As long as the body of a request the application reads by default.
pub const MOST_MESSAGE: usize = 1 << 20;

/// How long a socket stays silent before its host pings it, where its host
/// sends pings: a socket that answers nothing for as long again is taken
/// for broken off, so that a client gone without a word holds nothing for
/// longer than twice this.
pub const PING: Duration = Duration::from_secs(30);

/// How long a host waits for the other side's close once it sent its own,
/// before it lets go of the connection all the same.
pub const CLOSING: Duration = Duration::from_secs(5);

/// The codes a host closes a socket with of its own, beside those of a
/// fault in what the other side sent, which `lunarlight-socket`'s
/// `frame::Fault::code` gives.
pub mod close {
    /// The work over the socket is done, and closed it, or ended without a
    /// word.
    pub const DONE: u16 = 1000;
    /// The host stops: the client may open another socket, which another
    /// instance answers.
    pub const GOING_AWAY: u16 = 1001;
}

/// What RFC 6455 has a server join to the client's key before it hashes
/// it, so only a server that read the handshake as a WebSocket's answers
/// it.
const ACCEPTED: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// How many bytes the key a client opens a socket with is, before base64.
const KEY: usize = 16;

/// What a handler of a route [`App::socket`](crate::App::socket) declared
/// takes: the client's handshake, read, and the means to answer it by
/// upgrading the request to a WebSocket.
///
/// An application one of whose other routes takes one does not start, so
/// that none a host cannot hold a socket for answers with one.
pub struct Upgrade {
    accept: String,
    offered: Vec<String>,
    chosen: Option<String>,
    most: usize,
}

/// The sub-protocols offered and chosen, and the most a message may be.
impl fmt::Debug for Upgrade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Upgrade")
            .field("offered", &self.offered)
            .field("chosen", &self.chosen)
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

/// The handshake, read as RFC 6455 §4.2.1 has a server read it: a `GET`
/// whose `Upgrade` names `websocket` and whose one `Sec-WebSocket-Version`
/// is `13`, refused [`Refusal::Unupgraded`] otherwise, with a `Connection`
/// that names the upgrade and one `Sec-WebSocket-Key` of sixteen bytes in
/// base64, refused [`Refusal::Handshake`] otherwise.
impl<C> Extract<C> for Upgrade {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        if incoming.extensions().get::<Holds>() != Some(&Holds::Socket) {
            return Err(Refusal::Unwired { need: Self::need() });
        }
        let headers = incoming.headers();
        let mut versions = headers.get_all(SEC_WEBSOCKET_VERSION).iter();
        let versioned = matches!(
            (versions.next(), versions.next()),
            (Some(version), None) if version == "13"
        );
        if *incoming.method() != Method::GET || !names(headers, &UPGRADE, "websocket") || !versioned
        {
            return Err(Refusal::Unupgraded);
        }
        if !names(headers, &CONNECTION, "upgrade") {
            return Err(Refusal::Handshake);
        }
        let mut keys = headers.get_all(SEC_WEBSOCKET_KEY).iter();
        let key = match (keys.next(), keys.next()) {
            (Some(key), None) => key.to_str().ok(),
            _ => None,
        };
        let key = key
            .filter(|key| decode_base64(key).is_some_and(|bytes| bytes.len() == KEY))
            .ok_or(Refusal::Handshake)?;
        let offered = headers
            .get_all(SEC_WEBSOCKET_PROTOCOL)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .map(str::trim)
            .filter(|name| is_token(name))
            .map(str::to_owned)
            .collect();
        Ok(Self {
            accept: accept(key),
            offered,
            chosen: None,
            most: MOST_MESSAGE,
        })
    }
}

impl Upgrade {
    /// What gives a request a WebSocket to answer with.
    fn need() -> Need {
        Need::given::<Self>("a WebSocket", "`App::socket`")
    }

    /// The sub-protocols the client offered, in the order it prefers them.
    pub fn offered(&self) -> impl Iterator<Item = &str> {
        self.offered.iter().map(String::as_str)
    }

    /// The same upgrade, answered as speaking the first of the
    /// sub-protocols the client offered that is one of `spoken`, and none
    /// where it offered none of them: a client that hears a protocol it did
    /// not offer closes the socket, so none other is ever answered.
    #[must_use]
    pub fn speaking(mut self, spoken: &[&str]) -> Self {
        self.chosen = self
            .offered
            .iter()
            .find(|offered| spoken.contains(&offered.as_str()))
            .cloned();
        self
    }

    /// The sub-protocol the upgrade is answered as speaking, where
    /// [`speaking`](Self::speaking) chose one: a handler that speaks none
    /// other refuses the request where it is none.
    #[must_use]
    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    /// The same upgrade, reading no message longer than `most` bytes, in
    /// place of [`MOST_MESSAGE`].
    #[must_use]
    pub const fn at_most(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// The `101` that upgrades the request, and `work`, which its host runs
    /// over the socket once it has sent it.
    ///
    /// The work is handed the socket, and the host ends it once the work is
    /// done: with a close of [`close::DONE`] where the work closed none.
    /// Where the client goes first, a receive answers its close, and a
    /// send fails.
    pub fn on<F, Fut>(self, work: F) -> Upgraded
    where
        F: FnOnce(Box<dyn DynWebSocket>) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let mut response = empty(StatusCode::SWITCHING_PROTOCOLS);
        let headers = response.headers_mut();
        headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
        headers.insert(CONNECTION, HeaderValue::from_static("upgrade"));
        // Base64 of a digest, which a header holds as it is.
        if let Ok(accept) = HeaderValue::from_str(&self.accept) {
            headers.insert(SEC_WEBSOCKET_ACCEPT, accept);
        }
        // A token, which a header holds as it is.
        if let Some(chosen) = &self.chosen
            && let Ok(chosen) = HeaderValue::from_str(chosen)
        {
            headers.insert(SEC_WEBSOCKET_PROTOCOL, chosen);
        }
        let accepted = Accepted {
            most: self.most,
            protocol: self.chosen,
            run: Box::new(move |socket| Box::pin(work(socket))),
        };
        held::hold(&mut response, Connection::Socket(accepted));
        Upgraded(response)
    }
}

/// Whether one of the values of `name` in `headers` lists `token`, in any
/// case, as `Upgrade` and `Connection` list theirs.
fn names(headers: &HeaderMap, name: &HeaderName, token: &str) -> bool {
    headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|one| one.trim().eq_ignore_ascii_case(token))
}

/// The `Sec-WebSocket-Accept` that answers the client's `key`: the base64
/// of the SHA-1 of the key and [`ACCEPTED`], which proves to the client
/// that a server read its handshake as a WebSocket's (RFC 6455 §4.2.2).
fn accept(key: &str) -> String {
    let joined = format!("{key}{ACCEPTED}");
    encode_base64(&Hash::Sha1.digest(joined.as_bytes()))
}

/// The answer that upgrades a request to a WebSocket: `101`, with the
/// `Sec-WebSocket-Accept` that answers its key, holding the work its host
/// runs over the socket.
pub struct Upgraded(Response);

impl fmt::Debug for Upgraded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Upgraded").finish_non_exhaustive()
    }
}

impl Answer for Upgraded {
    fn answer(self) -> Answered {
        self.0.answer()
    }
}

/// A WebSocket an answer upgraded a request to, which its host runs once it
/// has sent the `101`.
pub struct Accepted {
    most: usize,
    protocol: Option<String>,
    run: Box<dyn FnOnce(Box<dyn DynWebSocket>) -> Boxed<'static, ()> + Send>,
}

impl fmt::Debug for Accepted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Accepted")
            .field("most", &self.most)
            .field("protocol", &self.protocol)
            .finish_non_exhaustive()
    }
}

impl Accepted {
    /// The most bytes of one message its host reads: a longer one closes the
    /// socket with `1009`.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// The sub-protocol it was answered as speaking, where it was.
    #[must_use]
    pub fn protocol(&self) -> Option<&str> {
        self.protocol.as_deref()
    }

    /// The work over `socket`, which its host runs to its end.
    pub fn run(self, socket: Box<dyn DynWebSocket>) -> Boxed<'static, ()> {
        (self.run)(socket)
    }
}

#[cfg(test)]
mod tests;
