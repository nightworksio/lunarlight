//! gzip read whole: the bytes an input holds, read as an
//! [`Unpacker`](crate::Unpacker) reads them given the input in one piece.

use crate::unpack::{By, whole};
use crate::{Error, Limits};

/// The bytes the gzip `input` holds: those of each of its members, one
/// after the other, as RFC 1952 says a file of several is read.
///
/// Every member's CRC-32 and size are held, so what is answered is what
/// was packed. Nothing is answered of an input that is refused.
///
/// # Errors
///
/// The first thing wrong with `input`, as its [`Kind`](crate::Kind) says, and where
/// the reader stood.
pub fn read(input: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    whole(input, limits, By::Window)
}

/// What [`read`] answers, read the plainest way there is: one bit at a
/// time, each code told bit by bit and each match read out byte by byte.
///
/// It is what `read` is held against: for every input the two answer the
/// same bytes, or refuse for the same [`Kind`](crate::Kind) at the same place, and the
/// tests and the fuzzing of this crate say so of each other. It takes
/// several times as long, so a caller that reads gzip calls `read`.
///
/// # Errors
///
/// What [`read`] refuses, as it refuses it.
pub fn read_bit_by_bit(input: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    whole(input, limits, By::Bit)
}

#[cfg(test)]
mod tests;
