//! gzip read in pieces: each member's header a field at a time, its
//! deflate stream a block's codes and a symbol at a time, and the checksum
//! and the size it ends with. What is made is handed on as it is made, and
//! what a match may reach back to is kept.
//!
//! Each of those steps is read whole or not at all. Where the input given
//! so far ends in the middle of one, it is read again from its first bit
//! once more has come. A stored block and an extra field are known by
//! their length to be cut short before a byte of them is read, and no
//! other step is longer than a block's codes, a few hundred bytes, so a
//! piece costs no more than that again.

use std::fmt;

use crate::bits::{Bits, Source};
use crate::crc::Crc;
use crate::inflate::{Out, fixed, own, stored, symbol};
use crate::table::Table;
use crate::window::Window;
use crate::{Error, Kind, Limits};

/// The two bytes every member starts with.
const MAGIC: [u8; 2] = [0x1F, 0x8B];

/// The one method gzip has: deflate.
const DEFLATE: u8 = 8;

/// The flags of a header: that it has a checksum of its own, an extra
/// field, a name and a comment, and the bits that mean nothing.
const HAS_CHECKSUM: u8 = 0x02;
const HAS_EXTRA: u8 = 0x04;
const HAS_NAME: u8 = 0x08;
const HAS_COMMENT: u8 = 0x10;
const MEANS_NOTHING: u8 = 0xE0;

/// How far back a match reaches (RFC 1951, section 2): what an
/// [`Unpacker`] keeps of the bytes it has handed on.
const WINDOW: usize = 1 << 15;

/// How the bits of a deflate stream are read: many at once, or one at a
/// time.
#[derive(Debug, Clone, Copy)]
pub(crate) enum By {
    Window,
    Bit,
}

/// What is read next.
enum State {
    /// A member's first ten bytes, or nothing where the input ends after
    /// a member.
    Member,
    /// The extra field of a header with `flags`.
    Extra { flags: u8 },
    /// The next byte of a header's name or comment, as `field` says, of
    /// which `length` are read.
    Text { flags: u8, field: u8, length: usize },
    /// The header's own checksum.
    Check,
    /// A block's first three bits and, for a stored block, all of it.
    Block,
    /// The next symbol of a block packed by a code of its `own` or by the
    /// one every reader knows; whether it is the last block; and how many
    /// bytes were made before it.
    Packed {
        own: Option<(Table, Table)>,
        last: bool,
        before: usize,
    },
    /// A member's CRC-32 and size.
    Trailer,
}

/// What follows the fields of a header with `flags` up to its extra field:
/// the next one it has, or its deflate stream.
fn from_extra(flags: u8) -> State {
    if flags & HAS_EXTRA != 0 {
        State::Extra { flags }
    } else {
        from_text(flags, HAS_NAME)
    }
}

/// What follows the fields before `field`, the name or the comment.
fn from_text(flags: u8, field: u8) -> State {
    if flags & field != 0 {
        State::Text {
            flags,
            field,
            length: 0,
        }
    } else {
        after_text(flags, field)
    }
}

/// What follows `field`, the name or the comment: the comment after the
/// name, and the header's checksum after the comment.
fn after_text(flags: u8, field: u8) -> State {
    if field == HAS_NAME {
        from_text(flags, HAS_COMMENT)
    } else if flags & HAS_CHECKSUM != 0 {
        State::Check
    } else {
        State::Block
    }
}

/// gzip read in pieces, for a stream: bytes go in as they come, and each
/// call answers the bytes they hold that are ready.
///
/// The pieces one after the other are what [`read`](crate::read) answers
/// of the whole, and a refusal is the one it gives, of the same [`Kind`]
/// at the same place, wherever the input was cut. It keeps the last 32 KiB
/// it made, which a match may reach back to, and the bytes of a step that
/// has not wholly come; its `Debug` shows how many wait and none of them.
///
/// The bound on how many bytes come out for each that went in is held to
/// the bytes given so far: where a piece would make more, what it makes
/// waits for the next, and only [`finish`](Self::finish) refuses it, as
/// `read` does. The other limits are held as `read` holds them, and the
/// end of the input is held at the finish.
///
/// ```
/// use lunarlight_gzip::{Limits, Unpacker, read, write};
///
/// let packed = write(b"one line\none line\n");
/// let (head, tail) = packed.split_at(9);
/// let mut unpacker = Unpacker::new(Limits::new());
/// let mut read_out = unpacker.push(head)?;
/// read_out.extend(unpacker.push(tail)?);
/// unpacker.finish()?;
/// assert_eq!(read_out, read(&packed, Limits::new())?);
/// # Ok::<(), lunarlight_gzip::Error>(())
/// ```
pub struct Unpacker {
    limits: Limits,
    by: By,
    crc: Crc,
    /// The codes every reader knows, made once.
    fixed: (Table, Table),
    state: State,
    out: Out,
    /// How many members were started.
    members: usize,
    /// The CRC-32 of the header read so far.
    header: u32,
    /// The CRC-32 of the member's bytes summed so far, and the first of
    /// the bytes kept that is not summed yet.
    sum: u32,
    summed: usize,
    /// How many bytes were made before this member's first.
    from: usize,
    /// The first of the bytes kept that is not handed on yet.
    handed: usize,
    /// How many bytes were given.
    given: usize,
    /// The bytes given and not read yet, from the byte a step starts in.
    held: Vec<u8>,
    /// Where the first of those is in all that was given, and how many of
    /// its bits are read.
    base: usize,
    bit: u32,
    /// What was refused, which is refused again.
    refused: Option<Error>,
}

