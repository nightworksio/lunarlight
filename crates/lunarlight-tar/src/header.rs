//! One header of an archive: a block of 512 bytes, its fields at the places
//! POSIX gives them.

use std::borrow::Cow;

use crate::entry::MODE;
use crate::{EntryKind, Kind};

/// How many bytes a block is: a header is one, and what an entry holds is
/// padded to a whole number of them.
pub(crate) const BLOCK: usize = 512;

/// Where the checksum is in a header, and how long.
const CHECKSUM: (usize, usize) = (148, 8);

/// What a header written by POSIX's `ustar` says it is, with its version.
pub(crate) const USTAR: &[u8] = b"ustar\x0000";

/// What a header written by GNU tar says it is.
const GNU: &[u8] = b"ustar  \0";

/// What a header is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Type {
    /// An entry of this kind.
    Entry(EntryKind),
    /// A sparse file as GNU writes one, whose header may go on in the
    /// blocks after it.
    Sparse,
    /// pax's records about the entry after it.
    Pax,
    /// pax's records about every entry after it.
    Global,
    /// GNU's name of the entry after it, longer than a header holds.
    LongName,
    /// GNU's link target of the entry after it, longer than a header holds.
    LongLink,
}

/// A header, read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Header<'a> {
    /// What it is of.
    pub(crate) kind: Type,
    /// The name it holds, up to its first NUL.
    pub(crate) name: &'a [u8],
    /// What ustar puts before the name and a `/`; empty in any other
    /// format, which keeps other things there.
    pub(crate) prefix: &'a [u8],
    /// Its permission bits.
    pub(crate) mode: u32,
    /// How many bytes it says follow it.
    pub(crate) size: u64,
    /// Whose it says what it is of is, and when that was changed, each
    /// where it is a number.
    pub(crate) user: Option<u64>,
    pub(crate) group: Option<u64>,
    pub(crate) modified: Option<i64>,
}

impl<'a> Header<'a> {
    /// The path it names: its name, after its prefix and a `/` where it
    /// has one.
    pub(crate) fn path(&self) -> Cow<'a, [u8]> {
        if self.prefix.is_empty() {
            return Cow::Borrowed(self.name);
        }
        let mut whole = self.prefix.to_vec();
        whole.push(b'/');
        whole.extend_from_slice(self.name);
        Cow::Owned(whole)
    }
}

/// The `length` bytes of `block` from `from`.
fn field(block: &[u8], from: usize, length: usize) -> &[u8] {
    block
        .get(from..from.saturating_add(length))
        .unwrap_or_default()
}

/// `field` up to its first NUL: how a header holds a text shorter than its
/// field.
pub(crate) fn text(field: &[u8]) -> &[u8] {
    field.split(|byte| *byte == 0).next().unwrap_or_default()
}

/// Whether `block` is all NULs, as each of the two blocks that end an
/// archive is.
pub(crate) fn blank(block: &[u8]) -> bool {
    block.iter().all(|byte| *byte == 0)
}

/// The number `field` holds in octal: digits after any spaces, ended by a
/// space, a NUL or the field's end, with nothing but those after them. An
/// empty field is 0, as the first tar left one.
fn octal(field: &[u8]) -> Option<u64> {
    let mut value: u64 = 0;
    let mut ended = false;
    for byte in field.iter().skip_while(|byte| **byte == b' ') {
        match byte {
            b'0'..=b'7' if !ended => {
                // Eight times a number ends in three bits clear, which the
                // digit is added as.
                let digit = u64::from(byte.saturating_sub(b'0'));
                value = value.checked_mul(8)?.checked_add(digit)?;
            }
            b' ' | 0 => ended = true,
            _ => return None,
        }
    }
    Some(value)
}

/// The size `field` holds: in octal, or as GNU writes one too large for
/// that, a byte `0x80` and then the number in base 256.
fn size(field: &[u8]) -> Option<u64> {
    match field.split_first() {
        Some((0x80, digits)) => digits.iter().try_fold(0_u64, |value, digit| {
            value.checked_mul(256)?.checked_add(u64::from(*digit))
        }),
        _ => octal(field),
    }
}

