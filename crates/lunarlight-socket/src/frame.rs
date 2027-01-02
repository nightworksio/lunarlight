//! A WebSocket's frames, read and written as RFC 6455 has them, by a client
//! or by a server, and with no connection of their own.
//!
//! An adapter that speaks WebSocket over bytes it reads and writes itself
//! frames them here, so every such adapter keeps the same rules: what each
//! side may send the other, how long a message may be, which text is text,
//! and which close codes are sent. Nothing here reads or waits: the adapter
//! hands over the bytes it received and writes the bytes it is given.
//!
//! The two sides differ in one thing alone: a client masks every frame it
//! sends with a key drawn afresh for it, and a server masks none, so that a
//! page's script cannot write bytes a proxy between them reads as a request
//! of its own (RFC 6455 §10.3). A client reads with [`Frames::new`] and
//! writes with [`frame`]; a server reads with [`Frames::from_client`] and
//! writes with [`unmasked`]. A [`Session`](crate::Session) holds both for its
//! side, with what each answers the other.
//!
//! Every buffer here that held a message is wiped when it is done with, and
//! a frame written is handed over in a buffer that is wiped when it is
//! dropped: a message may carry a token.

use std::fmt;
use std::mem;

use lunarlight_bytes::Reader;
use lunarlight_said::Message;
use zeroize::{Zeroize, Zeroizing};

use crate::messages;

/// The most bytes of a control frame's payload (RFC 6455 §5.5): a close, a
/// ping and a pong carry no more.
pub const MOST_CONTROL_BYTES: usize = 125;

/// The most bytes of a frame's head: two, eight of length, and the four of
/// the key a client masks its frame with, which a server's frame has not.
const MOST_HEAD_BYTES: usize = 14;

/// How many bytes received are held at once before they are framed.
const INBOX: usize = 16 << 10;

/// A frame that ends a message.
const FIN: u8 = 0x80;

/// The bits RFC 6455 keeps for extensions, of which none is agreed.
const RESERVED: u8 = 0x70;

/// The bit that says a frame is masked.
const MASKED: u8 = 0x80;

/// The opcode of a frame that goes on with a message begun before it.
const CONTINUATION: u8 = 0x0;

/// What a frame written here is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    /// A text message, whole.
    Text,
    /// A binary message, whole.
    Binary,
    /// A close, with its code where it has one.
    Close,
    /// A ping, which the other side answers with a pong.
    Ping,
    /// A pong, the answer to a ping, carrying what the ping carried.
    Pong,
}

impl Opcode {
    /// The first byte of a frame of it that ends its message, as every
    /// frame written here does: [`FIN`] and its number.
    const fn ending(self) -> u8 {
        match self {
            Self::Text => 0x81,
            Self::Binary => 0x82,
            Self::Close => 0x88,
            Self::Ping => 0x89,
            Self::Pong => 0x8A,
        }
    }

    /// The opcode numbered `bits`, where a frame may carry it.
    const fn of(bits: u8) -> Option<Self> {
        match bits {
            0x1 => Some(Self::Text),
            0x2 => Some(Self::Binary),
            0x8 => Some(Self::Close),
            0x9 => Some(Self::Ping),
            0xA => Some(Self::Pong),
            _ => None,
        }
    }

    /// Whether it is a control frame: one that is never cut into fragments
    /// and may come between a message's.
    const fn controls(self) -> bool {
        matches!(self, Self::Close | Self::Ping | Self::Pong)
    }
}

/// Whether `code` is one a close may carry: one RFC 6455 or IANA's registry
/// gives a meaning, or one kept for libraries (3000 to 3999) or for
/// applications (4000 to 4999). `1005`, `1006` and `1015` say what happened
/// to a connection and are never sent.
#[must_use]
pub const fn sendable(code: u16) -> bool {
    matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999)
}

