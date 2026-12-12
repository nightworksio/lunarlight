//! A stream's close, as the other end hears it: the connection ends while
//! the stream is still held, and over TLS it ends with TLS's own close, so
//! the other end can tell a close from a connection cut short.

use std::io;
use std::time::Duration;

use lunarlight_egress_tokio::Native;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer as _, Stream as _};
use tokio::io::AsyncReadExt as _;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::peer::{listening, served};

/// How long the other end waits to hear the connection end. A close that
/// ends nothing is a failure within it, and no test that waits forever.
const HEARD_WITHIN: Duration = Duration::from_secs(10);

/// What the other end read up to the connection's end, or why its reading
/// ended otherwise: over TLS, a connection that ends without TLS's close is
/// an error.
fn heard_to_the_end(tls: bool) -> (Dial, JoinHandle<io::Result<Vec<u8>>>, Native) {
    let served = served();
    let native = Native::new(&served.policy).unwrap();
    let (listener, dial) = listening(tls);
    let acceptor = served.acceptor;
    let task = tokio::spawn(async move {
        let listener = TcpListener::from_std(listener)?;
        let (mut socket, _) = listener.accept().await?;
        let mut read = Vec::new();
        if tls {
            acceptor
                .accept(socket)
                .await?
                .read_to_end(&mut read)
                .await?;
        } else {
            socket.read_to_end(&mut read).await?;
        }
        Ok(read)
    });
    (dial, task, native)
}

#[tokio::test]
async fn a_close_ends_the_connection_while_the_stream_is_held() {
    for tls in [false, true] {
        let (dial, heard, native) = heard_to_the_end(tls);
        let mut stream = native.dial(dial).await.unwrap();
        stream.write(SecretText::plain("bye")).await.unwrap();
        stream.close().await;
        let heard = tokio::time::timeout(HEARD_WITHIN, heard)
            .await
            .unwrap_or_else(|_| panic!("the close was not heard, over TLS: {tls}"))
            .unwrap();
        assert_eq!(
            heard.map_err(|error| error.to_string()).as_deref(),
            Ok(&b"bye"[..]),
            "over TLS: {tls}"
        );
        drop(stream);
    }
}
