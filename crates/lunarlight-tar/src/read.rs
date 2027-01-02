//! An archive read whole: every block in turn, until the two empty ones that
//! end it.

use crate::header::BLOCK;
use crate::machine::{Machine, Step, padding};
use crate::{Entry, Error, Kind, Limits};

/// An archive as it is read.
struct Reader<'a> {
    archive: &'a [u8],
    /// Where the next block starts.
    at: usize,
}

impl<'a> Reader<'a> {
    /// The next block, which is read past.
    fn block(&mut self) -> Result<&'a [u8], Kind> {
        let end = self.at.saturating_add(BLOCK);
        let block = self.archive.get(self.at..end).ok_or(Kind::Truncated)?;
        self.at = end;
        Ok(block)
    }

    /// The next `size` bytes, which are read past with the NULs that fill
    /// their last block.
    fn data(&mut self, size: u64) -> Result<&'a [u8], Kind> {
        // An archive in memory holds no more bytes than a `usize` counts,
        // so a size past one is past the archive's end.
        let count = |bytes: u64| usize::try_from(bytes).unwrap_or(usize::MAX);
        let end = self.at.saturating_add(count(size));
        let data = self.archive.get(self.at..end).ok_or(Kind::Truncated)?;
        self.at = end.saturating_add(count(padding(size)));
        Ok(data)
    }

    /// Reads the next block and what follows it, puts the entry it is of in
    /// `entries`, and answers whether the archive goes on after it.
    fn step(&mut self, machine: &mut Machine, entries: &mut Vec<Entry<'a>>) -> Result<bool, Kind> {
        match machine.block(self.block()?)? {
            Step::Next => {}
            Step::Ended => return Ok(false),
            Step::Entry(head) => {
                let bytes = self.data(head.size)?;
                entries.push(Entry { head, bytes });
            }
            Step::Other(head, size) => {
                self.data(size)?;
                entries.push(Entry { head, bytes: &[] });
            }
            Step::Record(record, size) => machine.record(record, self.data(size)?)?,
            Step::Past(size) => {
                self.data(size)?;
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
    let mut reader = Reader { archive, at: 0 };
    let mut machine = Machine::new(limits);
    let mut entries = Vec::new();
    // Each pass takes a block of the archive before anything is read of
    // it, so there are no more passes than the archive has blocks, whatever
    // a block holds.
    loop {
        match reader.step(&mut machine, &mut entries) {
            Ok(true) => {}
            Ok(false) => return Ok(entries),
            Err(kind) => return Err(Error::new(kind, machine.header())),
        }
    }
}

#[cfg(test)]
mod tests;