/// The payload of a close with `code`: the code, where it is one a close
/// may carry, and nothing otherwise, which is a close that says no code.
#[must_use]
pub fn closing(code: u16) -> Vec<u8> {
    if sendable(code) {
        code.to_be_bytes().to_vec()
    } else {
        Vec::new()
    }
}

/// `payload` as one whole frame a client sends: masked with `key` (RFC 6455
/// §5.3), which is four bytes no one could have foretold, drawn afresh for
/// each frame.
///
/// Nothing where a control frame's payload is longer than [`MOST_CONTROL_BYTES`].
#[must_use]
pub fn frame(opcode: Opcode, payload: &[u8], key: [u8; 4]) -> Option<Zeroizing<Vec<u8>>> {
    fits(opcode, payload).then(|| framed(opcode, payload, Some(key)))
}

/// `payload` as one whole frame a server sends, which it masks with no key
/// (RFC 6455 §5.1).
///
/// Nothing where a control frame's payload is longer than [`MOST_CONTROL_BYTES`].
#[must_use]
pub fn unmasked(opcode: Opcode, payload: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    fits(opcode, payload).then(|| framed(opcode, payload, None))
}

/// Whether a frame of `opcode` may carry `payload`: a control frame carries no
/// more than [`MOST_CONTROL_BYTES`].
const fn fits(opcode: Opcode, payload: &[u8]) -> bool {
    !opcode.controls() || payload.len() <= MOST_CONTROL_BYTES
}

/// `payload` as one whole frame, masked with `key` where there is one, its
/// length written in as few bytes as hold it. A control frame's payload is its
/// caller's to hold to [`MOST_CONTROL_BYTES`]: an answer carries no more than what it
/// answers did.
pub(crate) fn framed(opcode: Opcode, payload: &[u8], key: Option<[u8; 4]>) -> Zeroizing<Vec<u8>> {
    let length = payload.len();
    let masked = if key.is_some() { MASKED } else { 0 };
    let mut framed = Zeroizing::new(Vec::with_capacity(length.saturating_add(MOST_HEAD_BYTES)));
    framed.push(opcode.ending());
    // The second byte is the mask bit and a length code below it, which
    // adding the two sets as one.
    if let Ok(short) = u8::try_from(length)
        && short < 126
    {
        framed.push(masked.saturating_add(short));
    } else if let Ok(medium) = u16::try_from(length) {
        framed.push(masked.saturating_add(0x7E));
        framed.extend_from_slice(&medium.to_be_bytes());
    } else {
        // A length beyond 64 bits is no length this machine could hold.
        let long = u64::try_from(length).unwrap_or(u64::MAX);
        framed.push(masked.saturating_add(0x7F));
        framed.extend_from_slice(&long.to_be_bytes());
    }
    match key {
        Some(key) => {
            framed.extend_from_slice(&key);
            let masked = payload
                .iter()
                .zip(key.iter().cycle())
                .map(|(byte, mask)| byte ^ mask);
            framed.extend(masked);
        }
        None => framed.extend_from_slice(payload),
    }
    framed
}

/// What arrived, whole.
///
/// Its `Debug` shows a message's length alone, as
/// [`Received`](crate::Received)'s does.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Arrived {
    /// A text message, its fragments joined, and UTF-8 throughout.
    Text(String),
    /// A binary message, its fragments joined.
    Binary(Vec<u8>),
    /// A ping, with what it carried, which the pong that answers it
    /// carries back.
    Ping(Zeroizing<Vec<u8>>),
    /// A pong.
    Pong,
    /// A close, with its code where it carried one. Nothing is read after
    /// it.
    Close(Option<u16>),
}

impl fmt::Debug for Arrived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => by_length(f, "Text", text.len()),
            Self::Binary(bytes) => by_length(f, "Binary", bytes.len()),
            Self::Ping(bytes) => by_length(f, "Ping", bytes.len()),
            Self::Pong => f.write_str("Pong"),
            Self::Close(Some(code)) => write!(f, "Close({code})"),
            Self::Close(None) => f.write_str("Close"),
        }
    }
}

