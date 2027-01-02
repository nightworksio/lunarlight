//! What the blocks of an archive say, one after the other: the one reading
//! there is of them, which [`read`](crate::read()) and
//! [`Unpacker`](crate::Unpacker) each hand their blocks to.
//!
//! It holds no byte of what an entry holds and asks for none: it answers how
//! many follow, and whoever reads hands over what a header is followed by
//! that says more of the next one.

use crate::header::{self, BLOCK, Header, Type};
use crate::{EntryKind, Head, Kind, Limits, Others, Owner, Time, path, pax};

/// What the headers before an entry say of it.
#[derive(Default)]
struct Said {
    /// Its path, as a pax record gives it.
    path: Option<Vec<u8>>,
    /// Its path, as GNU's long name gives it.
    long: Option<Vec<u8>>,
    /// How many bytes it holds, as a pax record gives it.
    size: Option<u64>,
    /// Whose it is and when it was changed, as pax records give them.
    user: Option<u64>,
    group: Option<u64>,
    modified: Option<Time>,
    /// Whether it is a sparse file as GNU's pax records write one, and the
    /// name they give it.
    sparse: bool,
    sparse_name: Option<Vec<u8>>,
    /// Whether any header was read that an entry is to follow.
    owed: bool,
}

/// What a header is followed by that is read whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Record {
    /// pax's records about the next entry.
    Pax,
    /// pax's records about every entry after it.
    Global,
    /// GNU's name of the next entry.
    LongName,
}

/// What a block says.
pub(crate) enum Step {
    /// Nothing that is answered: the next block follows.
    Next,
    /// The archive ends.
    Ended,
    /// An entry, whose bytes follow, filled to a whole block.
    Entry(Head),
    /// An entry that holds so many bytes, filled to a whole block, which
    /// follow and are read past.
    Other(Head, u64),
    /// So many bytes follow, filled to a whole block, that are handed to
    /// [`Machine::record`].
    Record(Record, u64),
    /// So many bytes follow, filled to a whole block, that say nothing that
    /// is read.
    Past(u64),
}

/// What is known of an archive between two of its blocks.
pub(crate) struct Machine {
    limits: Limits,
    /// How many headers were read, the last one among them.
    header: usize,
    /// How many bytes what was read holds together.
    total: u64,
    /// How many entries were answered.
    entries: usize,
    /// Whether the last block was an empty one.
    blank: bool,
    said: Said,
    /// How many bytes follow the header of a sparse file, while the blocks it
    /// goes on in are read.
    sparse: Option<u64>,
}

/// [`BLOCK`], as the sizes of an archive are counted.
const WHOLE: u64 = BLOCK as u64;

/// How many NULs follow `length` bytes to fill their last block.
pub(crate) const fn padding(length: u64) -> u64 {
    WHOLE.saturating_sub(length % WHOLE) % WHOLE
}

