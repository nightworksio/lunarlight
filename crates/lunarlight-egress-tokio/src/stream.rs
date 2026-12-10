//! One stream: bytes both ways, and TLS turned on in place.

use std::future::poll_fn;
use std::mem;
use std::task::Poll;
use std::time::Duration;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Stream};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, ReadBuf};
use tokio_rustls::TlsConnector;

use crate::native::secure;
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

    fn failed(&self, unanswered: UnansweredKind, why: impl std::fmt::Display) -> HttpError {
        HttpError::new(unanswered, &self.place, why.to_string())
    }

    /// The wire, or why there is none: an upgrade that failed took it.
    fn wire(&mut self) -> Result<&mut Wire, HttpError> {
        let gone = self.failed(UnansweredKind::Broken, "it was lost as TLS began");
        self.wire.as_mut().ok_or(gone)
    }
}

impl Stream for NativeStream {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        let read = self.wire()?.read(buffer).await;
        read.map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        // The only place the secrets in `text` are written out, into a
        // buffer that is wiped when it is dropped.
        let bytes = text.expose();
        let wire = self.wire()?;
        let written = match wire.write_all(bytes.as_bytes()).await {
            Ok(()) => wire.flush().await,
            Err(error) => Err(error),
        };
        written.map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        let socket = match self.wire.take() {
            Some(Wire::Plain(socket)) => socket,
            other => {
                self.wire = other;
                return Err(self.failed(UnansweredKind::Refused, "it is secured already"));
            }
        };
        // What the other side sent beyond what was read would be read as
        // if it came over TLS (RFC 3207 §6), so none may be waiting.
        let mut peeked = [0; 1];
        let mut peeked = ReadBuf::new(&mut peeked);
        let waiting = poll_fn(|context| {
            Poll::Ready(match socket.poll_peek(context, &mut peeked) {
                Poll::Ready(Ok(count)) => count > 0,
                Poll::Ready(Err(_)) | Poll::Pending => false,
            })
        })
        .await;
        if waiting {
            return Err(self.failed(
                UnansweredKind::Broken,
                "more was received than was read before TLS began",
            ));
        }
        let secured =
            tokio::time::timeout(self.connect, secure(&self.tls, &self.host, socket)).await;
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