/// A message of `kind` shown by its length alone, in words that agree with
/// it: `Text(1 byte)`, `Text(2 bytes)`.
pub(crate) fn by_length(f: &mut fmt::Formatter<'_>, kind: &str, length: usize) -> fmt::Result {
    let unit = if length == 1 { "byte" } else { "bytes" };
    write!(f, "{kind}({length} {unit})")
}

/// What is wrong with a frame that breaks the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Broken {
    /// A bit is set that belongs to an extension, and none was agreed on.
    Extended,
    /// A client did not mask it, as every client does.
    Unmasked,
    /// A server masked it, as none does.
    Masked,
    /// It goes on with a message, and none was begun.
    Unbegun,
    /// Its opcode is one RFC 6455 keeps for later.
    Opcode,
    /// It is a control frame, and says that more of it follows.
    Fragmented,
    /// It is a control frame of more than [`MOST_CONTROL_BYTES`] bytes.
    LongControl,
    /// It begins a message where another goes on.
    Unfinished,
    /// Its length is written in more bytes than hold it.
    LongLength,
    /// The highest bit of a length of eight bytes is set.
    HighBit,
    /// It is a close with one byte of a code.
    CutCode,
    /// It is a close with a code no frame carries, as [`sendable`] says.
    UnsentCode,
}

impl Broken {
    /// The reason's name, in `snake_case`, whatever the message is worded
    /// as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Extended => "extended",
            Self::Unmasked => "unmasked",
            Self::Masked => "masked",
            Self::Unbegun => "unbegun",
            Self::Opcode => "opcode",
            Self::Fragmented => "fragmented",
            Self::LongControl => "long_control",
            Self::Unfinished => "unfinished",
            Self::LongLength => "long_length",
            Self::HighBit => "high_bit",
            Self::CutCode => "cut_code",
            Self::UnsentCode => "unsent_code",
        }
    }

    const fn message(self) -> Message<'static> {
        match self {
            Self::Extended => messages::broken_extended(),
            Self::Unmasked => messages::broken_unmasked(),
            Self::Masked => messages::broken_masked(),
            Self::Unbegun => messages::broken_unbegun(),
            Self::Opcode => messages::broken_opcode(),
            Self::Fragmented => messages::broken_fragmented(),
            Self::LongControl => messages::broken_long_control(),
            Self::Unfinished => messages::broken_unfinished(),
            Self::LongLength => messages::broken_long_length(),
            Self::HighBit => messages::broken_high_bit(),
            Self::CutCode => messages::broken_cut_code(),
            Self::UnsentCode => messages::broken_unsent_code(),
        }
    }
}

lunarlight_said::says!(Broken);

/// Why what the other side sent cannot be read, which ends the socket: it is
/// closed with [`code`](Self::code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FrameError {
    /// A frame RFC 6455 does not allow, closed with `1002`.
    Protocol {
        /// What is wrong with it.
        why: Broken,
    },
    /// A text message, or a close's reason, that is not UTF-8, closed with
    /// `1007`.
    NotText,
    /// A message longer than the socket takes, closed with `1009` before
    /// it is held whole.
    TooLong,
}

impl FrameError {
    /// The code the socket is closed with.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::Protocol { .. } => 1002,
            Self::NotText => 1007,
            Self::TooLong => 1009,
        }
    }

    /// The reason's name, in `snake_case`, whatever the message is worded
    /// as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Protocol { .. } => "protocol",
            Self::NotText => "not_text",
            Self::TooLong => "too_long",
        }
    }
}

impl FrameError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Protocol { why } => messages::fault_protocol(why),
            Self::NotText => messages::fault_not_text(),
            Self::TooLong => messages::fault_too_long(),
        }
    }
}

lunarlight_said::says!(FrameError);

impl std::error::Error for FrameError {}

/// A frame whose payload is being read.
struct Frame {
    opcode: Opcode,
    fin: bool,
    left: usize,
    /// The key the client masked it with, where it is a client's.
    key: Option<[u8; 4]>,
    /// How many bytes of its payload were read before, which says where in
    /// the key the next one is masked from.
    read: usize,
}

