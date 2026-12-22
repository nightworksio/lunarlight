//! An archive written: a header for each entry, what a file holds filled
//! to a whole block, and the two empty blocks that end it.

use crate::header::{BLOCK, USTAR};
use crate::{Entry, EntryKind};

/// How many bytes of a name a header holds.
const NAME: usize = 100;

/// What the header of pax's records is named, as other writers name it:
/// a reader that knows no pax unpacks it as a file of that name.
const PAX_NAME: &[u8] = b"././@PaxHeader";

/// The largest size eleven octal digits hold.
const MOST_OCTAL: u64 = 0o77_777_777_777;

/// The owner, the group and the time of every entry: none.
const NONE: &[u8] = b"0000000\0";
const NEVER: &[u8] = b"00000000000\0";

/// The type flag an entry of `kind` is written with.
const fn flag(kind: EntryKind) -> u8 {
    match kind {
        EntryKind::File => b'0',
        EntryKind::HardLink => b'1',
        EntryKind::SymbolicLink => b'2',
        EntryKind::CharacterDevice => b'3',
        EntryKind::BlockDevice => b'4',
        EntryKind::Directory => b'5',
        EntryKind::Fifo => b'6',
    }
}

/// Writes a field of `width` bytes after `block`: as much of `bytes` as
/// it holds, and NULs to fill it.
fn put(block: &mut Vec<u8>, bytes: &[u8], width: usize) {
    let end = block.len().saturating_add(width);
    block.extend(bytes.iter().take(width));
    block.resize(end, 0);
}

/// The twelve bytes a header says `size` in: eleven octal digits and a
/// NUL, or, for a size they do not hold, a byte `0x80` and the number in
/// base 256, as GNU tar writes one.
fn size_field(size: u64) -> Vec<u8> {
    if size <= MOST_OCTAL {
        return format!("{size:011o}\0").into_bytes();
    }
    let mut field = vec![0x80, 0, 0, 0];
    field.extend_from_slice(&size.to_be_bytes());
    field
}

/// A ustar header that names `name`, of the type `flag`, with `mode` and
/// the checksum of its own bytes, that says `size` bytes follow it.
fn header(name: &[u8], flag: u8, mode: u32, size: u64) -> Vec<u8> {
    let mut block = Vec::with_capacity(BLOCK);
    put(&mut block, name, NAME);
    put(&mut block, format!("{mode:07o}\0").as_bytes(), 8);
    put(&mut block, NONE, 8);
    put(&mut block, NONE, 8);
    put(&mut block, &size_field(size), 12);
    put(&mut block, NEVER, 12);
    // What follows the checksum: the type, no link's target, the format,
    // and no owner's name, device or prefix, to the block's end.
    let mut rest = vec![flag];
    put(&mut rest, &[], 100);
    put(&mut rest, USTAR, 8);
    put(&mut rest, &[], 247);
    // The checksum's own eight bytes count as spaces.
    let sum: u64 = block.iter().chain(&rest).map(|byte| u64::from(*byte)).sum();
    let sum = sum.saturating_add(u64::from(b' ').saturating_mul(8));
    block.extend_from_slice(format!("{sum:06o}\0 ").as_bytes());
    block.append(&mut rest);
    block
}

/// The pax record of `key` and `value`: its length in decimal, a space,
/// the key, `=`, the value and a line end, the length counting every byte
/// of the record, its own digits among them.
fn record(key: &[u8], value: &[u8]) -> Vec<u8> {
    let body = key.len().saturating_add(value.len()).saturating_add(3);
    let mut length = body;
    loop {
        let counted = body.saturating_add(length.to_string().len());
        if counted == length {
            break;
        }
        length = counted;
    }
    let mut record = length.to_string().into_bytes();
    record.push(b' ');
    record.extend_from_slice(key);
    record.push(b'=');
    record.extend_from_slice(value);
    record.push(b'\n');
    record
}

/// Fills `archive` with NULs to a whole block.
fn fill(archive: &mut Vec<u8>) {
    archive.resize(archive.len().next_multiple_of(BLOCK), 0);
}

/// The archive of `entries`, in their order: what [`read`](crate::read)
/// reads as them again, within limits that take them.
///
/// It is a ustar archive. A directory is named with a `/` at its end, and
/// a name longer than a header holds is said by a pax record before its
/// entry. Every entry has no owner and no time, so the same entries are
/// always the same bytes. A link is written with no target.
#[must_use]
pub fn write(entries: &[Entry<'_>]) -> Vec<u8> {
    let mut archive = Vec::new();
    for entry in entries {
        let mut name = entry.path().as_bytes().to_vec();
        if entry.kind() == EntryKind::Directory {
            name.push(b'/');
        }
        if name.len() > NAME {
            let said = record(b"path", entry.path().as_bytes());
            // A slice holds no more bytes than a `u64` counts.
            let size = u64::try_from(said.len()).unwrap_or(u64::MAX);
            archive.append(&mut header(PAX_NAME, b'x', 0o644, size));
            archive.extend_from_slice(&said);
            fill(&mut archive);
        }
        archive.append(&mut header(
            &name,
            flag(entry.kind()),
            entry.mode(),
            entry.size(),
        ));
        archive.extend_from_slice(entry.bytes());
        fill(&mut archive);
    }
    archive.resize(archive.len().saturating_add(2 * BLOCK), 0);
    archive
}

#[cfg(test)]
mod tests;
