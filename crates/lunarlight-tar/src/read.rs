//! An archive read: every header in turn, until the two empty blocks that
//! end it.

use crate::header::{self, BLOCK, Header, Type};
use crate::{Entry, EntryKind, Error, Kind, Limits, path, pax};

/// What the headers before an entry say of it.
#[derive(Default)]
struct Said<'a> {
    /// Its path, as a pax record gives it.
    path: Option<&'a [u8]>,
    /// Its path, as GNU's long name gives it.
    long: Option<&'a [u8]>,
    /// How many bytes it holds, as a pax record gives it.
    size: Option<u64>,
    /// Whether it is a sparse file as GNU's pax records write one.
    sparse: bool,
    /// Whether any header was read that an entry is to follow.
    owed: bool,
}

/// An archive as it is read.
struct Reader<'a> {
    archive: &'a [u8],
    limits: Limits,
    /// Where the next block starts.
    at: usize,
    /// How many headers were read, the one being read among them.
    header: usize,
    /// How many bytes what was read holds together.
    total: u64,
    said: Said<'a>,
    entries: Vec<Entry<'a>>,
}

/// How many NULs follow `length` bytes to fill their last block.
const fn padding(length: usize) -> usize {
    BLOCK.saturating_sub(length % BLOCK) % BLOCK
}

impl<'a> Reader<'a> {
    /// The next block, which is read past.
    fn block(&mut self) -> Result<&'a [u8], Kind> {
        let end = self.at.saturating_add(BLOCK);
        let block = self.archive.get(self.at..end).ok_or(Kind::Truncated)?;
        self.at = end;
        Ok(block)
    }

    /// The `size` bytes a header says follow it, which are read past with
    /// the NULs that fill their last block.
    ///
    /// The bounds are held before a byte is looked for, so a header that
    /// says it holds more than the archive is long is refused for what it
    /// says where that breaks one.
    fn data(&mut self, size: u64) -> Result<&'a [u8], Kind> {
        let most = self.limits.most_entry_bytes();
        if size > most {
            return Err(Kind::EntryTooLarge { most });
        }
        self.total = self.total.saturating_add(size);
        let most = self.limits.most_total_bytes();
        if self.total > most {
            return Err(Kind::TooLarge { most });
        }
        // An archive in memory holds no more bytes than a `usize` counts,
        // so a size past one is past the archive's end.
        let length = usize::try_from(size).unwrap_or(usize::MAX);
        let end = self.at.saturating_add(length);
        let data = self.archive.get(self.at..end).ok_or(Kind::Truncated)?;
        self.at = end.saturating_add(padding(length));
        Ok(data)
    }

    /// Reads the entry `header` is of, with what the headers before it
    /// said of it.
    fn entry(&mut self, header: &Header<'a>, kind: EntryKind) -> Result<(), Kind> {
        let said = std::mem::take(&mut self.said);
        if said.sparse {
            return Err(Kind::Unsupported);
        }
        // pax's path is read before GNU's, whichever came first: a writer
        // of both means the same file by them.
        let raw = match said.path.or(said.long) {
            Some(path) => path.into(),
            None => header.path(),
        };
        // The first tar had no type for a directory, and named one with a
        // `/` at its end.
        let kind = if kind == EntryKind::File && raw.ends_with(b"/") {
            EntryKind::Directory
        } else {
            kind
        };
        // Only a file is followed by what it holds. POSIX gives the size
        // of anything else another meaning or none, and readers part over
        // it: GNU tar passes the bytes it says over, and Python reads a
        // flag `0` named with a `/` as a file that holds them. So one that
        // says a size is refused, and no two readers find other entries in
        // one archive.
        let said_size = said.size.unwrap_or(header.size);
        let size = if kind == EntryKind::File {
            said_size
        } else if said_size == 0 {
            0
        } else {
            return Err(Kind::Header);
        };
        let path = path::read(&raw, self.limits)?;
        let bytes = self.data(size)?;
        let Some(path) = path else {
            // The directory the archive is unpacked into is there already.
            return if kind == EntryKind::Directory {
                Ok(())
            } else {
                Err(Kind::EmptyPath)
            };
        };
        let most = self.limits.most_entries();
        if self.entries.len() >= most {
            return Err(Kind::TooManyEntries { most });
        }
        self.entries.push(Entry {
            path,
            kind,
            mode: header.mode,
            bytes,
            size,
        });
        Ok(())
    }

    /// Reads the header `block` is and what follows it, and answers
    /// whether the archive goes on after it.
    fn step(&mut self, block: &'a [u8]) -> Result<bool, Kind> {
        if header::blank(block) {
            // One empty block alone is an archive cut short in its end.
            let ended = header::blank(self.block()?) && !self.said.owed;
            return if ended {
                Ok(false)
            } else {
                Err(Kind::Truncated)
            };
        }
        self.header = self.header.saturating_add(1);
        let header = header::read(block)?;
        match header.kind {
            Type::Entry(kind) => self.entry(&header, kind)?,
            Type::Pax => {
                let records = pax::read(self.data(header.size)?).ok_or(Kind::Header)?;
                self.said.path = records.path.or(self.said.path);
                self.said.size = records.size.or(self.said.size);
                self.said.sparse |= records.sparse;
                self.said.owed = true;
            }
            // What is said of every entry is none of what is read of one:
            // a comment, as `git archive` writes, a time or an owner.
            Type::Global => {
                pax::read(self.data(header.size)?).ok_or(Kind::Header)?;
            }
            Type::LongName => {
                self.said.long = Some(header::text(self.data(header.size)?));
                self.said.owed = true;
            }
            // A link's target is not read: no link is made of it.
            Type::LongLink => {
                self.data(header.size)?;
                self.said.owed = true;
            }
        }
        Ok(true)
    }
}

/// The entries of `archive`, in the order it holds them, each borrowing
/// what it holds from it.
///
/// The whole archive is read before any entry is answered, so one that is
/// refused is refused whole: no caller acts on the first half of an
/// archive whose second half is cut short or climbs out.
///
/// # Errors
///
/// The first thing wrong with `archive`, as its [`Kind`] says, and the
/// header it was found at.
pub fn read(archive: &[u8], limits: Limits) -> Result<Vec<Entry<'_>>, Error> {
    let mut reader = Reader {
        archive,
        limits,
        at: 0,
        header: 0,
        total: 0,
        said: Said::default(),
        entries: Vec::new(),
    };
    // Each pass takes a block of the archive before anything is read of
    // it, so there are no more passes than the archive has blocks, whatever
    // a block holds.
    loop {
        let went = reader.block().and_then(|block| reader.step(block));
        match went {
            Ok(true) => {}
            Ok(false) => return Ok(reader.entries),
            Err(kind) => return Err(Error::new(kind, reader.header)),
        }
    }
}

#[cfg(test)]
mod tests;
