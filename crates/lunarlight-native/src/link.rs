//! What a connection's bytes travel over before any TLS of its own: a
//! socket, or TLS to the proxy that tunnels it; and a tunnel through a
//! proxy, as HTTP's `CONNECT` asks for one.
//!
//! Which proxy, and what it is told of who asks, are [`Proxies`]'. Who asks
//! is a secret, so it is sent to a proxy reached over TLS once that is up;
//! a proxy reached in the clear is told it only where the policy sends it
//! in the clear, and [`Proxies`] gives one no credential otherwise.
//!
//! [`Proxies`]: crate::Proxies

use std::error::Error;
use std::fmt;
use std::future::poll_fn;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use lunarlight_http::UnconnectedKind;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt as _, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use zeroize::Zeroizing;

use crate::head::Head;
use crate::proxy::Proxied;

/// A socket to the host, or to the proxy that tunnels to it in the clear;
/// or TLS to a proxy reached over TLS, with the tunnel inside it. Neither
/// reads ahead of what is asked of it but for TLS's own records, so a
/// protocol that turns to TLS in place finds what the host sent after its
/// turn where the host left it.
pub struct Link(Carried);

enum Carried {
    Socket(TcpStream),
    Proxied(Box<TlsStream<TcpStream>>),
}

impl Link {
    /// Whether the other side sent bytes that wait unread now, without
    /// waiting for any. On a socket they are peeked at and stay; through a
    /// proxy reached over TLS one is read, which only a link that is given
    /// up on for it may do.
    pub async fn waiting(&mut self) -> bool {
        poll_fn(|context| {
            let mut one = [0; 1];
            let mut one = ReadBuf::new(&mut one);
            Poll::Ready(match &mut self.0 {
                Carried::Socket(socket) => {
                    matches!(socket.poll_peek(context, &mut one), Poll::Ready(Ok(count)) if count > 0)
                }
                Carried::Proxied(tls) => {
                    let read = Pin::new(tls).poll_read(context, &mut one);
                    matches!(read, Poll::Ready(Ok(()))) && !one.filled().is_empty()
                }
            })
        })
        .await
    }
}

/// A socket straight to the host.
impl From<TcpStream> for Link {
    fn from(socket: TcpStream) -> Self {
        Self(Carried::Socket(socket))
    }
}

/// Which it is, and nothing it carries.
impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let proxied = matches!(self.0, Carried::Proxied(_));
        f.debug_struct("Link")
            .field("secured_to_a_proxy", &proxied)
            .finish_non_exhaustive()
    }
}

impl AsyncRead for Link {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut self.get_mut().0 {
            Carried::Socket(socket) => Pin::new(socket).poll_read(context, buffer),
            Carried::Proxied(tls) => Pin::new(tls).poll_read(context, buffer),
        }
    }
}

impl AsyncWrite for Link {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        match &mut self.get_mut().0 {
            Carried::Socket(socket) => Pin::new(socket).poll_write(context, buffer),
            Carried::Proxied(tls) => Pin::new(tls).poll_write(context, buffer),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.get_mut().0 {
            Carried::Socket(socket) => Pin::new(socket).poll_flush(context),
            Carried::Proxied(tls) => Pin::new(tls).poll_flush(context),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.get_mut().0 {
            Carried::Socket(socket) => Pin::new(socket).poll_shutdown(context),
            Carried::Proxied(tls) => Pin::new(tls).poll_shutdown(context),
        }
    }
}

/// TLS over `socket` with `host`, checked by `tls` for that name.
///
/// # Errors
///
/// Where `host` is no name or address TLS can check, or TLS is not agreed.
pub async fn secure<S: AsyncRead + AsyncWrite + Unpin>(
    tls: &TlsConnector,
    host: &str,
    socket: S,
) -> io::Result<TlsStream<S>> {
    let name = ServerName::try_from(host.to_owned())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?;
    tls.connect(name, socket).await
}

impl Proxied {
    /// A connection to `target`, a host and a port as `CONNECT` names
    /// them, tunnelled through this proxy: over TLS with it, checked by
    /// `tls` for its name, where it is reached over TLS, and in the clear
    /// otherwise, who asks told it where [`Proxies`](crate::Proxies) gave
    /// it a credential. `tls` is the proxy's own (`Accepting::proxy_of`),
    /// never the host's: a proxy is not checked against the host's pins,
    /// nor shown the host's identity. The host's own TLS runs inside.
    ///
    /// # Errors
    ///
    /// Where the proxy cannot be reached, TLS with it is not agreed, or it
    /// answers the tunnel with no `2xx`, whose status the error says.
    pub async fn tunnel(&self, tls: &TlsConnector, target: &str) -> io::Result<Link> {
        let socket = TcpStream::connect((self.host(), self.port())).await?;
        let mut link = if self.secured() {
            let secured = secure(tls, self.host(), socket)
                .await
                .map_err(|why| io::Error::other(Unagreed(why)))?;
            Link(Carried::Proxied(Box::new(secured)))
        } else {
            Link::from(socket)
        };
        let mut asked = Zeroizing::new(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n"));
        if let Some(authorization) = self.authorization() {
            asked.push_str("Proxy-Authorization: ");
            asked.push_str(&authorization.expose());
            asked.push_str("\r\n");
        }
        asked.push_str("\r\n");
        link.write_all(asked.as_bytes()).await?;
        link.flush().await?;
        // Read a byte at a time, so that nothing the tunnelled host sends
        // after the answer is taken.
        let answer = Head::read(&mut link).await?;
        if answer.status() / 100 == 2 {
            Ok(link)
        } else {
            Err(io::Error::other(format!(
                "the proxy answered the tunnel with {}",
                answer.status()
            )))
        }
    }
}

/// TLS a proxy did not agree, with why kept, so that [`unconnected`] finds a
/// certificate that was refused in it.
#[derive(Debug)]
struct Unagreed(io::Error);

impl fmt::Display for Unagreed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TLS with the proxy could not be agreed: {}", self.0)
    }
}

impl Error for Unagreed {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

/// Why no connection was made, where `error` is what the connecting ended
/// with: the certificate the host or a proxy showed was refused, its time ran
/// out, or anything else. Every cause of the error is asked, an
/// [`io::Error`]'s own among them, which its `source` passes over.
///
/// For an adapter, whose client tells an error and not its kind.
#[must_use]
pub fn unconnected(error: &(dyn Error + 'static)) -> UnconnectedKind {
    let mut next = Some(error);
    while let Some(error) = next {
        if let Some(rustls::Error::InvalidCertificate(_)) = error.downcast_ref() {
            return UnconnectedKind::Untrusted;
        }
        let Some(io) = error.downcast_ref::<io::Error>() else {
            next = error.source();
            continue;
        };
        if io.kind() == io::ErrorKind::TimedOut {
            return UnconnectedKind::TimedOut;
        }
        next = io.get_ref().map(|held| -> &(dyn Error + 'static) { held });
    }
    UnconnectedKind::Other
}

#[cfg(test)]
mod tests;
