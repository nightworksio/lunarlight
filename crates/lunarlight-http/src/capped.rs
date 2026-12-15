//! A response's body as it is read, held to the most bytes a request reads.

use std::fmt;

use crate::response::shown;

/// A body read a piece at a time, and refused as soon as it is longer than
/// `most` bytes.
///
/// Every client that reads a stream holds a body to what its request
/// [`reads`](crate::Request::reads), and the check is easy to get wrong by
/// one: exactly `most` bytes are a body, and one more are not,
/// however the pieces fall. Nothing here adds lengths, so no length a host
/// reports can overflow it.
///
/// A refusal is final. Every piece after it is refused too and
/// [`finish`](Self::finish) gives no body, so a piece that was refused can
/// never leave a gap in one that was kept. What was read is let go of at the
/// refusal rather than held until the reading stops.
///
/// Its `Debug` shows the body by its length alone, as
/// [`Response`](crate::Response) does.
#[derive(Clone, PartialEq, Eq)]
pub struct Capped {
    most: usize,
    body: Option<Vec<u8>>,
}

impl Capped {
    /// An empty body that takes at most `most` bytes.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            body: Some(Vec::new()),
        }
    }

    /// The most bytes of the body that are read.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// Takes the length a response announces for its whole body, as
    /// [`Response::announced_length`](crate::Response::announced_length)
    /// reads it, so that a body announced as too long is not read at all.
    /// Nothing announced is no reason to refuse.
    ///
    /// The announcement is the sender's word alone, so the pieces are
    /// measured all the same.
    ///
    /// # Errors
    ///
    /// Where the length announced is more than `most`, or where the body was
    /// refused before.
    pub fn announced(&mut self, length: Option<u64>) -> Result<(), TooLong> {
        // A limit that does not fit in a `u64` is one no announcement passes.
        let most = u64::try_from(self.most).unwrap_or(u64::MAX);
        match length {
            Some(length) if length > most => self.refuse(),
            _ => self.room(0).map(drop),
        }
    }

    /// Adds `part` to the end of the body.
    ///
    /// # Errors
    ///
    /// Where the body with `part` would be longer than `most`, or where it
    /// was refused before. The body is then refused for good.
    pub fn push(&mut self, part: &[u8]) -> Result<(), TooLong> {
        self.room(part.len())?.extend_from_slice(part);
        Ok(())
    }

    /// Adds the piece `copy` makes, which says it is `length` bytes long, and
    /// has it made only where it fits.
    ///
    /// For a reader whose pieces are held outside this memory, in a
    /// JavaScript array say: one too long is measured before it is copied in,
    /// rather than after. What `copy` makes is measured again, so a piece
    /// longer than it said is refused all the same.
    ///
    /// # Errors
    ///
    /// As [`push`](Self::push) says, `copy` unmade where `length` is too
    /// long already.
    pub fn push_with(
        &mut self,
        length: usize,
        copy: impl FnOnce() -> Vec<u8>,
    ) -> Result<(), TooLong> {
        self.room(length)?;
        self.push(&copy())
    }

    /// The body, or nothing where it was refused: what
    /// [`Response::body`](crate::Response::body) holds, read within
    /// [`most`](Self::most), which [`Response::most`](crate::Response::most)
    /// holds.
    #[must_use]
    pub fn finish(self) -> Option<Vec<u8>> {
        self.body
    }

    /// The body, where `length` more bytes fit in it. Where they do not, the
    /// body is refused.
    ///
    /// The room left is `most` less what is held, which cannot go below
    /// zero, because nothing is held that did not fit.
    fn room(&mut self, length: usize) -> Result<&mut Vec<u8>, TooLong> {
        let most = self.most;
        let fits = |body: &Vec<u8>| length <= most.saturating_sub(body.len());
        match self.body.take().filter(fits) {
            Some(body) => Ok(self.body.insert(body)),
            None => Err(TooLong::new(most)),
        }
    }

    /// Refuses the body for good.
    fn refuse(&mut self) -> Result<(), TooLong> {
        self.body = None;
        Err(TooLong::new(self.most))
    }
}

impl fmt::Debug for Capped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capped")
            .field("most", &self.most)
            .field(
                "body",
                &format_args!("{}", shown(self.body.as_deref(), self.most)),
            )
            .finish()
    }
}

/// A body is longer than the most bytes that are read of it, which it names.
///
/// It is no failure of the request: the response is still an answer, without
/// its body. The limit it names is the one the body was read within, which
/// may be less than the request asked for, so whoever is told knows how much
/// was read, and what to raise. A body read within no limit, as a
/// [`Response::new`](crate::Response::new) is, names none.
///
/// Every component's own error for an answer too long holds one, so each
/// names the limit, and words it, alike: its own sentence, then
/// [`clause`](Self::clause).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TooLong {
    most: Option<usize>,
}

impl TooLong {
    /// A body was longer than `most` bytes. `usize::MAX`, the limit of a
    /// body read within none, names none.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most: if most == usize::MAX { None } else { Some(most) },
        }
    }

    /// The most bytes of the body that were read, where a limit held.
    #[must_use]
    pub const fn most(&self) -> Option<usize> {
        self.most
    }

    /// The most bytes of the body that were read, where `long` is a body
    /// too long and a limit held. Every component's error holds a
    /// `TooLong` only for an answer too long, and answers its `most` with
    /// this, so each says alike that nothing was too long and that nothing
    /// held.
    #[must_use]
    pub const fn most_of(long: Option<Self>) -> Option<usize> {
        match long {
            Some(long) => long.most,
            None => None,
        }
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "too_long"
    }

    /// What a message says of the limit after its own sentence: `, which is
    /// 1 byte`, `, which is 4096 bytes`, or nothing where no limit held.
    #[must_use]
    pub const fn clause(self) -> impl fmt::Display {
        Clause(self.most)
    }
}

/// The limit of a [`TooLong`], as [`TooLong::clause`] words it.
struct Clause(Option<usize>);

impl fmt::Display for Clause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => Ok(()),
            Some(1) => f.write_str(", which is 1 byte"),
            Some(most) => write!(f, ", which is {most} bytes"),
        }
    }
}

impl fmt::Display for TooLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the body is longer than is read{}", self.clause())
    }
}

impl std::error::Error for TooLong {}

#[cfg(test)]
mod tests;
