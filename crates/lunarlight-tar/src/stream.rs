//! An archive read in pieces: a block at a time, and what an entry holds as it
//! comes.

use std::fmt;

use crate::header::BLOCK;
use crate::machine::{Machine, Record, Step, padding};
use crate::{Error, Head, Kind, Limits};

/// What is read of an archive that comes in pieces.
#[derive(Clone, PartialEq, Eq)]
pub enum Part<'i> {
    /// An entry begins. As many bytes as it [says](Head::size) follow, as
    /// parts of their own, before the next one.
    Entry(Head),
    /// The next bytes of the entry that began last, one at the least,
    /// borrowed from the piece they came in.
    Bytes(&'i [u8]),
}

/// How many bytes a part holds is shown, and none of them.
impl fmt::Debug for Part<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Entry(head) => f.debug_tuple("Entry").field(head).finish(),
            Self::Bytes(bytes) => f.debug_tuple("Bytes").field(&bytes.len()).finish(),
        }
    }
}

/// What the next byte is of.
enum State {
    /// A block, of which the bytes held came.
    Block,
    /// What a header is followed by that says more of an entry, of which the
    /// bytes held came and so many are still to come.
    Record(Record, u64),
    /// What an entry holds, of which so many bytes are still to come, and the
    /// NULs after them.
    Bytes(u64, u64),
    /// So many bytes that are read past.
    Past(u64),
    /// Nothing: the archive ended, and what follows its end is not read.
    Ended,
}

/// An archive read in pieces, for a stream: bytes go in as they come, and
/// each call answers what they are of.
///
/// The parts one after the other are the entries [`read`](crate::read())
/// answers of the whole, and a refusal is the one it gives, of the same
/// [`Kind`] at the same header, wherever the archive was cut. Every limit
/// holds as it does there, before the bytes it speaks of are waited for. It
/// keeps less than a block, or what one header says more of an entry, which
/// [`Limits::header_bytes`] bounds, and nothing an entry holds.
///
/// What `read` does and a stream cannot is to refuse an archive whole. An
/// entry is answered before anybody knows whether the archive goes on as one,
/// so what is made of it is kept aside until [`finish`](Self::finish) says
/// that it ended.
///
/// ```
/// use lunarlight_tar::{Entry, Limits, Part, Unpacker, write};
///
/// let archive = write(&[Entry::file("notes.txt", 0o644, b"one line\n").unwrap()]);
/// let mut unpacker = Unpacker::new(Limits::new());
/// let mut held = Vec::new();
/// for piece in archive.chunks(100) {
///     for part in unpacker.push(piece)? {
///         match part {
///             Part::Entry(head) => assert_eq!(head.path(), Some("notes.txt")),
///             Part::Bytes(bytes) => held.extend_from_slice(bytes),
///         }
///     }
/// }
/// unpacker.finish()?;
/// assert_eq!(held, b"one line\n");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Unpacker {
    machine: Machine,
    state: State,
    /// What came of a block or of a record that has not wholly come.
    held: Vec<u8>,
    /// What was refused, which is refused again.
    refused: Option<Error>,
}

/// Nothing of the archive is shown.
impl fmt::Debug for Unpacker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unpacker")
            .field("headers", &self.machine.header())
            .field("held", &self.held.len())
            .finish_non_exhaustive()
    }
}

/// The first `most` bytes of `input`, which are taken from it.
fn taken<'i>(input: &mut &'i [u8], most: u64) -> &'i [u8] {
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let (first, rest) = input.split_at(most.min(input.len()));
    *input = rest;
    first
}

/// `left` without the bytes of `piece`, which came.
fn without(left: u64, piece: &[u8]) -> u64 {
    left.saturating_sub(u64::try_from(piece.len()).unwrap_or(u64::MAX))
}