impl Machine {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            header: 0,
            total: 0,
            entries: 0,
            blank: false,
            said: Said::default(),
            sparse: None,
        }
    }

    /// How many headers were read: where a refusal is said to be.
    pub(crate) const fn header(&self) -> usize {
        self.header
    }

    /// Holds the `size` bytes a header says follow it to `most`, which each
    /// is, and to what all may be together.
    ///
    /// It is held before a byte is looked for, so a header that says it
    /// holds more than the archive is long is refused for what it says where
    /// that breaks a bound.
    fn hold(&mut self, size: u64, most: u64) -> Result<(), Kind> {
        if size > most {
            return Err(Kind::EntryTooLarge { most });
        }
        self.total = self.total.saturating_add(size);
        let most = self.limits.most_total_bytes();
        if self.total > most {
            return Err(Kind::TooLarge { most });
        }
        Ok(())
    }

    /// What the next `block` says.
    pub(crate) fn block(&mut self, block: &[u8]) -> Result<Step, Kind> {
        if let Some(size) = self.sparse {
            if header::goes_on(block, true) {
                return Ok(Step::Next);
            }
            self.sparse = None;
            return Ok(Step::Past(size));
        }
        if self.blank {
            // One empty block alone is an archive cut short in its end.
            return if header::blank(block) && !self.said.owed {
                Ok(Step::Ended)
            } else {
                Err(Kind::Truncated)
            };
        }
        if header::blank(block) {
            self.blank = true;
            return Ok(Step::Next);
        }
        self.header = self.header.saturating_add(1);
        let header = header::read(block)?;
        let record = match header.kind {
            Type::Entry(kind) => return self.entry(&header, kind),
            Type::Sparse => {
                let step = self.entry(&header, EntryKind::Other)?;
                return Ok(match step {
                    Step::Other(head, size) if header::goes_on(block, false) => {
                        self.sparse = Some(size);
                        Step::Other(head, 0)
                    }
                    step => step,
                });
            }
            Type::Pax => Record::Pax,
            Type::Global => Record::Global,
            Type::LongName => Record::LongName,
            // A link's target is not read: no link is made of it.
            Type::LongLink => {
                self.hold(header.size, self.limits.most_entry_bytes())?;
                self.said.owed = true;
                return Ok(Step::Past(header.size));
            }
        };
        self.hold(header.size, self.limits.most_header_bytes())?;
        Ok(Step::Record(record, header.size))
    }

    /// The entry `header` is of, with what the headers before it said of
    /// it.
    fn entry(&mut self, header: &Header<'_>, kind: EntryKind) -> Result<Step, Kind> {
        let said = std::mem::take(&mut self.said);
        let kind = if said.sparse { EntryKind::Other } else { kind };
        // pax's path is read before GNU's, whichever came first: a writer
        // of both means the same file by them.
        let raw = said
            .sparse_name
            .or(said.path)
            .or(said.long)
            .unwrap_or_else(|| header.path().into_owned());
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
        let size = said.size.unwrap_or(header.size);
        if !matches!(kind, EntryKind::File | EntryKind::Other) && size != 0 {
            return Err(Kind::Header);
        }
        let path = path::read(&raw, self.limits)?;
        self.hold(size, self.limits.most_entry_bytes())?;
        let Some(path) = path else {
            // The directory the archive is unpacked into is there already.
            return if kind == EntryKind::Directory {
                Ok(Step::Next)
            } else {
                Err(Kind::EmptyPath)
            };
        };
        let plain = matches!(kind, EntryKind::File | EntryKind::Directory);
        if !plain && self.limits.which_others() == Others::Refused {
            return Err(Kind::Unsupported);
        }
        let most = self.limits.most_entries();
        if self.entries >= most {
            return Err(Kind::TooManyEntries { most });
        }
        self.entries = self.entries.saturating_add(1);
        let owner = said.user.or(header.user).zip(said.group.or(header.group));
        let whole = header.modified.and_then(|seconds| Time::new(seconds, 0));
        let head = Head {
            path,
            kind,
            mode: header.mode,
            owner: owner.map(|(user, group)| Owner { user, group }),
            modified: said.modified.or(whole),
            size: if kind == EntryKind::Other { 0 } else { size },
        };
        Ok(if kind == EntryKind::Other {
            Step::Other(head, size)
        } else {
            Step::Entry(head)
        })
    }

    /// Reads `data`, which a header is followed by, as the `record` it is.
    pub(crate) fn record(&mut self, record: Record, data: &[u8]) -> Result<(), Kind> {
        if record == Record::LongName {
            self.said.long = Some(header::text(data).to_vec());
            self.said.owed = true;
            return Ok(());
        }
        let records = pax::read(data).ok_or(Kind::Header)?;
        // What is said of every entry is none of what is read of one: a
        // comment, as `git archive` writes.
        if record == Record::Pax {
            let said = &mut self.said;
            if let Some(path) = records.path {
                said.path = Some(path.to_vec());
            }
            said.size = records.size.or(said.size);
            said.user = records.user.or(said.user);
            said.group = records.group.or(said.group);
            said.modified = records.modified.or(said.modified);
            said.sparse |= records.sparse;
            if let Some(name) = records.sparse_name {
                said.sparse_name = Some(name.to_vec());
            }
            said.owed = true;
        }
        Ok(())
    }
}
