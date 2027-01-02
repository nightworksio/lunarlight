//! One WebSocket, over a connection of this crate's own: its handshake, and the
//! loop around `lunarlight_socket`'s [`Session`], which holds the protocol.
//!
//! Every write goes through the session's queue of whole frames, each written
//! from where the last write stopped: a send or a receive given up on halfway
//! leaves the rest of its frame to the next, so no frame is ever cut into by
//! another.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_crypto::Hash;
use lunarlight_encoding::encode_base64;
use lunarlight_http::UnansweredKind;
use lunarlight_native::{Carrying, Head};
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Handshake, Place, Received, Session, SocketError, Step, WebSocket};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use zeroize::Zeroizing;

use crate::native::TokioDialer;
use crate::wire::Wire;

/// What RFC 6455 has a server join to the client's key before it hashes
/// it, so only a server that read the handshake as a WebSocket's answers
/// it.
const ACCEPTED: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Where the random bytes a socket masks its frames with come from.
pub(crate) type Draws = Arc<dyn Random + Send>;

/// A WebSocket over tokio: the loop around a client's session.
pub(crate) struct NativeSocket {
    wire: Wire,
    session: Session,
}

/// The answer a server that read `key` as a WebSocket's gives in
/// `Sec-WebSocket-Accept` (RFC 6455 §4.2.2).
fn accepted(key: &str) -> String {
    encode_base64(&Hash::Sha1.digest(format!("{key}{ACCEPTED}").as_bytes()))
}

/// The handshake's request: the protocol's own headers, the sub-protocols
/// offered and the caller's headers, in a buffer that is wiped, or why it
/// cannot be sent, as the handshake says.
fn request(handshake: &Handshake, at: &Place, key: &str) -> Result<Zeroizing<String>, String> {
    if let Some(why) = handshake.unsendable() {
        return Err(why);
    }
    let mut asked = Zeroizing::new(String::with_capacity(512));
    for piece in [
        "GET ",
        at.target(),
        " HTTP/1.1\r\nHost: ",
        at.authority(),
        "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ",
        key,
        "\r\nSec-WebSocket-Version: 13\r\n",
    ] {
        asked.push_str(piece);
    }
    if !handshake.protocols.is_empty() {
        asked.push_str("Sec-WebSocket-Protocol: ");
        asked.push_str(&handshake.protocols.join(", "));
        asked.push_str("\r\n");
    }
    for (name, value) in &handshake.headers {
        let value = value.expose();
        asked.push_str(name);
        asked.push_str(": ");
        asked.push_str(&value);
        asked.push_str("\r\n");
    }
    asked.push_str("\r\n");
    Ok(asked)
}

/// Why a server's acceptance of the handshake is no WebSocket's, where it
/// is not one: it upgrades to a WebSocket, answers the key, chooses a
/// sub-protocol that was offered where any was, as `handshake` says, and
/// agrees no extension.
fn unaccepted(answer: &Head, key: &str, handshake: &Handshake) -> Option<&'static str> {
    let upgraded = answer
        .values("upgrade")
        .any(|value| value.eq_ignore_ascii_case("websocket"));
    let connection = answer.values("connection").any(|value| {
        value
            .split(',')
            .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
    });
    if !upgraded || !connection {
        return Some("it did not upgrade the connection to a WebSocket");
    }
    // Exactly one, as two sub-protocols are refused: an answer no server
    // writes is not read as the first of its fields.
    let accepts: Vec<&str> = answer.values("sec-websocket-accept").collect();
    if accepts != [accepted(key).as_str()] {
        return Some("it did not answer the handshake's key");
    }
    let chosen: Vec<&str> = answer.values("sec-websocket-protocol").collect();
    if let Some(why) = handshake.unchosen(&chosen) {
        return Some(why);
    }
    if answer.has("sec-websocket-extensions") {
        return Some("it agreed an extension none was offered");
    }
    None
}