impl Unpacker {
    /// A reader nothing has been given to, within `limits`.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self::by(limits, By::Window)
    }

    /// A reader within `limits` whose bits are read as `by` says.
    pub(crate) fn by(limits: Limits, by: By) -> Self {
        Self {
            limits,
            by,
            crc: Crc::new(),
            fixed: fixed(),
            state: State::Member,
            out: Out {
                bytes: Vec::new(),
                gone: 0,
                start: 0,
                most: 0,
                refusal: Kind::TooLarge { most: 0 },
                empty: 0,
                most_empty: limits.most_empty_blocks(),
            },
            members: 0,
            header: 0,
            sum: 0,
            summed: 0,
            from: 0,
            handed: 0,
            given: 0,
            held: Vec::new(),
            base: 0,
            bit: 0,
            refused: None,
        }
    }

    /// Takes `input`, and answers the bytes that are ready: nothing,
    /// often, where a header or the end of a member came.
    ///
    /// # Errors
    ///
    /// The first thing wrong with what was given, as [`read`](crate::read)
    /// refuses it, and that again for every call after.
    pub fn push(&mut self, input: &[u8]) -> Result<Vec<u8>, Error> {
        self.take(input, false)?;
        Ok(self.hand_on())
    }

    /// Holds that what was given ends where its last member does.
    ///
    /// Every byte the input holds was answered by [`push`](Self::push):
    /// what a step waited for there is not coming, so it is refused here.
    ///
    /// # Errors
    ///
    /// What [`push`](Self::push) refuses; an input that ends before its
    /// last member does; and one that, whole, holds more than the ratio
    /// lets out.
    pub fn finish(mut self) -> Result<(), Error> {
        self.take(&[], true)
    }

    /// Reads `input` after what is held, as far as it goes: to its end,
    /// where it is the `last`.
    fn take(&mut self, input: &[u8], last: bool) -> Result<(), Error> {
        if let Some(error) = self.refused {
            return Err(error);
        }
        self.given = self.given.saturating_add(input.len());
        let mut held = std::mem::take(&mut self.held);
        if held.is_empty() {
            let read = self.run(input, last)?;
            held.extend_from_slice(input.get(read..).unwrap_or_default());
        } else {
            held.extend_from_slice(input);
            let read = self.run(&held, last)?;
            held.drain(..read.min(held.len()));
        }
        self.held = held;
        Ok(())
    }

    /// Reads `input`, which starts where the last step stopped, step after
    /// step, and answers how many of its bytes are read: those before the
    /// one the next step starts in.
    fn run(&mut self, input: &[u8], last: bool) -> Result<usize, Error> {
        // The most bytes that may come out: the bound on them, or the bound
        // on how many come out for each that went in, whichever is less.
        let size = self.limits.most_output_bytes();
        let ratio = self.limits.most_ratio();
        let given = u64::try_from(self.given).unwrap_or(u64::MAX);
        let by_ratio = ratio.saturating_mul(given);
        let (most, refusal) = if by_ratio < size {
            (by_ratio, Kind::Ratio { most: ratio })
        } else {
            (size, Kind::TooLarge { most: size })
        };
        self.out.most = usize::try_from(most).unwrap_or(usize::MAX);
        self.out.refusal = refusal;
        let mut bits = Bits::new(input);
        let stopped = match self.by {
            By::Bit => self.steps(&mut bits, last),
            By::Window => {
                // The window takes bytes ahead of the bits it reads:
                // wherever it stops, for a refusal too, it hands back what
                // it did not read, and the input stands where the last bit
                // was read.
                let mut window = Window::new(&mut bits);
                let stopped = self.steps(&mut window, last);
                window.leave();
                stopped
            }
        };
        match stopped {
            Ok((at, bit)) => {
                self.base = self.base.saturating_add(at);
                self.bit = bit;
                Ok(at)
            }
            Err(kind) => {
                let error = Error::new(kind, self.base.saturating_add(bits.place()));
                self.refused = Some(error);
                Err(error)
            }
        }
    }

    /// Reads step after step from `source`, and answers where the one
    /// that waits for more starts.
    ///
    /// Where more is to come, a step cut short waits for it, and so does
    /// one that would make more than the ratio lets the bytes given so far
    /// make: more given lets more out. A ratio of nothing lets nothing out
    /// however much is given, so that is refused at once.
    fn steps<'i, S: Source<'i>>(
        &mut self,
        source: &mut S,
        last: bool,
    ) -> Result<(usize, u32), Kind> {
        // The bits of the first byte the last step read before it stopped.
        let [read, ..] = self.bit.to_le_bytes();
        source.number(read)?;
        loop {
            let mark = source.mark();
            match self.step(source) {
                Ok(true) => {}
                Ok(false) => return Ok(mark),
                Err(Kind::Truncated) if !last => return Ok(mark),
                Err(Kind::Ratio { most }) if !last && most > 0 => return Ok(mark),
                Err(kind) => return Err(kind),
            }
        }
    }

    /// Reads the next step from `source`, and answers whether there was
    /// one: there is none where the input ends after a member.
    ///
    /// A step changes nothing until every bit of it is read and every
    /// bound held, so one that is cut short is read again from its start.
    fn step<'i, S: Source<'i>>(&mut self, source: &mut S) -> Result<bool, Kind> {
        match &self.state {
            State::Member => return self.member(source.whole()),
            State::Extra { flags } => {
                let flags = *flags;
                self.extra(source.whole(), flags)?;
            }
            State::Text {
                flags,
                field,
                length,
            } => {
                let (flags, field, length) = (*flags, *field, *length);
                self.text(source.whole(), flags, field, length)?;
            }
            State::Check => {
                // The lower half of the CRC-32 of the header up to here.
                let [low, high, ..] = self.header.to_le_bytes();
                if source.whole().short()? != u16::from_le_bytes([low, high]) {
                    return Err(Kind::HeaderChecksum);
                }
                self.state = State::Block;
            }
            State::Block => self.block(source)?,
            State::Packed { own, last, before } => {
                let (literals, distances) = own.as_ref().unwrap_or(&self.fixed);
                if symbol(source, &mut self.out, literals, distances)? {
                    let (last, before) = (*last, *before);
                    self.ended(before, last)?;
                }
            }
            State::Trailer => self.trailer(source.whole())?,
        }
        Ok(true)
    }

    /// A member's first ten bytes, where they are not the end of the input
    /// after a member, and what is held of it from there.
    fn member(&mut self, bits: &mut Bits<'_>) -> Result<bool, Kind> {
        if self.members > 0 && bits.ended() {
            return Ok(false);
        }
        let most = self.limits.most_members();
        if self.members >= most {
            return Err(Kind::TooManyMembers { most });
        }
        let magic = bits.bytes(2)?;
        if magic != MAGIC {
            return Err(Kind::Magic);
        }
        let method = bits.byte()?;
        if method != DEFLATE {
            return Err(Kind::Method);
        }
        let flags = bits.byte()?;
        if flags & MEANS_NOTHING != 0 {
            return Err(Kind::Flags);
        }
        // When it was packed, how hard, and on what system: none of it is
        // read.
        let rest = bits.bytes(6)?;
        let header = self.crc.after(0, magic);
        let header = self.crc.after(header, &[method, flags]);
        self.header = self.crc.after(header, rest);
        self.members = self.members.saturating_add(1);
        self.out.start = self.out.bytes.len();
        self.summed = self.out.bytes.len();
        self.sum = 0;
        self.from = self.out.made();
        self.state = from_extra(flags);
        Ok(true)
    }

    /// The extra field of a header with `flags`, read past within its
    /// bound.
    fn extra(&mut self, bits: &mut Bits<'_>, flags: u8) -> Result<(), Kind> {
        let said = bits.short()?;
        let most = self.limits.most_extra_bytes();
        if usize::from(said) > most {
            return Err(Kind::ExtraTooLong { most });
        }
        let field = bits.bytes(usize::from(said))?;
        let header = self.crc.after(self.header, &said.to_le_bytes());
        self.header = self.crc.after(header, field);
        self.state = from_text(flags, HAS_NAME);
        Ok(())
    }

    /// The next byte of `field`, a name or a comment that a NUL ends, of
    /// which `length` are read, within its bound.
    fn text(
        &mut self,
        bits: &mut Bits<'_>,
        flags: u8,
        field: u8,
        length: usize,
    ) -> Result<(), Kind> {
        let byte = bits.byte()?;
        if byte == 0 {
            self.state = after_text(flags, field);
        } else {
            let (most, longer) = if field == HAS_NAME {
                let most = self.limits.most_name_bytes();
                (most, Kind::NameTooLong { most })
            } else {
                let most = self.limits.most_comment_bytes();
                (most, Kind::CommentTooLong { most })
            };
            if length >= most {
                return Err(longer);
            }
            self.state = State::Text {
                flags,
                field,
                length: length.saturating_add(1),
            };
        }
        self.header = self.crc.after(self.header, &[byte]);
        Ok(())
    }

    /// A block's first three bits, and a stored block whole.
    fn block<'i, S: Source<'i>>(&mut self, source: &mut S) -> Result<(), Kind> {
        let last = source.number(1)? == 1;
        let before = self.out.made();
        match source.number(2)? {
            0 => {
                stored(source.whole(), &mut self.out)?;
                self.ended(before, last)
            }
            1 => {
                self.state = State::Packed {
                    own: None,
                    last,
                    before,
                };
                Ok(())
            }
            2 => {
                let own = own(source)?;
                self.state = State::Packed {
                    own: Some(own),
                    last,
                    before,
                };
                Ok(())
            }
            _ => Err(Kind::BlockType),
        }
    }

    /// A member's CRC-32 and size, held to the bytes it made.
    fn trailer(&mut self, bits: &mut Bits<'_>) -> Result<(), Kind> {
        self.sum_up();
        let made = self.out.made().saturating_sub(self.from);
        bits.align();
        if bits.long()? != self.sum {
            return Err(Kind::Checksum);
        }
        // The size is said in 32 bits: what is left of it after every
        // 4 GiB.
        let size = u64::try_from(made).unwrap_or(u64::MAX) & u64::from(u32::MAX);
        if u64::from(bits.long()?) != size {
            return Err(Kind::Size);
        }
        self.state = State::Member;
        Ok(())
    }

    /// Ends a block that started when `before` bytes were made, and is the
    /// `last` of its member or not.
    ///
    /// A block that holds nothing costs a reader its header and gives it
    /// no byte that a bound on the bytes counts, so those are counted
    /// themselves.
    fn ended(&mut self, before: usize, last: bool) -> Result<(), Kind> {
        if self.out.made() == before {
            self.out.empty = self.out.empty.saturating_add(1);
            if self.out.empty > self.out.most_empty {
                let most = self.out.most_empty;
                return Err(Kind::TooManyEmptyBlocks { most });
            }
        }
        self.state = if last { State::Trailer } else { State::Block };
        Ok(())
    }

    /// Adds the bytes made since the last sum to the member's CRC-32.
    fn sum_up(&mut self) {
        let made = self.out.bytes.get(self.summed..).unwrap_or_default();
        self.sum = self.crc.after(self.sum, made);
        self.summed = self.out.bytes.len();
    }

    /// The bytes made and not handed on yet; of those, and those before,
    /// only what a match may reach back to is kept.
    fn hand_on(&mut self) -> Vec<u8> {
        self.sum_up();
        let ready = self
            .out
            .bytes
            .get(self.handed..)
            .unwrap_or_default()
            .to_vec();
        let gone = self.out.bytes.len().saturating_sub(WINDOW);
        self.out.bytes.drain(..gone);
        self.out.gone = self.out.gone.saturating_add(gone);
        self.out.start = self.out.start.saturating_sub(gone);
        self.summed = self.out.bytes.len();
        self.handed = self.out.bytes.len();
        ready
    }
}

impl Default for Unpacker {
    fn default() -> Self {
        Self::new(Limits::new())
    }
}

/// How many bytes given wait to be read, and none of them nor any made.
impl fmt::Debug for Unpacker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unpacker")
            .field("waiting", &self.held.len())
            .finish_non_exhaustive()
    }
}

/// The bytes the gzip `input` holds, read whole, its bits read as `by`
/// says.
pub(crate) fn whole(input: &[u8], limits: Limits, by: By) -> Result<Vec<u8>, Error> {
    let mut unpacker = Unpacker::by(limits, by);
    unpacker.given = input.len();
    unpacker.run(input, true)?;
    Ok(unpacker.out.bytes)
}

#[cfg(test)]
mod tests;
