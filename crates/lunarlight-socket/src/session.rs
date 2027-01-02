//! One WebSocket after its handshake, with no connection of its own.
//!
//! What each side of a WebSocket owes the other is more than its frames: a
//! ping is answered with what it carried, a close with the code it came with,
//! a frame that breaks the protocol with the code that says so, and nothing is
//! sent after a close. And a frame is written whole or nothing after it is
//! read: one given up on halfway is finished before the next begins. All of it
//! is held here once, for a client and for a server, and an adapter is the
//! loop around it.

use std::collections::VecDeque;
use std::fmt;

use lunarlight_http::UnansweredKind;
use lunarlight_rand::Random;
use lunarlight_secret::SecretText;
use zeroize::Zeroizing;

use crate::error::SocketError;
use crate::frame::{Arrived, FrameError, Frames, Opcode, closing, framed};
use crate::received::Received;

/// Why nothing is sent after a close, from either side.
const CLOSED: &str = "it is closed";

/// Why nothing is sent after a frame the other side holds a part of.
const CUT: &str = "a frame was cut off as it was sent";

/// Why a message is refused behind others that were given up on.
const WAITING: &str = "what was sent before it still waits to be written";

/// What a [`Session`] asks of whoever holds its connection, as
/// [`step`](Session::step) says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Write what is [`unwritten`](Session::unwritten) and flush it, then ask
    /// again.
    Write,
    /// Read into the [`space`](Session::space) there is, then ask again.
    Read,
    /// What a receive answers.
    Done(Result<Received, SocketError>),
}

/// What waits to be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owed {
    /// Nothing: all was written and flushed.
    Nothing,
    /// An answer of the protocol's own, and whatever stood before it.
    Answer,
    /// A message or a ping the caller sent, and whatever stood before it.
    Message,
}

/// Whether more may be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sending {
    Open,
    /// A close was sent, or there is nobody to send to.
    Closed,
    /// A frame was cut off, so the other side would read whatever follows as
    /// the rest of it.
    Torn,
}

/// What each receive answers once the socket is over: the code it closed with
/// first, or none where it broke off.
#[derive(Debug, Clone, Copy)]
struct Over(Option<u16>);

/// One WebSocket after its handshake: what it received and what it owes, for
/// whoever reads and writes its bytes.
///
/// A client's side is made by [`client`](Self::client) and a server's by
/// [`server`](Self::server). Each reads its other side's frames and writes its
/// own, a client's masked with a key drawn for each, and both keep RFC 6455
/// alike: a ping is answered, a close is echoed, a message longer than the
/// socket takes closes it with `1009`, a broken frame with its own code, and
/// nothing is sent after a close.
///
/// # The loop around it
///
/// What is sent is queued, and the loop writes what is
/// [`unwritten`](Self::unwritten), says how much it [wrote](Self::written) and
/// that it was [`flushed`](Self::flushed). A receive does as
/// [`step`](Self::step) says until it is done. Any call may be given up on
/// between two of these and nothing is lost: what was read is held, and what
/// was not written is written first the next time.
///
/// # Where the two sides differ
///
/// A client finishes a message it gave up sending before it sends the next, so
/// one given up on may still arrive, and the same message sent again may come
/// twice. What waits so is held to `most` bytes in all. A
/// server does not: a client that takes nothing of it would hold the server as
/// long as it likes, so the connection is [`torn`](Self::torn) and let go of.
///
/// Time is the loop's, as nothing here reads a clock. A server calls
/// [`silent`](Self::silent) where it heard nothing for a while, and waits for a
/// client's close until it is [`settled`](Self::settled). A client's protocol
/// judges silence by its own clock.
///
/// Every message it holds is wiped as it is done with.
pub struct Session {
    frames: Frames,
    /// The most bytes of a message received, and of what was given up on and
    /// waits to be written.
    most: usize,
    /// Where a client's keys are drawn from: a server masks nothing.
    keys: Option<Box<dyn Random + Send>>,
    place: SecretText,
    /// Whole frames, each wiped once it is written.
    outbox: VecDeque<Zeroizing<Vec<u8>>>,
    /// How much of the first frame is written.
    sent: usize,
    owed: Owed,
    sending: Sending,
    /// What a receive came to that is answered once what it queued is written.
    pending: Option<Result<Received, SocketError>>,
    over: Option<Over>,
    /// Whether the other side closed, or its connection ended.
    heard: bool,
    /// Whether nothing was heard since it was pinged for its silence.
    pinged: bool,
}

