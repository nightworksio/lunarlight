//! How a WebSocket is opened.

use std::fmt;
use std::net::IpAddr;

use lunarlight_http::withheld::shown_protocols;
use lunarlight_http::{Headers, Method, Request, is_token};
use lunarlight_secret::{Misdirected, SecretText};

use crate::place::{self, Place, PlaceError};

/// The headers the protocol writes itself, which no header of the caller's
/// stands in for: one that did would change what is asked for, or answer
/// for the server.
const OWN: [&str; 7] = [
    "host",
    "upgrade",
    "connection",
    "sec-websocket-key",
    "sec-websocket-version",
    "sec-websocket-protocol",
    "sec-websocket-extensions",
];

/// How a WebSocket is opened: where, with which headers and sub-protocols,
/// and how long a message it reads.
///
/// Its fields are public, as a request's are, and it is written as one is:
/// `Handshake::new(url).header("authorization", token).at_most(1 << 20)`.
///
/// The URL is a [`SecretText`], since a service may hand out a ticket to
/// connect with in its query, and the headers' values are too. A socket to a
/// `ws:` URL is never secured, so it sends no secret, in its handshake or
/// after, unless the handshake [allows cleartext](Self::cleartext_allowed).
///
/// Its `Debug` shows the URL as a request's does, by
/// [`SecretText::without_credentials`], so a ticket given as plain text is
/// not shown either.
#[derive(Clone, PartialEq, Eq)]
pub struct Handshake {
    /// Where: a `wss:` URL, or a `ws:` one.
    pub url: SecretText,
    /// Headers sent with the handshake, beside the ones the protocol itself
    /// sends.
    pub headers: Headers,
    /// The sub-protocols offered, in the order they are preferred.
    pub protocols: Vec<String>,
    /// The most bytes of one message that are read. A longer one closes the
    /// socket with `1009`, the code for a message too big to take.
    pub most: usize,
    /// Whether a secret may be sent before the socket is secured, which a
    /// `ws:` socket never is.
    pub cleartext: bool,
    /// The addresses the URL's host was checked against, and the only ones
    /// the socket may be opened to, as a [`Dial`](crate::Dial)'s are.
    pub addresses: Option<Vec<IpAddr>>,
}

impl fmt::Debug for Handshake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handshake")
            .field("url", &self.url.without_credentials())
            .field("headers", &self.headers)
            .field("protocols", &shown_protocols(&self.protocols))
            .field("most", &self.most)
            .field("cleartext", &self.cleartext)
            .field("addresses", &self.addresses)
            .finish()
    }
}

impl Handshake {
    /// The most bytes of one message read where nothing says otherwise.
    ///
    /// Larger than any message a chat service's gateway sends, and a quarter
    /// of what a common client takes by default, which is more than a
    /// process wants to hold for each socket it keeps open.
    pub const MESSAGE: usize = 16 << 20;

    /// A handshake to `url`, with no headers or sub-protocols of its own,
    /// reading messages of up to [`MESSAGE`](Self::MESSAGE) bytes.
    #[must_use]
    pub fn new(url: impl Into<SecretText>) -> Self {
        Self {
            url: url.into(),
            headers: Headers::new(),
            protocols: Vec::new(),
            most: Self::MESSAGE,
            cleartext: false,
            addresses: None,
        }
    }