/// What one step of reading came to.
enum Step {
    /// The bytes received are all read: more are needed.
    More,
    /// A frame was read, which ends nothing.
    Read,
    /// Something arrived whole.
    Arrived(Arrived),
}

/// The frames the other side sends: a server's, read from the bytes a
/// client receives, or a client's, read from the bytes a server receives.
///
/// The adapter reads into [`space`](Self::space), says how much with
/// [`filled`](Self::filled), and takes what [`arrived`](Self::arrived) until
/// it answers nothing. Taking bytes and framing them are apart, so a read
/// that is given up on loses nothing: the bytes it never read are still in
/// the connection.
///
/// It takes what its side may: frames a server did not mask, or frames a
/// client masked, with no extension's bit set, control frames whole and
/// short, a message begun only where none is going on, and a close's code
/// one that is sent. A message
/// longer than `most` bytes is refused as its frame's head says so, before
/// its bytes are held, and a text message is checked for UTF-8 as its bytes
/// arrive. After a close, or a fault, nothing more is read.
pub struct Frames {
    /// What was received, wiped as it is dropped with what still waits in
    /// it.
    inbox: Zeroizing<Box<[u8]>>,
    start: usize,
    end: usize,
    /// The head being read, wiped as it is dropped half read.
    head: Zeroizing<[u8; MOST_HEAD_BYTES]>,
    heard: usize,
    frame: Option<Frame>,
    message: Zeroizing<Vec<u8>>,
    text: Option<bool>,
    checked: usize,
    control: Zeroizing<Vec<u8>>,
    most: usize,
    over: bool,
    /// Whether it reads the frames a client sends, each masked.
    from_client: bool,
}

