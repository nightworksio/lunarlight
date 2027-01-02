//! A piece of an answer's body: bytes of its own, or bytes it shares.

use std::fmt;
use std::ops::{Deref, Range};
use std::sync::Arc;

/// A piece of an answer written piece by piece, as its host sends it.
///
/// It holds its bytes, or shares them: a file an application keeps in
/// memory, as a built app's script is, is answered from where it is kept,
/// by every request at once, and copied by none of them. A host hands it on
/// as it is, or reads it through [`AsRef`].
#[derive(Clone)]
pub struct Piece(Held);

/// What a [`Piece`] holds.
#[derive(Clone)]
enum Held {
    /// Bytes of its own.
    Own(Vec<u8>),
    /// Bytes that live as long as the program does.
    Lasting(&'static [u8]),
    /// The bytes of `range` of what others share.
    Shared(Arc<[u8]>, Range<usize>),
}

impl Piece {
    /// The bytes of `range` of `bytes`, which it shares: as much of the
    /// range as `bytes` has, so a range that ends beyond them is cut to
    /// them, and one that begins beyond them is empty.
    #[must_use]
    pub fn shared(bytes: Arc<[u8]>, range: Range<usize>) -> Self {
        let end = range.end.min(bytes.len());
        Self(Held::Shared(bytes, range.start..end))
    }

    /// Its bytes, as a vector: those of its own as they are, and a copy of
    /// those it shares.
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        match self.0 {
            Held::Own(bytes) => bytes,
            held => Self(held).as_ref().to_vec(),
        }
    }
}

impl AsRef<[u8]> for Piece {
    fn as_ref(&self) -> &[u8] {
        match &self.0 {
            Held::Own(bytes) => bytes,
            Held::Lasting(bytes) => bytes,
            Held::Shared(bytes, range) => bytes.get(range.clone()).unwrap_or_default(),
        }
    }
}

impl Deref for Piece {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.as_ref()
    }
}

impl From<Vec<u8>> for Piece {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Held::Own(bytes))
    }
}

impl From<&'static [u8]> for Piece {
    fn from(bytes: &'static [u8]) -> Self {
        Self(Held::Lasting(bytes))
    }
}

/// Two pieces are alike where their bytes are, however each holds them.
impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        self.as_ref() == other.as_ref()
    }
}

impl Eq for Piece {}

/// How many bytes it has, and none of them: an answer may carry a token.
impl fmt::Debug for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Piece")
            .field("length", &self.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
