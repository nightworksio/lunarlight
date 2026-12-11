//! A connection that writes no secret before it is secured.

use std::fmt;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::{SecretText, Segment};

use crate::dial::Dial;
use crate::handshake::{Handshake, secured};
use crate::port::{Stream, WebSocket};
use crate::received::Received;

/// Why a secret was not written.
const UNSECURED: &str = "the connection is not secured yet, so no secret is written over it";

/// A [`Stream`] or a [`WebSocket`] that writes no secret before it is
/// secured, unless what opened it allowed cleartext.
///
/// What stands in front of an adapter wraps each connection it hands out in
/// one, so the rule holds for every adapter alike: `lunarlight-egress` does.
/// A stream counts as secured once it says it is, after TLS from its first
/// byte or after [`start_tls`](Stream::start_tls), so a stream is asked; a
/// WebSocket is secured from its first byte where its URL is a `wss:` one,
/// and never otherwise, so its URL is read.
///
/// Plain text goes through whatever the connection is: a protocol greets and
/// asks to be secured in the clear. What is refused is a [`SecretText`] that
/// holds a secret, with nothing of it written, so a password does not leave
/// in front of a server that took TLS out of its offer.
pub struct Guarded<C> {
    inner: C,
    place: SecretText,
    cleartext: bool,
}

impl<C: Stream> Guarded<C> {
    /// `stream`, made as `dial` says, held to the rule.
    #[must_use]
    pub fn stream(stream: C, dial: &Dial) -> Self {
        Self {
            inner: stream,
            place: dial.place(),
            cleartext: dial.allows_cleartext(),
        }
    }

    /// Nothing where `text` may be written now.
    fn writable(&self, text: &SecretText) -> Result<(), HttpError> {
        let open = self.cleartext || self.inner.secured() || !holds_secret(text);
        open.then_some(()).ok_or_else(|| self.refused())
    }
}

impl<C: WebSocket> Guarded<C> {
    /// `socket`, opened as `handshake` says, held to the rule.
    #[must_use]
    pub fn socket(socket: C, handshake: &Handshake) -> Self {
        Self {
            inner: socket,
            place: handshake.url.clone(),
            cleartext: handshake.cleartext,
        }
    }
}

impl<C> Guarded<C> {
    /// The refusal to write a secret here.
    fn refused(&self) -> HttpError {
        HttpError::new(UnansweredKind::Refused, &self.place, UNSECURED)
    }
}

impl<C: Stream> Stream for Guarded<C> {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        self.inner.read(buffer).await
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.writable(&text)?;
        self.inner.write(text).await
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        self.inner.start_tls().await
    }

    fn secured(&self) -> bool {
        self.inner.secured()
    }

    async fn close(&mut self) {
        self.inner.close().await;
    }
}

impl<C: WebSocket> WebSocket for Guarded<C> {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        if !self.cleartext && holds_secret(&text) && !secured(&self.place) {
            return Err(self.refused());
        }
        self.inner.send(text).await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        self.inner.send_binary(bytes).await
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        self.inner.receive().await
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        self.inner.ping().await
    }

    async fn close(&mut self, code: u16) {
        self.inner.close(code).await;
    }
}

/// Where it goes and what it allows, and nothing of the connection, which
/// need not say anything of itself.
impl<C> fmt::Debug for Guarded<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Guarded")
            .field("place", &self.place)
            .field("cleartext", &self.cleartext)
            .finish_non_exhaustive()
    }
}

/// Whether `text` holds a secret anywhere in it.
pub(crate) fn holds_secret(text: &SecretText) -> bool {
    text.segments()
        .iter()
        .any(|segment| matches!(segment, Segment::Secret(_)))
}

#[cfg(test)]
mod tests;
