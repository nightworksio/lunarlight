//! What every adapter that makes connections does, over a real other end.
//!
//! A connection's promises are about two ends: what one read and what the
//! other sent, whether bytes waited unread when TLS began, what a close
//! carried. No fake shows them, so a suite here is run against an adapter
//! and the other end its own test supplies, a [`StreamPeer`] or a
//! [`SocketPeer`]: a server on loopback that keeps a script, step by step,
//! and says afterwards whether it heard what the script expects.
//!
//! Where the adapter connects to addresses, the peer gives each case a
//! place whose host is a name no resolver answers for, held to the
//! server's address, so every case also shows that a connection held to
//! addresses looks no name up. An adapter whose host looks names up
//! itself refuses every connection held to addresses, so its peer gives a
//! name that leads to the server, held to nothing.

use lunarlight_http::{Credential, UnansweredKind};
use lunarlight_port::{Boxed, poll_once};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{Dial, Dialer, Handshake, Received, Stream, WebSocket, WebSockets};

use super::{Failure, ensure};

/// What the other end of a stream does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// It sends these bytes, in one write.
    Sends(Vec<u8>),
    /// It reads exactly as many bytes as these, and fails where they differ.
    Hears(Vec<u8>),
    /// It turns a connection that opened plain to TLS, as the server. A
    /// connection served with TLS from its first byte is TLS already.
    Tls,
    /// It waits a while, long enough that a read begun before is still
    /// waiting when it is given up on.
    Pauses,
    /// It closes the connection.
    Closes,
}

/// The other end of the connections a [`stream_conformance`] case makes.
pub trait StreamPeer: Sync {
    /// The adapter under test.
    type Dialer: Dialer;

    /// The adapter.
    fn dialer(&self) -> &Self::Dialer;

    /// A server that keeps `script` with the one connection made to it, TLS
    /// from its first byte where `tls`, with a certificate for the dial's
    /// host that the adapter trusts; the dial that reaches it, held to its
    /// address where the adapter connects to addresses; and what the server
    /// says once the script is done or it heard anything else.
    fn serve(&self, script: Vec<Said>, tls: bool) -> (Dial, Boxed<'static, Result<(), Failure>>);
}

crate::suite! {
    /// What every [`Dialer`] and the [`Stream`]s it makes do: bytes go
    /// both ways and a closed connection reads nothing; TLS from the first
    /// byte and TLS turned on in place are each said and checked, and turn
    /// once; TLS that fails to begin, as it begins or at the first write
    /// over it, secures nothing; bytes received
    /// before TLS began are never read as if they came over it; a read
    /// given up on loses nothing; a dial held to no address reaches
    /// nothing; one that writes a secret bound to other hosts is refused as
    /// misdirected; and no secret is written before the stream is secured,
    /// unless its dial allows cleartext.
    pub fn stream_conformance<P: StreamPeer>:
        bytes_go_both_ways_and_a_closed_connection_reads_nothing,
        tls_from_the_first_byte_is_said_and_turns_no_more,
        a_connection_turned_to_tls_says_so_and_turns_once,
        tls_that_fails_to_begin_secures_nothing,
        bytes_received_before_tls_are_never_read_as_if_over_it,
        a_read_given_up_on_loses_nothing,
        a_dial_held_to_no_address_reaches_nothing,
        a_dial_that_writes_a_secret_bound_elsewhere_reaches_nothing,
        no_secret_is_written_before_the_stream_is_secured,
}

/// `text` as bytes.
fn bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// Reads from `stream` until `expected` has come, or fails saying what
/// came instead.
async fn reads<S: Stream + ?Sized>(stream: &mut S, expected: &str) -> Result<(), Failure> {
    let mut got = Vec::new();
    let mut buffer = [0; 64];
    while got.len() < expected.len() {
        let read = stream.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        got.extend(buffer.get(..read).unwrap_or_default());
    }
    ensure(
        got == expected.as_bytes(),
        &format!(
            "{expected:?} was sent, and {:?} read",
            String::from_utf8_lossy(&got)
        ),
    )
}

async fn bytes_go_both_ways_and_a_closed_connection_reads_nothing<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("hello\r\n")),
        Said::Hears(bytes("ehlo\r\n")),
        Said::Sends(bytes("ok\r\n")),
        Said::Closes,
    ];
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial).await?;
    ensure(!stream.secured(), "a plain connection says it is secured")?;
    reads(&mut stream, "hello\r\n").await?;
    stream.write(SecretText::plain("ehlo\r\n")).await?;
    reads(&mut stream, "ok\r\n").await?;
    let mut buffer = [0; 8];
    let after = stream.read(&mut buffer).await?;
    ensure(after == 0, "a connection the other side closed read more")?;
    stream.close().await;
    served.await
}