impl Session {
    /// A client's side of the socket to `place`, which takes messages of up to
    /// `most` bytes and masks each frame with a key drawn from `keys`. Its
    /// errors name `place`, without its credentials.
    ///
    /// A client closes and lets its connection go, without waiting for the
    /// server's close: it closes a connection that fell silent as well, and a
    /// wait for an answer that never comes would hold up its next one, and every
    /// other socket the same loop carries.
    #[must_use]
    pub fn client(most: usize, place: SecretText, keys: impl Random + Send + 'static) -> Self {
        Self::of(Frames::new(most), most, place, Some(Box::new(keys)))
    }

    /// A server's side of a socket opened at `place`, which takes messages of
    /// up to `most` bytes, each masked, and masks none.
    #[must_use]
    pub fn server(most: usize, place: SecretText) -> Self {
        Self::of(Frames::from_client(most), most, place, None)
    }

    fn of(
        frames: Frames,
        most: usize,
        place: SecretText,
        keys: Option<Box<dyn Random + Send>>,
    ) -> Self {
        Self {
            frames,
            most,
            keys,
            place,
            outbox: VecDeque::new(),
            sent: 0,
            owed: Owed::Nothing,
            sending: Sending::Open,
            pending: None,
            over: None,
            heard: false,
            pinged: false,
        }
    }

    /// `why`, as the error of a socket that broke off.
    fn broken(&self, why: impl fmt::Display) -> SocketError {
        SocketError::new(UnansweredKind::Broken, &self.place, why)
    }

    /// Queues `text` as a text message, each secret in it as its value: the
    /// one place they are written out, into buffers that are wiped.
    ///
    /// # Errors
    ///
    /// Where the socket is closed or [`torn`](Self::torn), or no key could be
    /// drawn to mask it with. Where what was given up on still waits to be
    /// written, and it would make that more than the session's `most`, it is
    /// refused as timed out and not kept, and the socket stays open.
    pub fn send(&mut self, text: &SecretText) -> Result<(), SocketError> {
        self.message(Opcode::Text, text.expose().as_bytes())
    }

