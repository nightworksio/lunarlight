//! An archive written, whole or in pieces: a header for each entry, what a
//! file holds filled to a whole block, and the two empty blocks that end it.

use std::fmt;

use crate::header::{BLOCK, USTAR};
use crate::machine::padding;
use crate::{Entry, EntryKind, Error, Head, Kind, Owner, Time};

/// How many bytes of a name a header holds.
const NAME: usize = 100;

/// What the header of pax's records is named, as other writers name it:
/// a reader that knows no pax unpacks it as a file of that name.
const PAX_NAME: &[u8] = b"././@PaxHeader";

/// The largest size eleven octal digits hold.
const MOST_OCTAL: u64 = 0o77_777_777_777;

/// The largest owner or group seven octal digits hold.
const MOST_OWNER: u64 = 0o7_777_777;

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
        // None is written: what it held was never read.
        EntryKind::Other => b'Z',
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

/// A ustar header that names `name`, of the type `flag`, with `mode`, the
/// owner and the time it says and the checksum of its own bytes, that says
/// `size` bytes follow it. An owner or a time its field does not hold is
/// written there as none: a pax record before it says it.
fn header(name: &[u8], flag: u8, mode: u32, size: u64, owner: Owner, time: Time) -> Vec<u8> {
    let held = |number: u64| if number > MOST_OWNER { 0 } else { number };
    let seconds = plain(time).unwrap_or_default();
    let mut block = Vec::with_capacity(BLOCK);
    put(&mut block, name, NAME);
    put(&mut block, format!("{mode:07o}\0").as_bytes(), 8);
    for number in [owner.user, owner.group] {
        put(&mut block, format!("{:07o}\0", held(number)).as_bytes(), 8);
    }
    put(&mut block, &size_field(size), 12);
    put(&mut block, format!("{seconds:011o}\0").as_bytes(), 12);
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

/// The seconds of `time`, where a header's field holds it: it is whole, no
/// sooner than 1970, and no more than eleven octal digits.
fn plain(time: Time) -> Option<u64> {
    let seconds = u64::try_from(time.seconds).ok()?;
    (time.nanos == 0 && seconds <= MOST_OCTAL).then_some(seconds)
}

/// `time` as a pax record says one: in decimal, with a `-` before one sooner
/// than 1970, and as many digits after a `.` as it has.
fn decimal(time: Time) -> String {
    // Counted from the second above it, as the digits of one below zero are.
    let (sign, whole, nanos) = match (time.seconds < 0, time.nanos) {
        (false, nanos) => ("", time.seconds.unsigned_abs(), nanos),
        (true, 0) => ("-", time.seconds.unsigned_abs(), 0),
        (true, nanos) => (
            "-",
            time.seconds.unsigned_abs().saturating_sub(1),
            1_000_000_000_u32.saturating_sub(nanos),
        ),
    };
    if nanos == 0 {
        return format!("{sign}{whole}");
    }
    let part = format!("{nanos:09}");
    format!("{sign}{whole}.{}", part.trim_end_matches('0'))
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

/// What a pax header says of `head` that the header of its own, which names
/// it `name`, does not hold; nothing where that holds it all.
fn records(head: &Head, name: &[u8], owner: Owner, time: Time) -> Vec<u8> {
    let mut said = Vec::new();
    if name.len() > NAME {
        if head.path().is_none() {
            // pax's own text is UTF-8, unless it says that it is not.
            said.extend(record(b"hdrcharset", b"BINARY"));
        }
        said.extend(record(b"path", &head.path));
    }
    for (key, number) in [("uid", owner.user), ("gid", owner.group)] {
        if number > MOST_OWNER {
            said.extend(record(key.as_bytes(), number.to_string().as_bytes()));
        }
    }
    if plain(time).is_none() {
        said.extend(record(b"mtime", decimal(time).as_bytes()));
    }
    said
}

/// What goes before the bytes of the entry `head` is of: its header, after a
/// pax header where that does not hold all that is said of it. Nothing goes
/// before one that was read past, which is not written.
fn before(head: &Head) -> Vec<u8> {
    if head.kind == EntryKind::Other {
        return Vec::new();
    }
    let mut name = head.path.clone();
    if head.kind == EntryKind::Directory {
        name.push(b'/');
    }
    // What was read as none is written as the first tar left a field.
    let owner = head.owner.unwrap_or_default();
    let time = head.modified.unwrap_or_default();
    let said = records(head, &name, owner, time);
    let mut written = Vec::new();
    if !said.is_empty() {
        // A slice holds no more bytes than a `u64` counts.
        let size = u64::try_from(said.len()).unwrap_or(u64::MAX);
        let (nobody, never) = (Owner::default(), Time::default());
        written = header(PAX_NAME, b'x', 0o644, size, nobody, never);
        written.extend_from_slice(&said);
        fill(&mut written);
    }
    written.append(&mut header(
        &name,
        flag(head.kind),
        head.mode,
        head.size,
        owner,
        time,
    ));
    written
}

/// An archive written in pieces, for a stream: an entry's [`Head`], then its
/// bytes as they come, and the next one.
///
/// The pieces one after the other are what [`write`](crate::write()) answers
/// of the same entries, wherever their bytes were cut. It holds none of them:
/// each call answers what is to be written next, whole.
///
/// How many bytes an entry holds is said before them, so a file that grows or
/// shrinks while it is packed is refused, as [`Kind::WrongSize`], and never
/// written as an archive that reads otherwise. A caller that packs such a
/// file reads as many bytes as it said, and no more.
///
/// ```
/// use lunarlight_tar::{Entry, Head, Packer, write};
///
/// let mut packer = Packer::new();
/// let head = Head::file("notes.txt", 0o644, 10).unwrap();
/// let mut archive = packer.entry(&head)?;
/// archive.extend(packer.push(b"one ")?);
/// archive.extend(packer.push(b"line \n")?);
/// archive.extend(packer.finish()?);
/// let whole = Entry::file("notes.txt", 0o644, b"one line \n").unwrap();
/// assert_eq!(archive, write(&[whole]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Default)]
pub struct Packer {
    /// How many entries were begun.
    entries: usize,
    /// How many bytes of the last one are still to come.
    left: u64,
    /// How many NULs fill its last block after them.
    padding: u64,
}

impl fmt::Debug for Packer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Packer")
            .field("entries", &self.entries)
            .field("left", &self.left)
            .finish_non_exhaustive()
    }
}