impl Frames {
    /// The frames a server sends, which a client reads, read from nothing
    /// yet, taking messages of up to `most` bytes.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self::read(most, false)
    }

    /// The frames a client sends, each masked, which a server reads, read
    /// from nothing yet, taking messages of up to `most` bytes.
    #[must_use]
    pub fn from_client(most: usize) -> Self {
        Self::read(most, true)
    }

    /// Frames read from nothing yet, a client's where `from_client`.
    fn read(most: usize, from_client: bool) -> Self {
        Self {
            inbox: Zeroizing::new(vec![0; INBOX].into_boxed_slice()),
            start: 0,
            end: 0,
            head: Zeroizing::new([0; MOST_HEAD_BYTES]),
            heard: 0,
            frame: None,
            message: Zeroizing::new(Vec::new()),
            text: None,
            checked: 0,
            control: Zeroizing::new(Vec::with_capacity(MOST_CONTROL_BYTES)),
            most,
            over: false,
            from_client,
        }
    }

    /// Where the next bytes received go. It is empty only where bytes are
    /// waiting that have not been framed: take what
    /// [`arrived`](Self::arrived) until it answers nothing first.
    ///
    /// The bytes waiting are moved to the front first, so the space is all
    /// that they leave; where none were read, they are where they go.
    pub fn space(&mut self) -> &mut [u8] {
        let waiting = self.end.saturating_sub(self.start);
        self.inbox.copy_within(self.start..self.end, 0);
        if let Some(moved) = self.inbox.get_mut(waiting..self.end) {
            moved.zeroize();
        }
        self.start = 0;
        self.end = waiting;
        self.inbox.get_mut(self.end..).unwrap_or_default()
    }

    /// Says that `count` bytes were received into [`space`](Self::space).
    /// After a close or a fault they are wiped and dropped: nothing more is
    /// read.
    pub fn filled(&mut self, count: usize) {
        let end = self.end.saturating_add(count).min(self.inbox.len());
        if self.over {
            if let Some(dropped) = self.inbox.get_mut(self.end..end) {
                dropped.zeroize();
            }
        } else {
            self.end = end;
        }
    }

    /// What arrived whole next, a fault that ends the socket, or nothing
    /// where more bytes are needed or the socket is over.
    pub fn arrived(&mut self) -> Option<Result<Arrived, FrameError>> {
        if self.over {
            return None;
        }
        loop {
            match self.step() {
                Ok(Step::Read) => {}
                Ok(Step::More) => {
                    self.emptied();
                    return None;
                }
                Ok(Step::Arrived(arrived)) => {
                    if matches!(arrived, Arrived::Close(_)) {
                        self.end_all();
                    }
                    return Some(Ok(arrived));
                }
                Err(fault) => {
                    self.end_all();
                    return Some(Err(fault));
                }
            }
        }
    }

    /// The bytes received and not yet read.
    fn waiting(&self) -> &[u8] {
        self.inbox.get(self.start..self.end).unwrap_or_default()
    }

    /// Takes up to `wanted` of the bytes waiting, as read.
    fn take(&mut self, wanted: usize) -> usize {
        let taken = wanted.min(self.end.saturating_sub(self.start));
        self.start = self.start.saturating_add(taken);
        taken
    }

    /// Wipes what was received, all of it read: the frames ask for more
    /// only once no byte of it waits.
    fn emptied(&mut self) {
        if let Some(read) = self.inbox.get_mut(..self.end) {
            read.zeroize();
        }
        self.start = 0;
        self.end = 0;
    }

    /// Ends the socket: nothing more is read, and nothing held is kept.
    fn end_all(&mut self) {
        self.over = true;
        self.inbox.zeroize();
        self.head.zeroize();
        self.message.zeroize();
        self.control.zeroize();
        self.start = 0;
        self.end = 0;
        self.frame = None;
    }

    /// One step: a frame's head read, some of its payload, or what it
    /// ends.
    fn step(&mut self) -> Result<Step, FrameError> {
        let Some(frame) = &mut self.frame else {
            return self.headed();
        };
        if frame.left > 0 {
            let (opcode, wanted, key, before) = (frame.opcode, frame.left, frame.key, frame.read);
            let start = self.start;
            let taken = self.take(wanted);
            if taken == 0 {
                return Ok(Step::More);
            }
            let end = start.saturating_add(taken);
            if let Some(key) = key
                && let Some(masked) = self.inbox.get_mut(start..end)
            {
                // Where the next byte is in the key is where the frame's
                // payload has got to: a key of four bytes repeats.
                let mask = key.iter().cycle().skip(before & 3);
                for (byte, mask) in masked.iter_mut().zip(mask) {
                    *byte ^= mask;
                }
            }
            let read = self.inbox.get(start..end).unwrap_or_default();
            if opcode.controls() {
                held(&mut self.control, read, MOST_CONTROL_BYTES);
            } else {
                held(&mut self.message, read, self.most);
                if self.text == Some(true) {
                    self.check()?;
                }
            }
            if let Some(frame) = &mut self.frame {
                frame.left = frame.left.saturating_sub(taken);
                frame.read = frame.read.wrapping_add(taken);
            }
            return Ok(Step::Read);
        }
        let (opcode, fin) = (frame.opcode, frame.fin);
        self.frame = None;
        self.ended(opcode, fin)
    }

    /// A frame's head read, as far as the bytes waiting go.
    fn headed(&mut self) -> Result<Step, FrameError> {
        // The second byte says how many bytes of length follow it, once it
        // is read, and a client's frame has its key after them.
        let needed = if self.heard < 2 {
            2
        } else {
            self.lengthy().saturating_add(self.keyed())
        };
        if self.heard < needed {
            let Some(&byte) = self.waiting().first() else {
                return Ok(Step::More);
            };
            self.take(1);
            if let Some(slot) = self.head.get_mut(self.heard) {
                *slot = byte;
            }
            self.heard = self.heard.saturating_add(1);
            if self.heard == 2 {
                self.judged()?;
            }
            return Ok(Step::Read);
        }
        let length = self.length()?;
        let (first, _) = self.pair();
        let opcode = match first & 0x0F {
            CONTINUATION => match self.text {
                Some(true) => Opcode::Text,
                _ => Opcode::Binary,
            },
            bits => Opcode::of(bits).unwrap_or(Opcode::Binary),
        };
        let fin = first & FIN != 0;
        if !opcode.controls() {
            let room = self.most.saturating_sub(self.message.len());
            if length > u64::try_from(room).unwrap_or(u64::MAX) {
                return Err(FrameError::TooLong);
            }
            if self.text.is_none() {
                self.text = Some(opcode == Opcode::Text);
            }
        }
        let key = self.from_client.then(|| {
            let mut key = [0; 4];
            let at = self.lengthy();
            key.copy_from_slice(self.head.get(at..at.saturating_add(4)).unwrap_or(&[0; 4]));
            key
        });
        self.head.zeroize();
        self.heard = 0;
        self.frame = Some(Frame {
            opcode,
            fin,
            // Within `most`, or within `MOST_CONTROL_BYTES`, so within a `usize`.
            left: usize::try_from(length).unwrap_or(usize::MAX),
            key,
            read: 0,
        });
        Ok(Step::Read)
    }

    /// How many bytes of the head come before the key: two, and as many of
    /// length as its second byte says.
    fn lengthy(&self) -> usize {
        match self.pair().1 & 0x7F {
            126 => 4,
            127 => 10,
            _ => 2,
        }
    }

    /// How many bytes of key the head ends with: four where it is a
    /// client's, which is masked, and none where it is a server's.
    const fn keyed(&self) -> usize {
        if self.from_client { 4 } else { 0 }
    }

    /// The first two bytes of the head being read.
    fn pair(&self) -> (u8, u8) {
        let at = |index: usize| self.head.get(index).copied().unwrap_or_default();
        (at(0), at(1))
    }

    /// The first two bytes of a frame's head, held to what each side may
    /// send the other where they agreed no extension, as soon as they are
    /// read.
    fn judged(&self) -> Result<(), FrameError> {
        let refused = |why: Broken| Err(FrameError::Protocol { why });
        let (first, second) = self.pair();
        if first & RESERVED != 0 {
            return refused(Broken::Extended);
        }
        if self.from_client && second & MASKED == 0 {
            return refused(Broken::Unmasked);
        }
        if !self.from_client && second & MASKED != 0 {
            return refused(Broken::Masked);
        }
        let fin = first & FIN != 0;
        match first & 0x0F {
            CONTINUATION if self.text.is_none() => refused(Broken::Unbegun),
            CONTINUATION => Ok(()),
            bits => match Opcode::of(bits) {
                None => refused(Broken::Opcode),
                Some(opcode) if opcode.controls() && !fin => refused(Broken::Fragmented),
                Some(opcode)
                    if opcode.controls() && usize::from(second & 0x7F) > MOST_CONTROL_BYTES =>
                {
                    refused(Broken::LongControl)
                }
                Some(opcode) if !opcode.controls() && self.text.is_some() => {
                    refused(Broken::Unfinished)
                }
                Some(_) => Ok(()),
            },
        }
    }

    /// The length the head gives the frame's payload, written in as few
    /// bytes as hold it (RFC 6455 §5.2).
    fn length(&self) -> Result<u64, FrameError> {
        let refused = |why: Broken| Err(FrameError::Protocol { why });
        let (_, second) = self.pair();
        match second & 0x7F {
            126 => {
                let mut bytes = [0; 2];
                bytes.copy_from_slice(self.head.get(2..4).unwrap_or(&[0; 2]));
                let length = u16::from_be_bytes(bytes);
                if length < 126 {
                    return refused(Broken::LongLength);
                }
                Ok(u64::from(length))
            }
            127 => {
                let mut bytes = [0; 8];
                bytes.copy_from_slice(self.head.get(2..10).unwrap_or(&[0; 8]));
                let length = u64::from_be_bytes(bytes);
                if length >> 63 != 0 {
                    return refused(Broken::HighBit);
                }
                if u16::try_from(length).is_ok() {
                    return refused(Broken::LongLength);
                }
                Ok(length)
            }
            short => Ok(u64::from(short)),
        }
    }

    /// What a frame whose payload is all read ends.
    fn ended(&mut self, opcode: Opcode, fin: bool) -> Result<Step, FrameError> {
        match opcode {
            Opcode::Ping => Ok(Step::Arrived(Arrived::Ping(Zeroizing::new(mem::take(
                &mut *self.control,
            ))))),
            Opcode::Pong => {
                self.control.zeroize();
                Ok(Step::Arrived(Arrived::Pong))
            }
            Opcode::Close => self.closed(),
            Opcode::Text | Opcode::Binary if !fin => Ok(Step::Read),
            Opcode::Text => {
                let bytes = mem::take(&mut *self.message);
                self.text = None;
                self.checked = 0;
                // Checked as it arrived, but for a character its last
                // fragment may cut short, which is read whole here.
                String::from_utf8(bytes)
                    .map(|text| Step::Arrived(Arrived::Text(text)))
                    .map_err(|refused| {
                        refused.into_bytes().zeroize();
                        FrameError::NotText
                    })
            }
            Opcode::Binary => {
                self.text = None;
                Ok(Step::Arrived(Arrived::Binary(mem::take(
                    &mut *self.message,
                ))))
            }
        }
    }

    /// A close's payload read: nothing, or a code a close may carry and a
    /// reason that is UTF-8.
    fn closed(&mut self) -> Result<Step, FrameError> {
        let refused = |why: Broken| Err(FrameError::Protocol { why });
        let payload = mem::take(&mut *self.control);
        let payload = Zeroizing::new(payload);
        let mut reader = Reader::new(&payload);
        let Ok(code) = reader.u16() else {
            if payload.is_empty() {
                return Ok(Step::Arrived(Arrived::Close(None)));
            }
            return refused(Broken::CutCode);
        };
        let reason = reader.left();
        if !sendable(code) {
            return refused(Broken::UnsentCode);
        }
        if std::str::from_utf8(reason).is_err() {
            return Err(FrameError::NotText);
        }
        Ok(Step::Arrived(Arrived::Close(Some(code))))
    }

    /// Checks the text message's bytes for UTF-8 from where they were last
    /// checked: a byte that can begin or go on with no character fails at
    /// once, and a character cut short is left for what arrives next, or
    /// for the message's end.
    fn check(&mut self) -> Result<(), FrameError> {
        let unchecked = self.message.get(self.checked..).unwrap_or_default();
        match std::str::from_utf8(unchecked) {
            Ok(_) => {
                self.checked = self.message.len();
                Ok(())
            }
            Err(error) if error.error_len().is_some() => Err(FrameError::NotText),
            Err(error) => {
                self.checked = self.checked.saturating_add(error.valid_up_to());
                Ok(())
            }
        }
    }
}

/// `bytes` added to `message`, which grows into a new buffer and wipes the
/// one it leaves, so no copy of a message is left behind where a growing
/// buffer would leave one. It grows by doubling, as far as `most`, so a
/// head that promises a long message holds no memory before its bytes
/// come.
fn held(message: &mut Zeroizing<Vec<u8>>, bytes: &[u8], most: usize) {
    let needed = message.len().saturating_add(bytes.len());
    if needed > message.capacity() {
        let doubled = message.capacity().saturating_mul(2).max(256).min(most);
        let mut grown = Zeroizing::new(Vec::with_capacity(needed.max(doubled)));
        grown.extend_from_slice(message);
        mem::swap(message, &mut grown);
    }
    message.extend_from_slice(bytes);
}

/// How much it holds, and nothing of what.
impl fmt::Debug for Frames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frames")
            .field("waiting", &self.end.saturating_sub(self.start))
            .field("message", &self.message.len())
            .field("most", &self.most)
            .field("over", &self.over)
            .field("from_client", &self.from_client)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
