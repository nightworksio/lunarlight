//! A stream's close, as the other end hears it: the connection ends while
//! the stream is still held, and over TLS it ends with TLS's own close, so
//! the other end can tell a close from a connection cut short.

use std::io;

use lunarlight_egress_tokio::TokioDialer;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{Dial, Dialer as _, Stream as _};
use tokio::io::AsyncReadExt as _;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::peer::{in_time, listening, served};

/// What the other end read up to the connection's end, or why its reading
/// ended otherwise: over TLS, a connection that ends without TLS's close is
/// an error.
fn heard_to_the_end(tls: bool) -> (Dial, JoinHandle<io::Result<Vec<u8>>>, TokioDialer) {
    let served = served();
    let native = TokioDialer::new(&served.policy).unwrap();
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

/// A dial made without a policy in front of it is held to its secrets too.
#[tokio::test]
async fn a_dial_that_would_take_a_secret_elsewhere_is_never_made() {
    let native = TokioDialer::new(&served().policy).unwrap();
    let (listener, dial) = listening(false);
    let password: Secret<String> = Secret::named("SMTP_PASSWORD", "pass-4f9a");
    let password = password.only_to(["mail.example"]).unwrap();
    let refused = native.dial(dial.writing(&password)).await.err().unwrap();
    let why = refused.misdirected().unwrap();
    assert_eq!(why.secret(), Some("SMTP_PASSWORD"));
    let reached = listener.accept().map(drop).map_err(|error| error.kind());
    assert_eq!(reached, Err(io::ErrorKind::WouldBlock));
}

#[tokio::test]
async fn a_close_ends_the_connection_while_the_stream_is_held() {
    for tls in [false, true] {
        let (dial, heard, native) = heard_to_the_end(tls);
        let mut stream = native.dial(dial).await.unwrap();
        stream.write(SecretText::plain("bye")).await.unwrap();
        stream.close().await;
        let heard = in_time(heard).await.unwrap();
        assert_eq!(
            heard.map_err(|error| error.to_string()).as_deref(),
            Ok(&b"bye"[..]),
            "over TLS: {tls}"
        );
        drop(stream);
    }
}
