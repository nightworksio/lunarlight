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

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;
use lunarlight_socket::frame::{Arrived, Fault, Frames, Opcode, closing, frame};
use lunarlight_socket::{Dial, Handshake, Received, WebSocket};
use sha1::{Digest as _, Sha1};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use zeroize::Zeroizing;

use crate::head;
use crate::native::Native;
use crate::wire::Wire;

/// What RFC 6455 has a server join to the client's key before it hashes
/// it, so only a server that read the handshake as a WebSocket's answers
/// it.
const ACCEPTED: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// The headers the handshake writes itself, which no header of the
/// caller's stands in for.
const OWN: [&str; 7] = [
    "host",
    "upgrade",
    "connection",
    "sec-websocket-key",
    "sec-websocket-version",
    "sec-websocket-protocol",
    "sec-websocket-extensions",
];

/// Where the random bytes a socket masks its frames with come from.
pub(crate) type Draws = Arc<dyn Random + Send>;

/// What a receive came to that is answered once what it queued is written,
/// so that a receive given up on while writing it loses nothing.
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

/// Where a WebSocket's URL leads: whether it is secured, its host and port
/// as a dial takes them, the authority as the `Host` header writes it, and
/// the path and query asked for.
#[derive(Debug, PartialEq, Eq)]
struct Place<'u> {
    secured: bool,
    host: &'u str,
    port: u16,
    authority: &'u str,
    target: Zeroizing<String>,
}

/// `url` read as a WebSocket's, as RFC 6455 §3 writes one, without a copy
/// that is not wiped: its query may hold a ticket to connect with.
fn place(url: &str) -> Result<Place<'_>, &'static str> {
    let scheme = |name: &str| {
        url.get(..name.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(name))
    };
    let (secured, rest) = if scheme("wss://") {
        (true, url.get(6..).unwrap_or_default())
    } else if scheme("ws://") {
        (false, url.get(5..).unwrap_or_default())
    } else {
        return Err("it is no ws: or wss: URL");
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    if authority.contains('@') {
        return Err("it names a user, and a credential goes in a header");
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(bracketed) => {
            let (host, after) = bracketed.split_once(']').ok_or("its host cannot be read")?;
            match after {
                "" => (host, None),
                _ => (
                    host,
                    Some(after.strip_prefix(':').ok_or("its port cannot be read")?),
                ),
            }
        }
        None => match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    let port = match port {
        None => {
            if secured {
                443
            } else {
                80
            }
        }
        Some(digits) if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            digits.parse().map_err(|_| "its port cannot be read")?
        }
        Some(_) => return Err("its port cannot be read"),
    };
    let asked = after.split('#').next().unwrap_or_default();
    let mut target = Zeroizing::new(String::with_capacity(asked.len().saturating_add(1)));
    if !asked.starts_with('/') {
        target.push('/');
    }
    target.push_str(asked);
    if !target.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("its path or query cannot be sent as it is written");
    }
    Ok(Place {
        secured,
        host,
        port,
        authority,
        target,
    })
}

/// The answer a server that read `key` as a WebSocket's gives in
/// `Sec-WebSocket-Accept` (RFC 6455 §4.2.2).
fn accepted(key: &str) -> String {
    let mut hashed = Sha1::new();
    hashed.update(key.as_bytes());
    hashed.update(ACCEPTED.as_bytes());
    STANDARD.encode(hashed.finalize())
}

/// Whether `name` may be written as a header's name or a sub-protocol and
/// leave the request one request: visible ASCII, with no colon to end a
/// name and no comma to split a list.
fn whole(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b':' && byte != b',')
}

/// Whether `value` may be sent as a header's value: no line ends in it, and
/// no other control byte but a tab.
fn sendable(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte == b'\t' || !byte.is_ascii_control())
}

