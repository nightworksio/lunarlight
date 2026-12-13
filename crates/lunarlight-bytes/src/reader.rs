//! Bytes read from the front, big-endian, as an authenticator's data, a
//! TPM's structures, a coded body's header, a sealed box and the head of a
//! value kept in pieces are written:
//! each read takes what it names or reads nothing, so that a structure cut
//! short is refused by the read that runs out, and by nothing else.

use std::fmt;

use crate::Error;

/// The bytes of a structure, read from the front, each read refused where
/// too few are left.
///
/// Its `Debug` shows how many bytes are left and none of them: what is read
/// may be a key or a sealed value.
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader of `bytes`, from their first.
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    /// The next `length` bytes.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where fewer are left.
    pub fn take(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.rest.split_at_checked(length).ok_or(Error::Short)?;
        self.rest = rest;
        Ok(taken)
    }

    /// The next `N` bytes, as an array.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where fewer are left.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (taken, rest) = self.rest.split_first_chunk().ok_or(Error::Short)?;
        self.rest = rest;
        Ok(*taken)
    }

    /// The next byte.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where none is left.
    pub fn byte(&mut self) -> Result<u8, Error> {
        self.array().map(u8::from_be_bytes)
    }

    /// The next two bytes, as a number.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where fewer are left.
    pub fn u16(&mut self) -> Result<u16, Error> {
        self.array().map(u16::from_be_bytes)
    }

    /// The next four bytes, as a number.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where fewer are left.
    pub fn u32(&mut self) -> Result<u32, Error> {
        self.array().map(u32::from_be_bytes)
    }

    /// The next eight bytes, as a number.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where fewer are left.
    pub fn u64(&mut self) -> Result<u64, Error> {
        self.array().map(u64::from_be_bytes)
    }

    /// The bytes of a field one byte counts, as a coded body's key id is
    /// written: one byte of length, then that many.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where the length or that many bytes are not left,
    /// and then the length is not taken either.
    pub fn counted_u8(&mut self) -> Result<&'a [u8], Error> {
        let (length, rest) = self.rest.split_first().ok_or(Error::Short)?;
        self.counted(rest, usize::from(*length))
    }

    /// The bytes of a field two bytes count, as a TPM writes a sized buffer
    /// (`TPM2B_`) and the authenticator data a credential's id: two bytes
    /// of length, big-endian, then that many.
    ///
    /// # Errors
    ///
    /// [`Error::Short`] where the length or that many bytes are not left,
    /// and then the length is not taken either.
    pub fn counted_u16(&mut self) -> Result<&'a [u8], Error> {
        let (length, rest) = self.rest.split_first_chunk().ok_or(Error::Short)?;
        self.counted(rest, usize::from(u16::from_be_bytes(*length)))
    }

    /// The bytes not read yet, which are left where they are.
    #[must_use]
    pub const fn left(&self) -> &'a [u8] {
        self.rest
    }

    /// Nothing, where every byte was read: nothing may follow a structure.
    ///
    /// # Errors
    ///
    /// [`Error::Trailing`] where a byte is left.
    pub const fn end(&self) -> Result<(), Error> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(Error::Trailing)
        }
    }

    /// The `length` bytes at the front of `after`, the bytes after a
    /// field's length: the length is taken with them, or neither is.
    fn counted(&mut self, after: &'a [u8], length: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = after.split_at_checked(length).ok_or(Error::Short)?;
        self.rest = rest;
        Ok(taken)
    }
}

impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("left", &self.rest.len())
            .finish()
    }
}

#[cfg(test)]
mod tests;