async fn tls_from_the_first_byte_is_said_and_turns_no_more<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("secured\r\n")),
        Said::Hears(bytes("thanks\r\n")),
        Said::Closes,
    ];
    let (dial, served) = peer.serve(script, true);
    ensure(dial.opens_secured(), "the peer's dial for TLS is plain")?;
    let mut stream = peer.dialer().dial(dial).await?;
    ensure(stream.secured(), "TLS from the first byte is not said")?;
    reads(&mut stream, "secured\r\n").await?;
    ensure(
        stream.start_tls().await.is_err(),
        "a secured connection was turned to TLS again",
    )?;
    stream.write(SecretText::plain("thanks\r\n")).await?;
    stream.close().await;
    served.await
}

async fn a_connection_turned_to_tls_says_so_and_turns_once<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("ready\r\n")),
        Said::Tls,
        Said::Hears(bytes("AUTH hunter2\r\n")),
        Said::Sends(bytes("235\r\n")),
        Said::Closes,
    ];
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial).await?;
    reads(&mut stream, "ready\r\n").await?;
    stream.start_tls().await?;
    ensure(
        stream.secured(),
        "a connection turned to TLS does not say so",
    )?;
    ensure(
        stream.start_tls().await.is_err(),
        "a connection was turned to TLS twice",
    )?;
    let login = SecretText::plain("AUTH ")
        .and_secret(Secret::new("hunter2"))
        .and("\r\n");
    stream.write(login).await?;
    reads(&mut stream, "235\r\n").await?;
    stream.close().await;
    served.await
}

/// A server that answers TLS with text: the stream is not secured, so a
/// secret is not written over it, and it reads nothing more.
///
/// TLS may fail as it begins, or at the first read or write over it where
/// the adapter's platform agrees it then, as a Worker's does: `start_tls`
/// is answered before the handshake has failed, and the write that waits
/// on the handshake fails with it. Either way nothing goes out but over
/// TLS. Where it failed as it began, the stream says it is not secured and
/// refuses the secret itself.
async fn tls_that_fails_to_begin_secures_nothing<P: StreamPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("ready\r\n")),
        Said::Pauses,
        Said::Sends(bytes("this is no TLS\r\n")),
        Said::Closes,
    ];
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial).await?;
    reads(&mut stream, "ready\r\n").await?;
    let failed_as_it_began = stream.start_tls().await.is_err();
    ensure(
        !(failed_as_it_began && stream.secured()),
        "a connection whose TLS failed says it is secured",
    )?;
    let secret = SecretText::secret(Secret::new("hunter2")).and("\r\n");
    let written = stream.write(secret).await;
    let unwritten = match written {
        Ok(()) => false,
        Err(error) => !failed_as_it_began || error.unanswered() == UnansweredKind::Refused,
    };
    ensure(
        unwritten,
        "a secret was written over a connection whose TLS failed",
    )?;
    let mut buffer = [0; 16];
    ensure(
        !matches!(stream.read(&mut buffer).await, Ok(read) if read > 0),
        "a connection whose TLS failed read on",
    )?;
    stream.close().await;
    // The server heard the client's hello where it scripted nothing: what
    // it says is no part of this case.
    drop(served);
    Ok(())
}

/// RFC 3207 §6: what a server, or one in between, sent after its answer to
/// `STARTTLS` and before TLS began is not to be read as if it came over
/// TLS. The bytes come in one write with the answer, and the answer alone
/// is read.
async fn bytes_received_before_tls_are_never_read_as_if_over_it<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("ready\r\n250 injected\r\n")),
        Said::Tls,
        Said::Sends(bytes("secured\r\n")),
        Said::Closes,
    ];
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial).await?;
    let mut answer = [0; 7];
    let mut read = 0;
    while read < answer.len() {
        let rest = answer.get_mut(read..).unwrap_or_default();
        let more = stream.read(rest).await?;
        ensure(more > 0, "the answer to STARTTLS was cut short")?;
        read = read.saturating_add(more);
    }
    if stream.start_tls().await.is_ok() {
        let mut buffer = [0; 64];
        let next = stream.read(&mut buffer).await.unwrap_or(0);
        let next = buffer.get(..next).unwrap_or_default();
        ensure(
            !next.starts_with(b"250 injected"),
            "bytes sent before TLS began were read as if they came over it",
        )?;
    }
    stream.close().await;
    // The server's TLS meets the client's refusal: what it says is no
    // part of this case.
    drop(served);
    Ok(())
}

