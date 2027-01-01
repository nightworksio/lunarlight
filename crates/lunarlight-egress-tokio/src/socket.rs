//! One WebSocket, over a connection of this crate's own, its frames read
//! and written by `lunarlight_socket::frame`.
//!
//! Every write goes through one queue of whole frames, each written from
//! where the last write stopped: a send or a receive given up on halfway
//! leaves the rest of its frame to the next, so no frame is ever cut into
//! by another. Every frame waiting there is wiped once it is written.

use std::collections::VecDeque;
use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_encoding::encode_base64;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_native::{Carrying, Head};
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;
use lunarlight_socket::frame::{Arrived, Fault, Frames, Opcode, closing, frame};
use lunarlight_socket::{Dial, Handshake, Place, Received, WebSocket};
use sha1::{Digest as _, Sha1};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use zeroize::Zeroizing;

use crate::native::Native;
use crate::wire::Wire;

/// What RFC 6455 has a server join to the client's key before it hashes
/// it, so only a server that read the handshake as a WebSocket's answers
/// it.
const ACCEPTED: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Where the random bytes a socket masks its frames with come from.
pub(crate) type Draws = Arc<dyn Random + Send>;

/// What a receive came to that is answered once what it queued is written,
/// so that a receive given up on while writing it loses nothing.
#[derive(Clone)]
enum Pending {
    Received(Received),
    Fault(Fault),
}

/// A WebSocket over tokio.
pub(crate) struct NativeSocket {
    wire: Wire,
    frames: Frames,
    outbox: VecDeque<Zeroizing<Vec<u8>>>,
    sent: usize,
    pending: Option<Pending>,
    draws: Draws,
    place: SecretText,
    /// A close was sent, so nothing more is.
    closed: bool,
    /// Nothing more is received.
    over: bool,
}

/// The answer a server that read `key` as a WebSocket's gives in
/// `Sec-WebSocket-Accept` (RFC 6455 §4.2.2).
fn accepted(key: &str) -> String {
    let mut hashed = Sha1::new();
    hashed.update(key.as_bytes());
    hashed.update(ACCEPTED.as_bytes());
    encode_base64(&hashed.finalize())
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
    native: &Native,
    handshake: &Handshake,
    connected: &AtomicBool,
) -> Result<NativeSocket, HttpError> {
    let place_of = &handshake.url;
    let refused = |why: String| HttpError::new(UnansweredKind::Refused, place_of, why);
    let broken = |why: String| HttpError::new(UnansweredKind::Broken, place_of, why);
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
    Ok(NativeSocket {
        wire,
        frames: Frames::new(handshake.most),
        outbox: VecDeque::new(),
        sent: 0,
        pending: None,
        draws,
        place: handshake.url.clone(),
        closed: false,
        over: false,
    })
}

impl NativeSocket {
    fn failed(&self, why: impl fmt::Display) -> HttpError {
        HttpError::new(UnansweredKind::Broken, &self.place, why.to_string())
    }

    /// Nothing where a frame may be sent.
    fn open(&self) -> Result<(), HttpError> {
        if self.closed {
            Err(self.failed("it is closed"))
        } else {
            Ok(())
        }
    }

    /// `payload` queued as one whole frame, masked with a key drawn for it
    /// alone.
    fn queue(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), HttpError> {
        let mut key = [0; 4];
        self.draws.fill(&mut key).map_err(|why| self.failed(why))?;
        // A payload of ours is never longer than a control frame takes: a
        // pong carries a ping's, which was no longer.
        let framed = frame(opcode, payload, key)
            .ok_or_else(|| self.failed("a control frame is longer than 125 bytes"))?;
        self.outbox.push_back(framed);
        Ok(())
    }

