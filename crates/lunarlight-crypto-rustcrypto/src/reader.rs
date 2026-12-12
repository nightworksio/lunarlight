//! Bytes read from the front, big-endian, as RFC 8188 writes a coded
//! body's header and libsodium a sealed box's ephemeral key and tag: each
//! read takes what it names or reads nothing, so that a header cut short is
//! refused by the read that runs out, and by nothing else.
//!
//! A sealed box reads arrays alone, so the reads of numbers and counted
//! fields are built with the push coding that reads them.

/// The bytes of a header, read from the front, each read refused where too
/// few are left.
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader of `bytes`, from their first.
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    /// The next `N` bytes, as an array.
    pub(crate) fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.rest.split_first_chunk()?;
        self.rest = rest;
        Some(*taken)
    }

    /// The next byte.
    #[cfg(feature = "push")]
    pub(crate) fn byte(&mut self) -> Option<u8> {
        self.array().map(u8::from_be_bytes)
    }

    /// The next four bytes, as a number.
    #[cfg(feature = "push")]
    pub(crate) fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_be_bytes)
    }

    /// The bytes of a field one byte counts, as a coded body's key id is
    /// written: one byte of length, then that many.
    #[cfg(feature = "push")]
    pub(crate) fn counted(&mut self) -> Option<&'a [u8]> {
        let length = self.byte()?;
        let (taken, rest) = self.rest.split_at_checked(usize::from(length))?;
        self.rest = rest;
        Some(taken)
    }

    /// The bytes not read yet, which are left where they are.
    pub(crate) const fn left(&self) -> &'a [u8] {
        self.rest
    }
}

#[cfg(test)]
mod tests;