async fn a_read_given_up_on_loses_nothing<P: StreamPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![Said::Pauses, Said::Sends(bytes("late\r\n")), Said::Closes];
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial).await?;
    let mut buffer = [0; 16];
    let early = poll_once(stream.read(&mut buffer));
    ensure(
        early.is_pending(),
        "a read answered before anything was sent",
    )?;
    reads(&mut stream, "late\r\n").await?;
    stream.close().await;
    served.await
}

async fn a_dial_held_to_no_address_reaches_nothing<P: StreamPeer>(peer: &P) -> Result<(), Failure> {
    let (mut dial, served) = peer.serve(vec![Said::Closes], false);
    dial.addresses = Some(Vec::new());
    let refused = peer.dialer().dial(dial).await;
    drop(served);
    ensure(
        refused.is_err(),
        "a dial held to no address reached something",
    )
}

async fn a_dial_that_writes_a_secret_bound_elsewhere_reaches_nothing<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let (dial, served) = peer.serve(vec![Said::Closes], false);
    let secret: Secret<String> = Secret::new("hunter2");
    let elsewhere = secret.only_to(["elsewhere.invalid"])?;
    let refused = peer.dialer().dial(dial.writing(&elsewhere)).await;
    drop(served);
    ensure(
        refused.is_err_and(|error| error.misdirected().is_some()),
        "a dial that writes a secret bound to another host was not refused for it",
    )
}

async fn no_secret_is_written_before_the_stream_is_secured<P: StreamPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Said::Sends(bytes("ready\r\n")),
        Said::Hears(bytes("plain\r\n")),
        Said::Sends(bytes("ok\r\n")),
        Said::Hears(bytes("hunter2\r\n")),
        Said::Closes,
    ];
    let secret = || SecretText::secret(Secret::new("hunter2")).and("\r\n");
    let (dial, served) = peer.serve(script.clone(), false);
    let mut stream = peer.dialer().dial(dial).await?;
    reads(&mut stream, "ready\r\n").await?;
    let refused = stream.write(secret()).await;
    ensure(
        refused.is_err_and(|error| error.unanswered() == UnansweredKind::Refused),
        "a secret was written before the stream was secured",
    )?;
    stream.write(SecretText::plain("plain\r\n")).await?;
    reads(&mut stream, "ok\r\n").await?;
    stream.close().await;
    drop(served);
    let (dial, served) = peer.serve(script, false);
    let mut stream = peer.dialer().dial(dial.cleartext_allowed()).await?;
    reads(&mut stream, "ready\r\n").await?;
    stream.write(SecretText::plain("plain\r\n")).await?;
    reads(&mut stream, "ok\r\n").await?;
    stream.write(secret()).await?;
    stream.close().await;
    served.await
}

/// What the other end of a WebSocket does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acts {
    /// It answers the handshake with this status and nothing more, in place
    /// of its acceptance, as a redirect does.
    Answers(u16),
    /// It accepts the handshake only where it carries this header with this
    /// value, and answers `400` otherwise.
    Checks(String, String),
    /// It sends a text message, or a binary one.
    Sends(Received),
    /// It sends a ping.
    Pings,
    /// It reads the next message, a pong as [`Received::Heard`], and fails
    /// where it differs.
    Hears(Received),
    /// It waits a while, long enough that a receive begun before is still
    /// waiting when it is given up on.
    Pauses,
    /// It closes with this code.
    Closes(u16),
}

/// The other end of the sockets a [`websocket_conformance`] case opens.
pub trait SocketPeer: Sync {
    /// The adapter under test.
    type Sockets: WebSockets;

    /// The adapter.
    fn sockets(&self) -> &Self::Sockets;

