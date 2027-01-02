//! `Lunarlight\Socket\Frames`, `Arrived`, `Frame` and `Close`: a
//! WebSocket's frames read by a client or by a server, the frames each
//! writes, and the codes a close carries, with no connection of their own.

use std::mem;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_socket::frame;
use zeroize::Zeroizing;

use super::{FrameError, MESSAGE, Opcode};
use crate::failure;
use crate::number::{limit, whole};
use crate::refusal::Refusal;
use crate::thrown::made_by_factories;

/// What arrived whole: a message, its fragments joined, or a control frame.
///
/// A message may carry another service's token, so what it carried is
/// behind `data()`, wiped when the object is let go, and a dump shows its
/// length alone.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Arrived")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Arrived {
    kind: Opcode,
    data: Zeroizing<Vec<u8>>,
    code: Option<u16>,
}

#[php_impl]
impl Arrived {
    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> Opcode {
        self.kind
    }

    /// The code a close carried, or `null` where it carried none or it is
    /// no close.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        self.code.map(i64::from)
    }

    /// How many bytes it carried.
    #[php(getter)]
    pub fn get_length(&self) -> i64 {
        whole(self.data.len())
    }

    /// What it carried: a text message's UTF-8, a binary message's bytes
    /// or a ping's payload, and nothing for a pong or a close.
    pub fn data(&self) -> Binary<u8> {
        Binary::from(self.data.to_vec())
    }

    /// What a dump shows: its kind, its length and a close's code.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("kind", crate::refusal::Kind::value(self.kind))?;
        shown.insert("length", self.get_length())?;
        shown.insert("code", self.get_code())?;
        Ok(shown)
    }
}

impl Arrived {
    /// What the crate's reader answered. A kind the crate may add is held
    /// as a close: this extension reads nothing of it.
    fn of(arrived: frame::Arrived) -> Self {
        let kind = match arrived {
            frame::Arrived::Text(_) => Opcode::Text,
            frame::Arrived::Binary(_) => Opcode::Binary,
            frame::Arrived::Ping(_) => Opcode::Ping,
            frame::Arrived::Pong => Opcode::Pong,
            _ => Opcode::Close,
        };
        let code = match arrived {
            frame::Arrived::Close(code) => code,
            _ => None,
        };
        let data = match arrived {
            frame::Arrived::Text(text) => Zeroizing::new(text.into_bytes()),
            frame::Arrived::Binary(bytes) => Zeroizing::new(bytes),
            frame::Arrived::Ping(bytes) => bytes,
            _ => Zeroizing::default(),
        };
        Self { kind, data, code }
    }
}

/// The frames the other side sends, read from the bytes received in
/// whatever chunks they arrive: a server's, which a client reads, or a
/// client's, each masked, which a server reads.
///
/// It takes what its side may, a message no longer than its bound, and
/// text checked for UTF-8 as its bytes arrive. Any split of the same bytes
/// gives the same arrivals and the same fault. After a close, or a fault,
/// nothing more is read.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Frames")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Frames {
    reader: frame::Frames,
    /// What the last refused chunk completed before its fault, which its
    /// `feed()` could not answer.
    before: Vec<Arrived>,
    over: bool,
}

#[php_impl]
impl Frames {
    /// The frames a server sends, which a client reads, taking messages of
    /// up to `most` bytes, `Handshake::MESSAGE` where it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `most` is below 0.
    pub fn __construct(most: Option<i64>) -> Result<Self, PhpException> {
        Ok(Self::reading(frame::Frames::new(bound(most)?)))
    }

    /// The frames a client sends, each masked, which a server reads,
    /// taking messages of up to `most` bytes.
    ///
    /// # Errors
    ///
    /// As the constructor.
    pub fn from_client(most: Option<i64>) -> Result<Self, PhpException> {
        Ok(Self::reading(frame::Frames::from_client(bound(most)?)))
    }

    /// Whether a close or a fault ended the socket, so nothing more is
    /// read.
    #[php(getter)]
    pub fn get_over(&self) -> bool {
        self.over
    }

