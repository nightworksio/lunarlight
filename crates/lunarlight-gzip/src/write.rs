//! gzip written: one member whose header says neither when nor where it
//! was made, over deflate blocks of a fixed number of bytes.
//!
//! What is packed is cut into blocks by its bytes alone, never by the
//! pieces it came in, so the same bytes are the same gzip on every host,
//! at every time and however a stream was cut. Only a caller that asks for
//! what was held back, with [`Packer::flush`], moves where a block ends.

use std::fmt;

use crate::crc::Crc;

mod block;
mod code;
mod matches;
mod put;

use matches::Places;
use put::Put;

/// How many bytes of the input a block packs: a [`Packer`] holds back no
/// more than this many before it packs them.
pub(crate) const BLOCK: usize = 1 << 15;

/// How far back a match reaches, which is as far as deflate reads (RFC
/// 1951, section 2): what a [`Packer`] keeps of the blocks before, at
/// least.
const WINDOW: usize = 1 << 15;

/// The most a [`Packer`] keeps of the blocks before. What no match reaches
/// is forgotten once more than this is kept, and not after each block: to
/// forget costs a step for each place that is kept, which a block of a few
/// bytes, as each flush makes, is not to cost.
const MOST_KEPT: usize = 2 * WINDOW;

/// A member's header (RFC 1952, section 2.3): gzip's two bytes, deflate,
/// no flag, no time, nothing said of how hard it was packed, and a system
/// that is not known. A time or a host's name would make two gzips of one
/// file differ, and tell a stranger of the host.
const HEADER: [u8; 10] = [0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];

/// The gzip of `input`, one member.
///
/// The same bytes are always the same gzip. Bytes that do not pack are
/// stored as they are, so no gzip is longer than its input by more than 20
/// bytes and 6 for each 32 KiB of it, begun or whole.
///
/// What is packed as one tells by its length how alike its parts are. An
/// answer that holds a secret beside something a stranger chose gives the
/// secret away, one guess at a time, however it is encrypted after: it is
/// not packed.
///
/// ```
/// use lunarlight_gzip::{Limits, read, write};
///
/// let packed = write(b"one line\none line\none line\n");
/// assert!(packed.len() < 40);
/// assert_eq!(read(&packed, Limits::new())?, b"one line\none line\none line\n");
/// # Ok::<(), lunarlight_gzip::Error>(())
/// ```
#[must_use]
pub fn write(input: &[u8]) -> Vec<u8> {
    let mut gzip = Packer::new();
    let mut packed = gzip.push(input);
    packed.extend_from_slice(&gzip.finish());
    packed
}

/// One member of gzip written in pieces, for a stream: bytes go in as they
/// come, and each call answers the bytes of gzip that are ready.
///
/// The pieces one after the other are what [`write()`] makes of the whole.
/// It holds at most 96 KiB of what went in: the bytes no block is made of
/// yet, and those a match may reach back to. Its `Debug` shows none.
///
/// ```
/// use lunarlight_gzip::{Packer, write};
///
/// let mut packer = Packer::new();
/// let mut packed = packer.push(b"one ");
/// packed.extend(packer.push(b"line\n"));
/// packed.extend(packer.finish());
/// assert_eq!(packed, write(b"one line\n"));
/// ```
pub struct Packer {
    crc: Crc,
    /// The CRC-32 of every byte that went in.
    sum: u32,
    /// How many bytes went in, less every 4 GiB, as a member says it.
    size: u32,
    /// The bytes a match may reach back to, and after them those no block
    /// is made of yet.
    window: Vec<u8>,
    /// How many of the window's bytes are packed already.
    packed: usize,
    /// Where the window's bytes are the same as others of it.
    places: Places,
    put: Put,
}

impl Packer {
    /// A member nothing has gone into.
    #[must_use]
    pub fn new() -> Self {
        Self {
            crc: Crc::new(),
            sum: 0,
            size: 0,
            window: Vec::new(),
            packed: 0,
            places: Places::new(),
            put: Put::after(&HEADER),
        }
    }

    /// Takes `input`, and answers the gzip that is ready: nothing, often,
    /// as a block is packed once it is whole.
    #[must_use = "the bytes answered are part of the gzip"]
    pub fn push(&mut self, input: &[u8]) -> Vec<u8> {
        self.sum = self.crc.after(self.sum, input);
        // The size is said in 32 bits: the low ones of the count.
        let [a, b, c, d, ..] = input.len().to_le_bytes();
        self.size = self.size.wrapping_add(u32::from_le_bytes([a, b, c, d]));
        let room = BLOCK.saturating_sub(self.waiting().len());
        let (first, rest) = input.split_at(room.min(input.len()));
        self.take(first);
        for piece in rest.chunks(BLOCK) {
            self.take(piece);
        }
        self.put.ready()
    }

    /// Packs every byte that went in, whole block or not, and answers the
    /// gzip up to and with them, which a reader reads without waiting for
    /// more: for a stream whose reader is owed what was written so far.
    ///
    /// Each flush costs five bytes or so and packs less well, so it is
    /// asked for where a reader waits and not after every piece. It leaves
    /// a block that holds nothing, which a reader may bound:
    /// [`Limits::EMPTY_BLOCKS`](crate::Limits::EMPTY_BLOCKS) is this
    /// crate's own. Where nothing went in since the last, nothing is made.
    #[must_use = "the bytes answered are part of the gzip"]
    pub fn flush(&mut self) -> Vec<u8> {
        let waited = !self.waiting().is_empty();
        if waited {
            self.pack(false);
        }
        // The last bits of a block that was made whole wait for a byte to be
        // filled, whether it is made here or was before. A stored block of
        // nothing ends on a whole byte.
        if waited || !self.put.is_whole() {
            block::stored(&mut self.put, &[], false);
        }
        self.put.ready()
    }

    /// Packs what is left and ends the member with its CRC-32 and its size.
    #[must_use = "the bytes answered are the end of the gzip"]
    pub fn finish(mut self) -> Vec<u8> {
        self.pack(true);
        self.put.align();
        self.put.bytes(&self.sum.to_le_bytes());
        self.put.bytes(&self.size.to_le_bytes());
        self.put.ready()
    }

    /// The bytes that went in and that no block is made of yet.
    fn waiting(&self) -> &[u8] {
        self.window.get(self.packed..).unwrap_or_default()
    }

    /// Takes `piece`, no longer than what is left of a block, and packs the
    /// block it makes whole.
    fn take(&mut self, piece: &[u8]) {
        self.window.extend_from_slice(piece);
        if self.waiting().len() == BLOCK {
            self.pack(false);
        }
    }

    /// Packs the bytes that wait as a block, the last one or not, and
    /// forgets those no later match reaches where more than [`MOST_KEPT`] are
    /// kept.
    fn pack(&mut self, last: bool) {
        let places = &mut self.places;
        block::write(&mut self.put, places, &self.window, self.packed, last);
        if self.window.len() > MOST_KEPT {
            let forgotten = self.window.len().saturating_sub(WINDOW);
            self.window.drain(..forgotten);
            self.places.forget(forgotten);
        }
        self.packed = self.window.len();
    }
}

impl Default for Packer {
    fn default() -> Self {
        Self::new()
    }
}

/// How many bytes wait, and none of them.
impl fmt::Debug for Packer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packer")
            .field("waiting", &self.waiting().len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
