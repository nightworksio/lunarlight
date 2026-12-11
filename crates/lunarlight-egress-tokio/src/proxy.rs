//! A tunnel through a proxy, as HTTP's `CONNECT` asks for one, reached in
//! the clear or over TLS.
//!
//! Which proxy, and what it is told of who asks, are `lunarlight_native`'s
//! `Proxies`, as every native adapter reads them. Who asks is a secret, so
//! it is sent to a proxy reached over TLS alone, once that is up; a proxy
//! reached in the clear is told nothing of who asks.

use std::io;

use lunarlight_native::Proxied;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

use crate::head;
use crate::link::Link;
use crate::native::secure;

/// A connection to `target`, a host and a port as `CONNECT` names them,
/// tunnelled through `via`: over TLS with it, checked by `tls` for its
/// name, where it is reached over TLS, and in the clear otherwise. `tls`
/// is the proxy's own, never the host's: a proxy is not checked against
/// the host's pins, nor shown the host's identity.
pub(crate) async fn tunnel(via: &Proxied, tls: &TlsConnector, target: String) -> io::Result<Link> {
    let socket = TcpStream::connect((via.host(), via.port())).await?;
    let mut link = if via.secured() {
        let secured = secure(tls, via.host(), socket).await.map_err(|why| {
            io::Error::other(format!("TLS with the proxy could not be agreed: {why}"))
        })?;
        Link::Proxied(Box::new(secured))
    } else {
        Link::Socket(socket)
    };
    let mut asked = Zeroizing::new(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n"));
    if let Some(authorization) = via.authorization().filter(|_| via.secured()) {
        asked.push_str("Proxy-Authorization: ");
        asked.push_str(&authorization.expose());
        asked.push_str("\r\n");
    }
    asked.push_str("\r\n");
    link.write_all(asked.as_bytes()).await?;
    link.flush().await?;
    // Read a byte at a time, so that nothing the tunnelled host sends
    // after the answer is taken.
    let answer = head::read(&mut link).await?;
    if answer.status / 100 == 2 {
        Ok(link)
    } else {
        Err(io::Error::other(format!(
            "the proxy answered the tunnel with {}",
            answer.status
        )))
    }
}
