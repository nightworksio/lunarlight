//! What a connection's bytes travel over before any TLS of its own: a
//! socket, or TLS to the proxy that tunnels it.

use std::future::poll_fn;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

/// A socket to the host, or to the proxy that tunnels to it in the clear;
/// or TLS to a proxy reached over TLS, with the tunnel inside it. Neither
/// reads ahead of what is asked of it but for TLS's own records.
pub(crate) enum Link {
    Socket(TcpStream),
    Proxied(Box<TlsStream<TcpStream>>),
}

impl Link {
    /// Whether the other side sent bytes that wait unread now, without
    /// waiting for any. On a socket they are peeked at and stay; through a
    /// proxy reached over TLS one is read, which only a link that is given
    /// up on for it may do.
    pub(crate) async fn waiting(&mut self) -> bool {
        poll_fn(|context| {
            let mut one = [0; 1];
            let mut one = ReadBuf::new(&mut one);
            Poll::Ready(match self {
                Self::Socket(socket) => {
                    matches!(socket.poll_peek(context, &mut one), Poll::Ready(Ok(count)) if count > 0)
                }
                Self::Proxied(tls) => {
                    let read = Pin::new(tls).poll_read(context, &mut one);
                    matches!(read, Poll::Ready(Ok(()))) && !one.filled().is_empty()
                }
            })
        })
        .await
    }
}

impl AsyncRead for Link {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Socket(socket) => Pin::new(socket).poll_read(context, buffer),
            Self::Proxied(tls) => Pin::new(tls).poll_read(context, buffer),
        }
    }
}

impl AsyncWrite for Link {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Socket(socket) => Pin::new(socket).poll_write(context, buffer),
            Self::Proxied(tls) => Pin::new(tls).poll_write(context, buffer),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Socket(socket) => Pin::new(socket).poll_flush(context),
            Self::Proxied(tls) => Pin::new(tls).poll_flush(context),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Socket(socket) => Pin::new(socket).poll_shutdown(context),
            Self::Proxied(tls) => Pin::new(tls).poll_shutdown(context),
        }
    }
}
