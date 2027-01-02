//! One stream: bytes both ways, and TLS turned on in place.

use std::mem;
use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_native::secure;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, SocketError, Stream};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio_rustls::TlsConnector;

use crate::wire::Wire;

/// A stream over tokio. It holds nothing it read and did not hand out, so
/// what waits unread is in the socket, where `start_tls` looks for it.
pub(crate) struct NativeStream {
    wire: Option<Wire>,
    place: SecretText,
    host: String,
    tls: TlsConnector,
    connect: Duration,
}

impl NativeStream {
    pub(crate) fn new(wire: Wire, dial: &Dial, tls: TlsConnector, connect: Duration) -> Self {
        Self {
            wire: Some(wire),
            place: dial.place(),
            host: dial.host().to_owned(),
            tls,
            connect,
        }
    }

    fn failed(&self, unanswered: UnansweredKind, why: impl std::fmt::Display) -> SocketError {
        SocketError::new(unanswered, &self.place, why.to_string())
    }

    /// The wire, or why there is none: an upgrade that failed took it.
    fn wire(&mut self) -> Result<&mut Wire, SocketError> {
        let gone = self.failed(UnansweredKind::Broken, "it was lost as TLS began");
        self.wire.as_mut().ok_or(gone)
    }
}

impl Stream for NativeStream {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, SocketError> {
        let read = self.wire()?.read(buffer).await;
        read.map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn write(&mut self, text: SecretText) -> Result<(), SocketError> {
        // The only place the secrets in `text` are written out, into a
        // buffer that is wiped when it is dropped.
        let bytes = text.expose();
        let wire = self.wire()?;
        let written = async {
            wire.write_all(bytes.as_bytes()).await?;
            wire.flush().await
        };
        let written = written.await;
        written.map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn start_tls(&mut self) -> Result<(), SocketError> {
        let mut link = match self.wire.take() {
            Some(Wire::Plain(link)) => link,
            other => {
                self.wire = other;
                return Err(self.failed(UnansweredKind::Refused, "it is secured already"));
            }
        };
        // What the other side sent beyond what was read would be read as
        // if it came over TLS (RFC 3207 §6), so none may be waiting.
        if link.waiting().await {
            return Err(self.failed(
                UnansweredKind::Broken,
                "more was received than was read before TLS began",
            ));
        }
        let secured = tokio::time::timeout(self.connect, secure(&self.tls, &self.host, link)).await;
        match secured {
            Ok(Ok(tls)) => {
                self.wire = Some(Wire::Tls(Box::new(tls)));
                Ok(())
            }
            Ok(Err(why)) => Err(self.failed(UnansweredKind::Broken, why)),
            Err(_) => Err(self.failed(UnansweredKind::TimedOut, "TLS did not begin in time")),
        }
    }

    fn secured(&self) -> bool {
        matches!(self.wire, Some(Wire::Tls(_)))
    }

    async fn close(&mut self) {
        if let Some(mut wire) = mem::take(&mut self.wire) {
            let _ = wire.shutdown().await;
        }
    }
}