/// The handshake's request: the protocol's own headers, the sub-protocols
/// offered and the caller's headers, in a buffer that is wiped.
fn request(handshake: &Handshake, at: &Place<'_>, key: &str) -> Result<Zeroizing<String>, String> {
    let mut asked = Zeroizing::new(String::with_capacity(512));
    for piece in [
        "GET ",
        at.target.as_str(),
        " HTTP/1.1\r\nHost: ",
        at.authority,
        "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ",
        key,
        "\r\nSec-WebSocket-Version: 13\r\n",
    ] {
        asked.push_str(piece);
    }
    if !handshake.protocols.is_empty() {
        if !handshake.protocols.iter().all(|name| whole(name)) {
            return Err("its sub-protocols cannot be sent".to_owned());
        }
        asked.push_str("Sec-WebSocket-Protocol: ");
        asked.push_str(&handshake.protocols.join(", "));
        asked.push_str("\r\n");
    }
    for (name, value) in &handshake.headers {
        if !whole(name) {
            return Err("a header's name cannot be sent".to_owned());
        }
        if OWN.iter().any(|own| own.eq_ignore_ascii_case(name)) {
            return Err(format!("the header {name} is the handshake's own"));
        }
        let value = value.expose();
        if !sendable(&value) {
            return Err(format!("the header {name} cannot be sent"));
        }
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
/// sub-protocol that was offered where any was, and agrees no extension.
fn unaccepted(answer: &head::Head, key: &str, offered: &[String]) -> Option<&'static str> {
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
    if answer.values("sec-websocket-accept").next() != Some(accepted(key).as_str()) {
        return Some("it did not answer the handshake's key");
    }
    let chosen: Vec<&str> = answer.values("sec-websocket-protocol").collect();
    match chosen.as_slice() {
        [] if !offered.is_empty() => return Some("it chose none of the sub-protocols offered"),
        [] => {}
        [one] if offered.iter().any(|name| name == one) => {}
        _ => return Some("it chose a sub-protocol that was not offered"),
    }
    if answer.has("sec-websocket-extensions") {
        return Some("it agreed an extension none was offered");
    }
    None
}

/// The socket `handshake` asks for, over a connection dialed as a stream is
/// and held to the same addresses.
pub(crate) async fn open(
    native: &Native,
    handshake: &Handshake,
) -> Result<NativeSocket, HttpError> {
    let place_of = &handshake.url;
    let refused = |why: String| HttpError::new(UnansweredKind::Refused, place_of, why);
    let broken = |why: String| HttpError::new(UnansweredKind::Broken, place_of, why);
    let url = handshake.url.expose();
    let at = place(&url).map_err(|why| refused(why.to_owned()))?;
    let dial = if at.secured {
        Dial::tls(at.host, at.port)
    } else {
        Dial::plain(at.host, at.port)
    };
    let mut dial = dial.map_err(|why| refused(why.to_string()))?;
    dial.addresses.clone_from(&handshake.addresses);
    let draws = native.draws();
    let mut nonce = Zeroizing::new([0; 16]);
    draws
        .fill(nonce.as_mut_slice())
        .map_err(|why| broken(why.to_string()))?;
    let key = STANDARD.encode(nonce.as_slice());
    let asked = request(handshake, &at, &key).map_err(refused)?;
    let mut wire = native.wire(&dial).await?;
    let written = match wire.write_all(asked.as_bytes()).await {
        Ok(()) => wire.flush().await,
        Err(error) => Err(error),
    };
    written.map_err(|error| broken(error.to_string()))?;
    drop(asked);
    // Read a byte at a time, so the first frame, which may follow at once,
    // is left for the frames to read.
    let answer = head::read(&mut wire)
        .await
        .map_err(|error| broken(error.to_string()))?;
    match answer.status {
        101 => {}
        status @ 300..=399 => {
            return Err(refused(format!(
                "it answered the handshake with {status}, a redirect, which is not followed"
            )));
        }
        status => return Err(refused(format!("it answered the handshake with {status}"))),
    }
    if let Some(why) = unaccepted(&answer, &key, &handshake.protocols) {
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
            let written = self.wire.write(rest).await?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            self.sent = self.sent.saturating_add(written);
        }
        self.wire.flush().await
    }

    /// Writes what the last receive queued, and answers what it came to.
    async fn answered(&mut self) -> Result<Received, HttpError> {
        let drained = self.drain().await;
        match self.pending.take() {
            // A ping's answer that could not be written is a socket that
            // broke.
            Some(Pending::Received(Received::Heard)) => drained
                .map(|()| Received::Heard)
                .map_err(|error| self.failed(error)),
            // How a close's echo went is nothing anyone can act on.
            Some(Pending::Received(received)) => Ok(received),
            Some(Pending::Fault(fault)) => Err(self.failed(fault)),
            None => Ok(Received::Closed(None)),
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
        if self.pending.is_some() {
            return self.answered().await;
        }
        if self.over {
            return Ok(Received::Closed(None));
        }
        loop {
            let pending = match self.frames.arrived() {
                Some(Ok(Arrived::Text(text))) => return Ok(Received::Text(text)),
                Some(Ok(Arrived::Binary(bytes))) => return Ok(Received::Binary(bytes)),
                Some(Ok(Arrived::Pong)) => return Ok(Received::Heard),
                // The answer to a ping is written now, not at the next
                // receive, which a protocol may never make.
                Some(Ok(Arrived::Ping(payload))) => {
                    if !self.closed {
                        self.queue(Opcode::Pong, &payload)?;
                    }
                    Pending::Received(Received::Heard)
                }
                Some(Ok(Arrived::Close(code))) => {
                    self.over = true;
                    self.closing(code)?;
                    Pending::Received(Received::Closed(code))
                }
                Some(Ok(_)) => continue,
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
            self.pending = Some(pending);
            return self.answered().await;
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