/// The time `field` holds: a number as [`size`] reads one, or one below zero
/// as GNU writes it, a byte `0xff` and the rest of a number in base 256 that
/// counts back from there.
fn time(field: &[u8]) -> Option<i64> {
    let Some((0xff, digits)) = field.split_first() else {
        return size(field).and_then(|seconds| i64::try_from(seconds).ok());
    };
    // Each digit told from 255 is the number that counts back from -1.
    let back = digits.iter().try_fold(0_i64, |value, digit| {
        value.checked_mul(256)?.checked_add(i64::from(!digit))
    })?;
    (-1_i64).checked_sub(back)
}

/// The sum of the bytes of `block`, its checksum's own field counted as
/// spaces, which is what a header's checksum is.
fn sum(block: &[u8]) -> u64 {
    let checksum = CHECKSUM.0..CHECKSUM.0.saturating_add(CHECKSUM.1);
    let counted = |(at, byte): (usize, &u8)| {
        if checksum.contains(&at) {
            u64::from(b' ')
        } else {
            u64::from(*byte)
        }
    };
    block.iter().enumerate().map(counted).sum()
}

/// What a header with the type flag `flag` is of; nothing for one that says
/// more of the entry after it in a way this reader does not know, as the
/// oldest GNU tar's long names and the records of Solaris do: that entry
/// would be told by a name that is not its own.
fn kind(flag: u8) -> Option<Type> {
    let kind = match flag {
        // The first tar wrote a NUL for a file, and `7` is a file a writer
        // asked to be kept in one piece.
        b'0' | 0 | b'7' => Type::Entry(EntryKind::File),
        b'1' => Type::Entry(EntryKind::HardLink),
        b'2' => Type::Entry(EntryKind::SymbolicLink),
        b'3' => Type::Entry(EntryKind::CharacterDevice),
        b'4' => Type::Entry(EntryKind::BlockDevice),
        b'5' => Type::Entry(EntryKind::Directory),
        b'6' => Type::Entry(EntryKind::Fifo),
        b'x' => Type::Pax,
        b'g' => Type::Global,
        b'L' => Type::LongName,
        b'K' => Type::LongLink,
        b'S' => Type::Sparse,
        b'N' | b'X' => return None,
        // A type of a writer's own holds as many bytes as it says, as POSIX
        // has a reader take one.
        _ => Type::Entry(EntryKind::Other),
    };
    Some(kind)
}

/// Whether the header of a sparse file goes on in the block after `block`,
/// which is that header, or a part of it where `further` says so.
pub(crate) fn goes_on(block: &[u8], further: bool) -> bool {
    let at = if further { 504 } else { 482 };
    !blank(field(block, at, 1))
}

/// The header `block` is.
///
/// # Errors
///
/// [`Kind::Checksum`] where its checksum is no number or not the sum of
/// its bytes, [`Kind::Header`] where its format is none this reader knows
/// or its mode or size is no number, and [`Kind::Unsupported`] where it
/// says more of the next one in a way this reader does not know.
pub(crate) fn read(block: &[u8]) -> Result<Header<'_>, Kind> {
    // The checksum is held first: a block that is no header at all is told
    // as that, whatever its other fields happen to hold.
    let said = octal(field(block, CHECKSUM.0, CHECKSUM.1));
    if said != Some(sum(block)) {
        return Err(Kind::Checksum);
    }
    let format = field(block, 257, 8);
    let prefix = match format {
        USTAR => text(field(block, 345, 155)),
        // GNU keeps times there, and the first tar nothing.
        GNU => &[],
        first if blank(first) => &[],
        _ => return Err(Kind::Header),
    };
    let mode = octal(field(block, 100, 8)).ok_or(Kind::Header)?;
    let flag = field(block, 156, 1).first().copied().unwrap_or_default();
    Ok(Header {
        kind: kind(flag).ok_or(Kind::Unsupported)?,
        name: text(field(block, 0, 100)),
        prefix,
        // The bits above the twelve of a mode say what the entry is, which
        // its type says already. Twelve bits are a `u32` on any machine.
        mode: u32::try_from(mode & u64::from(MODE)).unwrap_or_default(),
        size: size(field(block, 124, 12)).ok_or(Kind::Header)?,
        user: size(field(block, 108, 8)),
        group: size(field(block, 116, 8)),
        modified: time(field(block, 136, 12)),
    })
}

#[cfg(test)]
mod tests;
