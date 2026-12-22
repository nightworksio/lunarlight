//! gzip read: each member's header, its deflate stream, and the checksum
//! and the size it ends with.

use crate::bits::Bits;
use crate::crc::Crc;
use crate::inflate::{Out, fixed, inflate};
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

/// Reads past a text that a NUL ends, of at most `most` bytes before it.
fn text(bits: &mut Bits<'_>, most: usize, longer: Kind) -> Result<(), Kind> {
    let mut length: usize = 0;
    while bits.byte()? != 0 {
        if length >= most {
            return Err(longer);
        }
        length = length.saturating_add(1);
    }
    Ok(())
}

/// Reads past the header of the member that starts at `from`.
fn header(
    bits: &mut Bits<'_>,
    input: &[u8],
    from: usize,
    limits: Limits,
    crc: &Crc,
) -> Result<(), Kind> {
    if bits.bytes(2)? != MAGIC {
        return Err(Kind::Magic);
    }
    if bits.byte()? != DEFLATE {
        return Err(Kind::Method);
    }
    let flags = bits.byte()?;
    if flags & MEANS_NOTHING != 0 {
        return Err(Kind::Flags);
    }
    // When it was packed, how hard, and on what system: none of it is
    // read.
    bits.bytes(6)?;
    if flags & HAS_EXTRA != 0 {
        let length = usize::from(bits.short()?);
        let most = limits.most_extra_bytes();
        if length > most {
            return Err(Kind::ExtraTooLong { most });
        }
        bits.bytes(length)?;
    }
    if flags & HAS_NAME != 0 {
        let most = limits.most_name_bytes();
        text(bits, most, Kind::NameTooLong { most })?;
    }
    if flags & HAS_COMMENT != 0 {
        let most = limits.most_comment_bytes();
        text(bits, most, Kind::CommentTooLong { most })?;
    }
    if flags & HAS_CHECKSUM != 0 {
        // The lower half of the CRC-32 of the header up to here.
        let read = input.get(from..bits.place()).unwrap_or_default();
        let [low, high, ..] = crc.of(read).to_le_bytes();
        if bits.short()? != u16::from_le_bytes([low, high]) {
            return Err(Kind::HeaderChecksum);
        }
    }
    Ok(())
}

/// How the bits of a deflate stream are read: many at once, or one at a
/// time.
#[derive(Clone, Copy)]
enum By {
    Window,
    Bit,
}

/// What is made once for all that is read: the table of CRC-32, the codes
/// every reader knows, and how the bits are read.
struct Made {
    crc: Crc,
    fixed: (Table, Table),
    by: By,
}

/// Reads one member from `bits` into `out`.
fn member(
    bits: &mut Bits<'_>,
    out: &mut Out<'_>,
    input: &[u8],
    limits: Limits,
    made: &Made,
) -> Result<(), Kind> {
    let Made { crc, fixed, by } = made;
    let from = bits.place();
    header(bits, input, from, limits, crc)?;
    out.start = out.bytes.len();
    match by {
        By::Bit => inflate(bits, out, fixed)?,
        By::Window => {
            // The window takes bytes ahead of the bits it reads: wherever
            // it stops, for a refusal too, it hands back what it did not
            // read, and the input stands where the last bit was read.
            let mut window = Window::new(bits);
            let read = inflate(&mut window, out, fixed);
            window.leave();
            read?;
        }
    }
    bits.align();
    let made = out.bytes.get(out.start..).unwrap_or_default();
    if bits.long()? != crc.of(made) {
        return Err(Kind::Checksum);
    }
    // The size is said in 32 bits: what is left of it after every 4 GiB.
    let size = u64::try_from(made.len()).unwrap_or(u64::MAX) & u64::from(u32::MAX);
    if u64::from(bits.long()?) != size {
        return Err(Kind::Size);
    }
    Ok(())
}

/// The bytes the gzip `input` holds: those of each of its members, one
/// after the other, as RFC 1952 says a file of several is read.
///
/// Every member's CRC-32 and size are held, so what is answered is what
/// was packed. Nothing is answered of an input that is refused.
///
/// # Errors
///
/// The first thing wrong with `input`, as its [`Kind`] says, and where
/// the reader stood.
pub fn read(input: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    read_by(input, limits, By::Window)
}

/// What [`read`] answers, read the plainest way there is: one bit at a
/// time, each code told bit by bit and each match read out byte by byte.
///
/// It is what `read` is held against: for every input the two answer the
/// same bytes, or refuse for the same [`Kind`] at the same place, and the
/// tests and the fuzzing of this crate say so of each other. It takes
/// several times as long, so a caller that reads gzip calls `read`.
///
/// # Errors
///
/// What [`read`] refuses, as it refuses it.
pub fn read_bit_by_bit(input: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    read_by(input, limits, By::Bit)
}

/// Reads `input` within `limits`, its bits taken as `by` says.
fn read_by(input: &[u8], limits: Limits, by: By) -> Result<Vec<u8>, Error> {
    // The most bytes that may come out: the bound on them, or the bound
    // on how many come out for each that went in, whichever is less.
    let size = limits.most_output_bytes();
    let ratio = limits.most_ratio();
    let length = u64::try_from(input.len()).unwrap_or(u64::MAX);
    let by_ratio = ratio.saturating_mul(length);
    let (most, refusal) = if by_ratio < size {
        (by_ratio, Kind::Ratio { most: ratio })
    } else {
        (size, Kind::TooLarge { most: size })
    };
    let mut bytes = Vec::new();
    let mut out = Out {
        bytes: &mut bytes,
        start: 0,
        most: usize::try_from(most).unwrap_or(usize::MAX),
        refusal,
        empty: 0,
        most_empty: limits.most_empty_blocks(),
    };
    let made = Made {
        crc: Crc::new(),
        fixed: fixed(),
        by,
    };
    let mut bits = Bits::new(input);
    let mut members: usize = 0;
    loop {
        let most = limits.most_members();
        let read = if members >= most {
            Err(Kind::TooManyMembers { most })
        } else {
            member(&mut bits, &mut out, input, limits, &made)
        };
        if let Err(kind) = read {
            return Err(Error::at(kind, bits.place()));
        }
        members = members.saturating_add(1);
        if bits.ended() {
            break;
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