impl Packer {
    /// An archive of no entry yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Begins the entry `head` is of, and answers what goes before its bytes.
    /// As many as it [says](Head::size) follow, by [`push`](Self::push). An
    /// entry of [`EntryKind::Other`] is left out, as [`write`](crate::write())
    /// leaves it out.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongSize`] where the entry before it was given fewer bytes
    /// than it says.
    pub fn entry(&mut self, head: &Head) -> Result<Vec<u8>, Error> {
        self.whole()?;
        // No more entries are written than a `usize` counts bytes.
        self.entries = self.entries.saturating_add(1);
        self.left = head.size;
        self.padding = padding(head.size);
        Ok(before(head))
    }

    /// The next `bytes` of the entry that was begun, and after the last of
    /// them the NULs that fill their block.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongSize`] where the entry says it holds fewer, with none of
    /// them written.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let left = self.left.checked_sub(length).ok_or_else(|| self.wrong())?;
        self.left = left;
        let mut written = bytes.to_vec();
        if left == 0 {
            // Fewer than a block has bytes, and once.
            let fills = usize::try_from(std::mem::take(&mut self.padding)).unwrap_or_default();
            written.resize(written.len().saturating_add(fills), 0);
        }
        Ok(written)
    }

    /// The two empty blocks that end an archive.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongSize`] where the last entry was given fewer bytes than it
    /// says.
    pub fn finish(self) -> Result<Vec<u8>, Error> {
        self.whole()?;
        Ok(vec![0; 2 * BLOCK])
    }

    /// Nothing, where the last entry was given all its bytes.
    fn whole(&self) -> Result<(), Error> {
        if self.left == 0 {
            Ok(())
        } else {
            Err(self.wrong())
        }
    }

    /// The refusal of the last entry, by its number.
    const fn wrong(&self) -> Error {
        Error::new(Kind::WrongSize, self.entries)
    }
}

/// The archive of `entries`, in their order: what [`read`](crate::read())
/// reads as them again, within limits that take them.
///
/// It is a ustar archive. A directory is named with a `/` at its end. What a
/// header does not hold is said by a pax record before its entry: a name of
/// more than 100 bytes, an owner past seven octal digits, and a time that is
/// before 1970 or not whole. An entry is as it was made or read, so the same
/// entries are always the same bytes. A link is written with no target.
///
/// An entry of [`EntryKind::Other`] that was read is left out: what it held was
/// read past.
#[must_use]
pub fn write(entries: &[Entry<'_>]) -> Vec<u8> {
    let mut archive = Vec::new();
    for entry in entries {
        archive.append(&mut before(&entry.head));
        archive.extend_from_slice(entry.bytes);
        fill(&mut archive);
    }
    archive.resize(archive.len().saturating_add(2 * BLOCK), 0);
    archive
}

#[cfg(test)]
mod tests;