    /// A server that keeps `script` with the one socket opened to it, over
    /// TLS whose certificate the adapter trusts; the handshake that reaches
    /// it, a `wss:` URL held to its address where the adapter connects to
    /// addresses; and what the server says once the script is done or it
    /// heard anything else.
    fn serve(&self, script: Vec<Acts>) -> (Handshake, Boxed<'static, Result<(), Failure>>);
}

crate::suite! {
    /// What every [`WebSockets`] and the [`WebSocket`]s it opens do:
    /// messages go both ways and a close carries its code, each way; a ping
    /// is heard and answered; a message longer than the handshake allows
    /// closes the socket with `1009`; a redirect is refused, with its
    /// status; a receive given up on loses nothing; and the handshake's
    /// headers are sent.
    pub fn websocket_conformance<P: SocketPeer>:
        messages_go_both_ways_and_a_close_carries_its_code,
        a_close_sent_carries_its_code,
        a_ping_is_heard_and_answered,
        a_message_longer_than_allowed_closes_with_1009,
        a_redirect_is_refused_with_its_status,
        a_receive_given_up_on_loses_nothing,
        the_handshake_s_headers_are_sent,
}

/// Fails unless `received` is `expected`.
fn received(received: &Received, expected: &Received) -> Result<(), Failure> {
    ensure(
        received == expected,
        &format!("{expected:?} was sent, and {received:?} received"),
    )
}

async fn messages_go_both_ways_and_a_close_carries_its_code<P: SocketPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![
        Acts::Sends(Received::Text("hello".to_owned())),
        Acts::Hears(Received::Text("hi".to_owned())),
        Acts::Sends(Received::Binary(vec![1, 2, 3])),
        Acts::Hears(Received::Binary(vec![4])),
        Acts::Closes(4000),
    ];
    let (handshake, served) = peer.serve(script);
    let mut socket = peer.sockets().open(handshake).await?;
    received(
        &socket.receive().await?,
        &Received::Text("hello".to_owned()),
    )?;
    socket.send(SecretText::plain("hi")).await?;
    received(&socket.receive().await?, &Received::Binary(vec![1, 2, 3]))?;
    socket.send_binary(vec![4]).await?;
    received(&socket.receive().await?, &Received::Closed(Some(4000)))?;
    served.await
}

async fn a_close_sent_carries_its_code<P: SocketPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![
        Acts::Sends(Received::Text("ready".to_owned())),
        Acts::Hears(Received::Closed(Some(4200))),
    ];
    let (handshake, served) = peer.serve(script);
    let mut socket = peer.sockets().open(handshake).await?;
    received(
        &socket.receive().await?,
        &Received::Text("ready".to_owned()),
    )?;
    socket.close(4200).await;
    served.await
}

async fn a_ping_is_heard_and_answered<P: SocketPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![
        Acts::Pings,
        Acts::Hears(Received::Heard),
        Acts::Sends(Received::Text("pong heard".to_owned())),
        Acts::Closes(1000),
    ];
    let (handshake, served) = peer.serve(script);
    let mut socket = peer.sockets().open(handshake).await?;
    received(&socket.receive().await?, &Received::Heard)?;
    let next = socket.receive().await?;
    received(&next, &Received::Text("pong heard".to_owned()))?;
    received(&socket.receive().await?, &Received::Closed(Some(1000)))?;
    served.await
}

async fn a_message_longer_than_allowed_closes_with_1009<P: SocketPeer>(
    peer: &P,
) -> Result<(), Failure> {
    let script = vec![Acts::Sends(Received::Text("x".repeat(64)))];
    let (handshake, served) = peer.serve(script);
    let mut socket = peer.sockets().open(handshake.at_most(16)).await?;
    let answer = socket.receive().await;
    drop(served);
    ensure(
        matches!(answer, Ok(Received::Closed(Some(1009)))),
        &format!("a message too long to take was received as {answer:?}"),
    )
}

async fn a_redirect_is_refused_with_its_status<P: SocketPeer>(peer: &P) -> Result<(), Failure> {
    let (handshake, served) = peer.serve(vec![Acts::Answers(301)]);
    let refused = peer.sockets().open(handshake).await;
    drop(served);
    let Err(error) = refused else {
        return Err(Failure::new(
            "a redirect answering a handshake was followed",
        ));
    };
    ensure(
        error.to_string().contains("301"),
        &format!("a redirect was refused without its status: {error}"),
    )
}

async fn a_receive_given_up_on_loses_nothing<P: SocketPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![
        Acts::Pauses,
        Acts::Sends(Received::Text("late".to_owned())),
        Acts::Closes(1000),
    ];
    let (handshake, served) = peer.serve(script);
    let mut socket = peer.sockets().open(handshake).await?;
    let early = poll_once(socket.receive());
    ensure(
        early.is_pending(),
        "a receive answered before anything was sent",
    )?;
    received(&socket.receive().await?, &Received::Text("late".to_owned()))?;
    received(&socket.receive().await?, &Received::Closed(Some(1000)))?;
    served.await
}

async fn the_handshake_s_headers_are_sent<P: SocketPeer>(peer: &P) -> Result<(), Failure> {
    let script = vec![
        Acts::Checks("authorization".to_owned(), "Bot t-1".to_owned()),
        Acts::Closes(1000),
    ];
    let (handshake, served) = peer.serve(script);
    let token = Credential::new(Secret::new("t-1".to_owned()))?.under("Bot");
    let mut socket = peer
        .sockets()
        .open(handshake.header("authorization", token))
        .await?;
    received(&socket.receive().await?, &Received::Closed(Some(1000)))?;
    served.await
}

#[cfg(test)]
mod tests;