/// The socket `handshake` asks for, over a connection dialed as a stream is
/// and held to the same addresses. `connected` is told once there is one, for
/// whoever gives the opening up to tell what was never sent.
pub(crate) async fn open(
    native: &TokioDialer,
    handshake: &Handshake,
    connected: &AtomicBool,
) -> Result<NativeSocket, SocketError> {
    let place_of = &handshake.url;
    let refused = |why: String| SocketError::new(UnansweredKind::Refused, place_of, why);
    let broken = |why: String| SocketError::new(UnansweredKind::Broken, place_of, why);
    let at = handshake.place().map_err(|why| refused(why.to_string()))?;
    let (dial, carrying) = if at.secured() {
        (Dial::tls(at.host(), at.port()), Carrying::Https)
    } else {
        (Dial::plain(at.host(), at.port()), Carrying::Http)
    };
    let mut dial = dial.map_err(|why| refused(why.to_string()))?;
    dial.addresses.clone_from(&handshake.addresses);
    let draws = native.draws();
    let mut nonce = Zeroizing::new([0; 16]);
    draws
        .fill(nonce.as_mut_slice())
        .map_err(|why| broken(why.to_string()))?;
    let key = encode_base64(nonce.as_slice());
    let asked = request(handshake, &at, &key).map_err(refused)?;
    // The caller's one wait is for the connection and the answer together.
    let mut wire = native.opened(&dial, &dial.place(), carrying).await?;
    connected.store(true, Ordering::Relaxed);
    let written = async {
        wire.write_all(asked.as_bytes()).await?;
        wire.flush().await
    };
    written.await.map_err(|error| broken(error.to_string()))?;
    drop(asked);
    // Read a byte at a time, so the first frame, which may follow at once,
    // is left for the frames to read.
    let answer = Head::read(&mut wire)
        .await
        .map_err(|error| broken(error.to_string()))?;
    match answer.status() {
        101 => {}
        status @ 300..=399 => {
            return Err(refused(format!(
                "it answered the handshake with {status}, a redirect, which is not followed"
            )));
        }
        status => return Err(refused(format!("it answered the handshake with {status}"))),
    }
    if let Some(why) = unaccepted(&answer, &key, handshake) {
        return Err(broken(why.to_owned()));
    }
    let place = handshake.url.clone();
    Ok(NativeSocket {
        wire,
        session: Session::client(handshake.most, place, draws),
    })
}

impl NativeSocket {
    /// Writes what was given up on before anything joins it, so a caller that
    /// tries again against a server that reads nothing leaves one message to
    /// wait and not one for each time it tried.
    async fn ready(&mut self) -> Result<(), SocketError> {
        if self.session.unwritten().is_some() {
            self.drain().await?;
        }
        Ok(())
    }

    /// Writes every frame the session holds, each from where the last write
    /// stopped.
    async fn drain(&mut self) -> Result<(), SocketError> {
        while let Some(rest) = self.session.unwritten() {
            let written = self.wire.write(rest).await;
            let count = written.map_err(|error| self.session.unwritable(error))?;
            self.session.written(count)?;
        }
        let flushed = self.wire.flush().await;
        flushed.map_err(|error| self.session.unwritable(error))?;
        self.session.flushed();
        Ok(())
    }
}

impl WebSocket for NativeSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), SocketError> {
        self.ready().await?;
        self.session.send(&text)?;
        self.drain().await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
        self.ready().await?;
        self.session.send_binary(bytes)?;
        self.drain().await
    }

    async fn receive(&mut self) -> Result<Received, SocketError> {
        loop {
            match self.session.step() {
                Step::Done(received) => return received,
                // What a write that failed means for the receive is the
                // session's to say, at the next step.
                Step::Write => {
                    let _ = self.drain().await;
                }
                Step::Read => {
                    let read = self.wire.read(self.session.space()).await;
                    match read.map_err(|error| self.session.failed(error))? {
                        0 => return Err(self.session.ended()),
                        count => self.session.filled(count),
                    }
                }
            }
        }
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        self.ready().await?;
        self.session.ping()?;
        self.drain().await.map(|()| true)
    }

    async fn close(&mut self, code: u16) {
        self.session.close(code);
        let _ = self.drain().await;
    }
}

#[cfg(test)]
mod tests;