    /// The same handshake, which also sends the header `name` with `value`.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<SecretText>) -> Self {
        self.headers.add(name, value.into());
        self
    }

    /// The same handshake, which also offers the sub-protocol `name`, after
    /// any it offers already.
    #[must_use]
    pub fn protocol(mut self, name: impl Into<String>) -> Self {
        self.protocols.push(name.into());
        self
    }

    /// The same handshake, reading no message longer than `most` bytes.
    #[must_use]
    pub const fn at_most(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// The same handshake, which may send a secret over a socket that is not
    /// secured, for a network nobody else is on.
    #[must_use]
    pub const fn cleartext_allowed(mut self) -> Self {
        self.cleartext = true;
        self
    }

    /// Where its URL leads, read as every adapter reads it: whether it is
    /// secured, the host and port it is dialed at, and the path and query
    /// asked for, as [`Place`] says.
    ///
    /// # Errors
    ///
    /// Where the URL is no WebSocket's a socket can be opened to, as
    /// [`PlaceError`] says.
    pub fn place(&self) -> Result<Place, PlaceError> {
        Place::read(&self.url.expose())
    }

    /// The web URL its URL shares a host and a port with, `ws:` read as
    /// `http:` and `wss:` as `https:`, its secrets where they were: what a
    /// host that upgrades a request to a WebSocket itself is asked for, and
    /// what a policy judges.
    ///
    /// # Errors
    ///
    /// Where the URL is no WebSocket's a socket can be opened to, as
    /// [`place`](Self::place) reads it, so nothing is asked for or judged
    /// that no adapter opens.
    pub fn web(&self) -> Result<SecretText, PlaceError> {
        self.place()?;
        place::web(&self.url).ok_or(PlaceError::Scheme)
    }

    /// The same handshake, to the WebSocket URL that `web`, a web URL,
    /// shares a host and a port with: for a policy that judged the
    /// [`web`](Self::web) URL and spelled it anew.
    ///
    /// # Errors
    ///
    /// Where `web` is no `http:` or `https:` URL, or the URL it makes is
    /// none a socket can be opened to, as [`place`](Self::place) reads it.
    pub fn at_web(self, web: &SecretText) -> Result<Self, PlaceError> {
        let url = place::socket(web).ok_or(PlaceError::Scheme)?;
        let handshake = Self { url, ..self };
        handshake.place()?;
        Ok(handshake)
    }

    /// Whether the socket is secured with TLS: whether its URL is a `wss:`
    /// one.
    #[must_use]
    pub fn secured(&self) -> bool {
        secured(&self.url)
    }

    /// Whether the handshake itself carries a secret, in its URL or in a
    /// header's value.
    #[must_use]
    pub fn holds_secret(&self) -> bool {
        self.url.holds_secret() || self.headers.iter().any(|(_, value)| value.holds_secret())
    }

    /// Whether it would send a secret, in its URL or in a header's value,
    /// over a socket that is not secured, which its handshake does not
    /// allow: whoever is on the path of a `ws:` socket reads it.
    #[must_use]
    pub fn exposes_secret(&self) -> bool {
        !self.secured() && !self.cleartext && self.holds_secret()
    }

    /// The bound secret the handshake would take where it may not go, in
    /// its URL or in a header's value, and the host, or nothing where each
    /// may go to the host its URL names.
    ///
    /// A secret bound to hosts is held to them here as a request holds one:
    /// the [`web`](Self::web) URL, which shares the socket's host, is
    /// judged by `lunarlight_http`'s `Request::misdirected`, the one place
    /// a bound secret is held to a URL, so a `wss:` socket is judged as an
    /// `https:` request and a `ws:` one as plain `http`. A URL no socket
    /// can be opened to is judged as it is written, and no adapter opens
    /// it.
    ///
    /// What is written to the socket once it is open goes to the host the
    /// handshake was held to, and to no other: a socket is not led
    /// elsewhere. So a secret written into a message is held to that host
    /// by the handshake that opened the socket, where the handshake
    /// carries it or the caller asks [`Secret::misdirected`] for the host
    /// before it writes it.
    ///
    /// [`Secret::misdirected`]: lunarlight_secret::Secret::misdirected
    #[must_use]
    pub fn misdirected(&self) -> Option<Misdirected> {
        let web = self.web().unwrap_or_else(|_| self.url.clone());
        let held = Request {
            headers: self.headers.clone(),
            ..Request::new(Method::Get, web)
        };
        held.misdirected()
    }

    /// Why its sub-protocols, its headers or its secrets cannot be sent as
    /// they are, or nothing where they can.
    ///
    /// Every adapter asks this before it opens anything, so a handshake is
    /// refused alike wherever it is sent, whatever stands in front of the
    /// adapter. `lunarlight-egress`'s `Egress::opening` holds a handshake to
    /// its secrets' hosts already, and refuses a secret sent in the clear, so
    /// whoever sends one it let through need not ask here for either. A
    /// sub-protocol is a token (RFC 9110 §5.6.2, which RFC 6455
    /// §4.1 names for it), and its headers are held to what
    /// [`Headers::unsendable`] holds every request's to, a name that is a
    /// token and a value that is a field-value in ASCII, no control byte but
    /// a tab, no space or tab at either end and no byte past ASCII: a host
    /// that writes the request itself, as a Worker's does, refuses, trims or
    /// re-encodes anything else, so one written by hand takes no more, and
    /// the request stays one request. No header of the caller's is one the
    /// protocol writes itself, and no secret is sent over a socket that is
    /// not secured, unless the handshake [allows
    /// cleartext](Self::cleartext_allowed). A secret bound to hosts is sent
    /// to no other, as [`misdirected`](Self::misdirected) says, whatever
    /// the handshake allows.
    #[must_use]
    pub fn unsendable(&self) -> Option<String> {
        if !self.protocols.iter().all(|name| is_token(name)) {
            return Some("its sub-protocols cannot be sent".to_owned());
        }
        if let Some(fault) = self.headers.unsendable() {
            return Some(format!("a header cannot be sent: {fault}"));
        }
        for (name, _) in &self.headers {
            if OWN.iter().any(|own| own.eq_ignore_ascii_case(name)) {
                return Some(format!("the header {name} is the handshake's own"));
            }
        }
        if let Some(refused) = self.misdirected() {
            return Some(refused.to_string());
        }
        self.exposes_secret()
            .then(|| "it is not secured, so no secret is sent in its handshake".to_owned())
    }

    /// Why the sub-protocols a server chose, as its answer's
    /// `Sec-WebSocket-Protocol` lists them, are not what this handshake
    /// offered, or nothing where they are.
    ///
    /// A server chooses one of those offered, or none where none was. RFC
    /// 6455 lets a client go on where none is chosen of those it offered;
    /// a browser does not, and nor does this: a protocol spoken over a
    /// socket the server did not agree it for is read as something else.
    #[must_use]
    pub fn unchosen(&self, chosen: &[&str]) -> Option<&'static str> {
        match chosen {
            [] if !self.protocols.is_empty() => Some("it chose none of the sub-protocols offered"),
            [] => None,
            [one] if self.protocols.iter().any(|name| name == one) => None,
            _ => Some("it chose a sub-protocol that was not offered"),
        }
    }
}

/// Whether a socket to `url` is secured with TLS: whether it is a `wss:`
/// URL.
pub(crate) fn secured(url: &SecretText) -> bool {
    let url = url.expose();
    url.get(..4)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("wss:"))
}

#[cfg(test)]
mod tests;