    /// Queues `bytes` as a binary message, and wipes them.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), SocketError> {
        let bytes = Zeroizing::new(bytes);
        self.message(Opcode::Binary, &bytes)
    }

    /// Queues a ping of the caller's own.
    ///
    /// # Errors
    ///
    /// As [`send`](Self::send).
    pub fn ping(&mut self) -> Result<(), SocketError> {
        self.message(Opcode::Ping, &[])
    }

    /// Queues a close with `code`, or with none where a close may not carry it,
    /// unless one was sent. Nothing more is received, and every receive from
    /// here on answers the code the socket closed with first.
    pub fn close(&mut self, code: u16) {
        self.closing(Some(code));
    }

    /// The other side was silent for as long as the loop allows: it is pinged,
    /// and gone where it was pinged before and said nothing since.
    ///
    /// # Errors
    ///
    /// Where it answered no ping, or cannot be sent one.
    pub fn silent(&mut self) -> Result<(), SocketError> {
        if self.pinged {
            return Err(self.failed("it answered no ping"));
        }
        self.pinged = true;
        let asked = self.answer(Opcode::Ping, &[]);
        asked.inspect_err(|_| {
            self.over.get_or_insert(Over(None));
        })
    }

    /// Where the next bytes received go. It is never empty where
    /// [`step`](Self::step) says to read.
    pub fn space(&mut self) -> &mut [u8] {
        self.frames.space()
    }

    /// Says that `count` bytes, one at least, were received into
    /// [`space`](Self::space).
    pub fn filled(&mut self, count: usize) {
        self.pinged = false;
        self.frames.filled(count);
    }

    /// The connection ended: the error of a socket that broke off without a
    /// close.
    pub fn ended(&mut self) -> SocketError {
        self.failed("it ended without a close")
    }

    /// The connection cannot be read, for `why`: the error that says so.
    /// Nothing more is sent or received.
    pub fn failed(&mut self, why: impl fmt::Display) -> SocketError {
        self.heard = true;
        self.over.get_or_insert(Over(None));
        if self.sending == Sending::Open {
            self.sending = Sending::Closed;
        }
        self.broken(why)
    }

    /// What is left to write of the frame that goes out next, or nothing where
    /// every frame is written.
    #[must_use]
    pub fn unwritten(&self) -> Option<&[u8]> {
        self.outbox.front()?.get(self.sent..)
    }

    /// Says that the connection took `count` bytes of what is
    /// [`unwritten`](Self::unwritten). A frame is wiped once it is all written.
    ///
    /// A `count` past the end of that frame is its end: the connection was
    /// handed no byte of the next, which is written from its first.
    ///
    /// # Errors
    ///
    /// Where it took none, as then it takes nothing more.
    pub fn written(&mut self, count: usize) -> Result<(), SocketError> {
        if count == 0 {
            return Err(self.unwritable("it takes no more"));
        }
        self.sent = self.sent.saturating_add(count);
        if self.unwritten().is_none_or(<[u8]>::is_empty) {
            self.outbox.pop_front();
            self.sent = 0;
        }
        Ok(())
    }

    /// Says that what was written is flushed, so nothing is owed.
    pub const fn flushed(&mut self) {
        self.owed = Owed::Nothing;
    }

    /// The connection cannot be written to, for `why`: the error that says so.
    /// Nothing more is sent, and what arrived before may still be received.
    ///
    /// A ping whose answer could not be written is received as this error. How
    /// the echo of a close went is nothing anyone can act on.
    pub fn unwritable(&mut self, why: impl fmt::Display) -> SocketError {
        self.tear();
        let error = self.broken(why);
        if self.pending == Some(Ok(Received::Heard)) {
            self.pending = Some(Err(error.clone()));
        }
        error
    }

    /// What a receive does next: write, read, or answer what was received.
    pub fn step(&mut self) -> Step {
        self.cut();
        let received = match self.pending.take() {
            Some(pending) => pending,
            None => match self.arrival() {
                Ok(answered) => answered,
                Err(step) => return step,
            },
        };
        if self.owed == Owed::Nothing {
            Step::Done(received)
        } else {
            self.pending = Some(received);
            Step::Write
        }
    }

    /// What arrived that is received once its answer is written; or the step
    /// that needs nothing written, whatever else is owed: the other side may
    /// take no more until its message is received.
    fn arrival(&mut self) -> Result<Result<Received, SocketError>, Step> {
        if let Some(Over(code)) = self.over {
            return Err(Step::Done(Ok(Received::Closed(code))));
        }
        let Some(arrived) = self.frames.arrived() else {
            return Err(Step::Read);
        };
        match arrived {
            Ok(Arrived::Text(text)) => Err(Step::Done(Ok(Received::Text(text)))),
            Ok(Arrived::Binary(bytes)) => Err(Step::Done(Ok(Received::Binary(bytes)))),
            Ok(Arrived::Pong) => Err(Step::Done(Ok(Received::Heard))),
            // The answer to a ping is written now and not at the next receive,
            // which a protocol may never make.
            Ok(Arrived::Ping(payload)) => {
                let answered = self.answer(Opcode::Pong, &payload);
                Ok(answered.map(|()| Received::Heard))
            }
            Ok(Arrived::Close(code)) => {
                self.heard = true;
                self.closing(code);
                Ok(Ok(Received::Closed(code)))
            }
            Err(fault) => {
                let code = Some(fault.code());
                self.closing(code);
                Ok(match fault {
                    FrameError::TooLong => Ok(Received::Closed(code)),
                    fault => Err(self.broken(fault)),
                })
            }
        }
    }

    /// Whether the other side closed too, or can no longer be read, as far as
    /// what arrived says: for a side that closed and waits before it lets the
    /// connection go. A message that arrived is passed over, and a ping is
    /// answered, as RFC 6455 has it until the other side's close came: write
    /// what is [`unwritten`](Self::unwritten) before reading on.
    ///
    /// After a frame that broke the protocol nothing more can be read, its
    /// side's close among it, so this stays `false` until the connection ends.
    /// The loop that waits for that, and no longer than it allows, lets the
    /// close it sent arrive: a connection let go of with bytes unread is reset,
    /// and the close lost with it.
    pub fn settled(&mut self) -> bool {
        while !self.heard {
            match self.frames.arrived() {
                None => return false,
                Some(Ok(Arrived::Close(_)) | Err(_)) => self.heard = true,
                Some(Ok(Arrived::Ping(payload))) if !self.torn() => {
                    self.owed = Owed::Answer;
                    // Where no key is drawn for it, nobody is left to tell.
                    let _ = self.queue(Opcode::Pong, &payload);
                }
                Some(Ok(_)) => {}
            }
        }
        true
    }

    /// Whether a frame was cut off as it was sent, so nothing more is, and the
    /// other side's close is not worth waiting for.
    #[must_use]
    pub const fn torn(&self) -> bool {
        matches!(self.sending, Sending::Torn)
    }

    /// Nothing where a frame may be sent.
    fn open(&mut self) -> Result<(), SocketError> {
        self.cut();
        match self.sending {
            Sending::Open => Ok(()),
            Sending::Closed => Err(self.broken(CLOSED)),
            Sending::Torn => Err(self.broken(CUT)),
        }
    }

    /// A server whose send was given up on before it was written sends nothing
    /// more.
    fn cut(&mut self) {
        if self.owed == Owed::Message && self.keys.is_none() {
            self.tear();
        }
    }

    fn tear(&mut self) {
        self.sending = Sending::Torn;
        self.outbox.clear();
        self.owed = Owed::Nothing;
    }

    /// `payload` queued as the caller's own frame.
    fn message(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), SocketError> {
        self.open()?;
        let waiting = self.outbox.iter().map(|frame| frame.len());
        let waiting = waiting.fold(0, usize::saturating_add);
        if waiting > 0 && waiting.saturating_add(payload.len()) > self.most {
            let late = UnansweredKind::TimedOut;
            return Err(SocketError::new(late, &self.place, WAITING));
        }
        self.queue(opcode, payload)?;
        self.owed = Owed::Message;
        Ok(())
    }

    /// `payload` queued as a frame the protocol sends of itself.
    fn answer(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), SocketError> {
        self.open()?;
        self.queue(opcode, payload)?;
        self.owed = Owed::Answer;
        Ok(())
    }

    /// The close `code` queued, where one may still be sent, and nothing sent
    /// or received after it.
    fn closing(&mut self, code: Option<u16>) {
        self.over.get_or_insert(Over(code));
        // One that cannot be sent leaves nothing to do.
        let _ = self.answer(Opcode::Close, &code.map(closing).unwrap_or_default());
        if self.sending == Sending::Open {
            self.sending = Sending::Closed;
        }
    }

    /// `payload` as one whole frame behind those that wait, a client's masked
    /// with a key drawn for it alone.
    fn queue(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), SocketError> {
        let key = match &self.keys {
            Some(keys) => {
                let mut key = [0; 4];
                keys.fill(&mut key).map_err(|why| self.broken(why))?;
                Some(key)
            }
            None => None,
        };
        self.outbox.push_back(framed(opcode, payload, key));
        Ok(())
    }
}

/// Where it is and how much it holds, and nothing of what.
impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("place", &self.place.without_credentials())
            .field("client", &self.keys.is_some())
            .field("sending", &self.sending)
            .field("owed", &self.owed)
            .field("frames", &self.frames)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