    /// Reads `bytes`, the next received, and answers what each completes,
    /// in order.
    ///
    /// # Errors
    ///
    /// A `FrameError` where they cannot be read. What arrived before the
    /// fault is handed by `beforeFault()`, and nothing after it is read.
    #[php(sensitive(bytes))]
    pub fn feed(&mut self, bytes: BinarySlice<u8>) -> Result<Vec<Arrived>, PhpException> {
        let mut arrived = Vec::new();
        let mut rest: &[u8] = bytes.into();
        // Each pass takes at least one byte of `rest` or ends the passes,
        // and none can be taken once `rest` is empty, so they are at most
        // one more than the bytes given.
        for _ in 0..=rest.len() {
            while let Some(next) = self.reader.arrived() {
                match next {
                    Ok(next) => {
                        let next = Arrived::of(next);
                        self.over = next.kind == Opcode::Close;
                        arrived.push(next);
                    }
                    Err(fault) => {
                        self.over = true;
                        self.before = arrived;
                        return Err(FrameError::thrown(fault));
                    }
                }
            }
            // The space is empty only where bytes wait unframed, and none
            // do once what arrived is taken.
            let space = self.reader.space();
            let count = space
                .iter_mut()
                .zip(rest)
                .map(|(to, byte)| *to = *byte)
                .count();
            if count == 0 {
                break;
            }
            self.reader.filled(count);
            rest = rest.get(count..).unwrap_or_default();
        }
        Ok(arrived)
    }

    /// What the chunk last refused completed before its fault, which its
    /// `feed()` threw rather than answered; each is handed once, and none
    /// where no chunk was refused.
    pub fn before_fault(&mut self) -> Vec<Arrived> {
        mem::take(&mut self.before)
    }
}

impl Frames {
    /// `reader`, which nothing was read into yet.
    const fn reading(reader: frame::Frames) -> Self {
        Self {
            reader,
            before: Vec::new(),
            over: false,
        }
    }
}

/// The bound PHP set on a message, or `MESSAGE` where it set none.
///
/// # Errors
///
/// A `ValueError` where it is below 0.
fn bound(most: Option<i64>) -> Result<usize, PhpException> {
    most.map_or(Ok(MESSAGE), limit)
}

/// One whole frame, as a client or a server writes it.
///
/// A client masks every frame it sends with a key drawn afresh for it, and
/// a server masks none (RFC 6455 §5.1). A control frame carries at most
/// `Frame::MOST_CONTROL_BYTES` bytes, so one longer is written as nothing.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Frame")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Frame;

#[php_impl]
impl Frame {
    /// The most bytes of a control frame's payload: a close, a ping and a
    /// pong carry no more.
    const MOST_CONTROL_BYTES: i64 = 125;

    /// `payload` as one whole frame a client sends, masked with `key`,
    /// four bytes drawn for it alone, as `random_bytes(4)` draws them; or
    /// `null` for a control frame over `MOST_CONTROL_BYTES` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `key` is not four bytes.
    #[php(sensitive(payload))]
    pub fn masked(
        opcode: Opcode,
        payload: BinarySlice<u8>,
        key: BinarySlice<u8>,
    ) -> Result<Option<Binary<u8>>, PhpException> {
        let key: &[u8] = key.into();
        let key = <[u8; 4]>::try_from(key).ok();
        let key = key
            .ok_or("a key is four bytes")
            .map_err(failure::value_error)?;
        Ok(written(frame::frame(opcode.read(), payload.into(), key)))
    }

    /// `payload` as one whole frame a server sends, which it masks with no
    /// key; or `null` for a control frame over `MOST_CONTROL_BYTES` bytes.
    #[php(sensitive(payload))]
    pub fn unmasked(opcode: Opcode, payload: BinarySlice<u8>) -> Option<Binary<u8>> {
        written(frame::unmasked(opcode.read(), payload.into()))
    }
}

/// A frame the crate wrote, as PHP's string.
fn written(frame: Option<Zeroizing<Vec<u8>>>) -> Option<Binary<u8>> {
    frame.map(|frame| Binary::from(frame.to_vec()))
}

/// The codes a close carries, as RFC 6455 and IANA's registry number them.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Close")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Close;

#[php_impl]
impl Close {
    /// Whether `code` is one a close may carry: one the protocol or IANA's
    /// registry gives a meaning, or one kept for libraries (3000 to 3999)
    /// or for applications (4000 to 4999). `1005`, `1006` and `1015` say
    /// what happened to a connection and are never sent.
    pub fn sendable(code: i64) -> bool {
        u16::try_from(code).is_ok_and(frame::sendable)
    }

    /// The payload of a close that carries `code`: its two bytes where it
    /// is sendable, and nothing otherwise.
    pub fn payload(code: i64) -> Binary<u8> {
        let code = u16::try_from(code).unwrap_or_default();
        Binary::from(frame::closing(code))
    }
}