impl Unpacker {
    /// A reader nothing has been given to, within `limits`.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            machine: Machine::new(limits),
            state: State::Block,
            held: Vec::new(),
            refused: None,
        }
    }

    /// Takes `input`, and answers what it holds the whole of: nothing, often,
    /// where a header was cut. What follows the archive's end is passed over.
    ///
    /// # Errors
    ///
    /// The first thing wrong with what was given, as [`read`](crate::read())
    /// refuses it, and that again for every call after. Nothing is answered
    /// of `input` then.
    pub fn push<'i>(&mut self, input: &'i [u8]) -> Result<Vec<Part<'i>>, Error> {
        if let Some(error) = self.refused {
            return Err(error);
        }
        let mut parts = Vec::new();
        let mut rest = input;
        // Each pass takes a byte at the least, or ends what none is left of.
        while !rest.is_empty() && !matches!(self.state, State::Ended) {
            if let Err(kind) = self.step(&mut rest, &mut parts) {
                let error = Error::new(kind, self.machine.header());
                self.refused = Some(error);
                return Err(error);
            }
        }
        Ok(parts)
    }

    /// Holds that the archive ended.
    ///
    /// # Errors
    ///
    /// What [`push`](Self::push) refused, and [`Kind::Truncated`] where the
    /// two empty blocks that end an archive did not come.
    pub fn finish(self) -> Result<(), Error> {
        match (self.refused, self.state) {
            (Some(error), _) => Err(error),
            (None, State::Ended) => Ok(()),
            (None, _) => Err(Error::new(Kind::Truncated, self.machine.header())),
        }
    }

    /// Reads on in `rest` as the state says, to the end of what that is of or
    /// of `rest`, and puts what is answered in `parts`.
    fn step<'i>(&mut self, rest: &mut &'i [u8], parts: &mut Vec<Part<'i>>) -> Result<(), Kind> {
        match self.state {
            State::Ended => {}
            State::Past(left) => {
                let left = without(left, taken(rest, left));
                self.state = past(left);
            }
            State::Bytes(left, fills) => {
                let bytes = taken(rest, left);
                parts.push(Part::Bytes(bytes));
                self.state = match without(left, bytes) {
                    0 => past(fills),
                    left => State::Bytes(left, fills),
                };
            }
            State::Record(record, left) => {
                let came = taken(rest, left);
                self.held.extend_from_slice(came);
                self.state = State::Record(record, without(left, came));
                self.recorded()?;
            }
            State::Block => {
                let wanted = BLOCK.saturating_sub(self.held.len());
                let came = taken(rest, u64::try_from(wanted).unwrap_or(u64::MAX));
                self.held.extend_from_slice(came);
                if self.held.len() == BLOCK {
                    let block = std::mem::take(&mut self.held);
                    let said = self.machine.block(&block)?;
                    self.follow(said, parts)?;
                }
            }
        }
        Ok(())
    }

    /// Goes on as a block that `said` this is followed.
    fn follow(&mut self, said: Step, parts: &mut Vec<Part<'_>>) -> Result<(), Kind> {
        self.state = match said {
            Step::Next => State::Block,
            Step::Ended => State::Ended,
            Step::Past(size) => past(size.saturating_add(padding(size))),
            Step::Other(head, size) => {
                parts.push(Part::Entry(head));
                past(size.saturating_add(padding(size)))
            }
            Step::Record(record, size) => State::Record(record, size),
            Step::Entry(head) => {
                let size = head.size;
                parts.push(Part::Entry(head));
                if size == 0 {
                    State::Block
                } else {
                    State::Bytes(size, padding(size))
                }
            }
        };
        // A record of no byte has come as it is said.
        self.recorded()
    }

    /// Hands over the record that is being read, where all of it came.
    fn recorded(&mut self) -> Result<(), Kind> {
        if let State::Record(record, 0) = self.state {
            let data = std::mem::take(&mut self.held);
            self.state = past(padding(u64::try_from(data.len()).unwrap_or(u64::MAX)));
            self.machine.record(record, &data)?;
        }
        Ok(())
    }
}

/// What follows `left` bytes that are read past: a block, where there are
/// none.
const fn past(left: u64) -> State {
    if left == 0 {
        State::Block
    } else {
        State::Past(left)
    }
}

#[cfg(test)]
mod tests;