    /// Writes every frame queued, each from where the last write stopped,
    /// and wipes each once it is written.
    async fn drain(&mut self) -> io::Result<()> {
        while let Some(front) = self.outbox.front() {
            let rest = front.get(self.sent..).unwrap_or_default();
            if rest.is_empty() {
                self.outbox.pop_front();
                self.sent = 0;
                continue;
            }
            // A wire that takes nothing of what is left takes nothing more.
            let written = self.wire.write(rest).await?;
            let moved = Some(written).filter(|written| *written != 0);
            let written = moved.ok_or(io::ErrorKind::WriteZero)?;
            self.sent = self.sent.saturating_add(written);
        }
        self.wire.flush().await
    }

    /// Writes what the last receive queued, and answers `pending`, what it
    /// came to, which is held until then.
    async fn answered(&mut self, pending: Pending) -> Result<Received, HttpError> {
        self.pending = Some(pending.clone());
        let drained = self.drain().await;
        self.pending = None;
        match pending {
            // A ping's answer that could not be written is a socket that
            // broke.
            Pending::Received(Received::Heard) => drained
                .map(|()| Received::Heard)
                .map_err(|error| self.failed(error)),
            // How a close's echo went is nothing anyone can act on.
            Pending::Received(received) => Ok(received),
            Pending::Fault(fault) => Err(self.failed(fault)),
        }
    }

    /// The close `code` queued, where none was sent, and nothing more sent
    /// after it.
    fn closing(&mut self, code: Option<u16>) -> Result<(), HttpError> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        self.queue(Opcode::Close, &code.map(closing).unwrap_or_default())
    }
}

impl WebSocket for NativeSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.open()?;
        // The only place the secrets in `text` are written out, into
        // buffers that are wiped.
        let exposed = text.expose();
        self.queue(Opcode::Text, exposed.as_bytes())?;
        drop(exposed);
        let drained = self.drain().await;
        drained.map_err(|error| self.failed(error))
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        self.open()?;
        let bytes = Zeroizing::new(bytes);
        self.queue(Opcode::Binary, &bytes)?;
        drop(bytes);
        let drained = self.drain().await;
        drained.map_err(|error| self.failed(error))
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        if let Some(pending) = self.pending.take() {
            return self.answered(pending).await;
        }
        if self.over {
            return Ok(Received::Closed(None));
        }
        loop {
            let pending = match self.frames.arrived() {
                Some(Ok(Arrived::Text(text))) => return Ok(Received::Text(text)),
                Some(Ok(Arrived::Binary(bytes))) => return Ok(Received::Binary(bytes)),
                // The answer to a ping is written now, not at the next
                // receive, which a protocol may never make; nothing is read
                // after a close, so none was sent before it.
                Some(Ok(Arrived::Ping(payload))) => {
                    self.queue(Opcode::Pong, &payload)?;
                    Pending::Received(Received::Heard)
                }
                Some(Ok(Arrived::Close(code))) => {
                    self.over = true;
                    self.closing(code)?;
                    Pending::Received(Received::Closed(code))
                }
                // A pong, and what else a later reading of RFC 6455 hands
                // over, is something heard.
                Some(Ok(_)) => return Ok(Received::Heard),
                Some(Err(fault)) => {
                    self.over = true;
                    self.closing(Some(fault.code()))?;
                    match fault {
                        Fault::TooLong => Pending::Received(Received::Closed(Some(fault.code()))),
                        fault => Pending::Fault(fault),
                    }
                }
                None => {
                    let space = self.frames.space();
                    let read = self.wire.read(space).await;
                    let read = read.map_err(|error| self.failed(error))?;
                    if read == 0 {
                        self.over = true;
                        self.closed = true;
                        return Err(self.failed("it ended without a close"));
                    }
                    self.frames.filled(read);
                    continue;
                }
            };
            return self.answered(pending).await;
        }
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        self.open()?;
        self.queue(Opcode::Ping, &[])?;
        let drained = self.drain().await;
        drained.map(|()| true).map_err(|error| self.failed(error))
    }

    async fn close(&mut self, code: u16) {
        self.over = true;
        let _ = self.closing(Some(code));
        let _ = self.drain().await;
    }
}

#[cfg(test)]
mod tests;
