//! How a WebSocket is opened.

use std::net::IpAddr;

use lunarlight_http::Headers;
use lunarlight_secret::SecretText;

use crate::guard::holds_secret;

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
#[derive(Debug, Clone, PartialEq, Eq)]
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

    /// Whether the socket is secured with TLS: whether its URL is a `wss:`
    /// one.
    #[must_use]
    pub fn secured(&self) -> bool {
        let url = self.url.expose();
        url.get(..4)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("wss:"))
    }

    /// Whether the handshake itself carries a secret, in its URL or in a
    /// header's value.
    #[must_use]
    pub fn holds_secret(&self) -> bool {
        holds_secret(&self.url) || self.headers.iter().any(|(_, value)| holds_secret(value))
    }
}

#[cfg(test)]
mod tests;
