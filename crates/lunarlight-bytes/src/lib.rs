//! Layer 0, base: the bytes of a binary structure read from the front,
//! big-endian, each read taking what it names or nothing.
//!
//! An authenticator's data, a TPM's structures, a coded body's header and a
//! sealed box are each a run of fields: a fixed number of bytes, a number
//! written big-endian, or a field whose length is written before it. Each
//! is read from bytes another party chose, so a read that runs past the end
//! must be refused, and a length the bytes only claim must not be trusted
//! beyond what is left. A [`Reader`] reads them that way: each read takes
//! the bytes it names, or is refused and takes nothing, so a structure cut
//! short is refused by the read that runs out, and by nothing else.
//!
//! ```rust
//! use lunarlight_bytes::{Error, Reader};
//!
//! let mut reader = Reader::new(&[7, 0, 1, 0, 2, 0xaa, 0xbb]);
//! assert_eq!(reader.byte(), Ok(7));
//! assert_eq!(reader.u16(), Ok(1));
//! assert_eq!(reader.counted_u16(), Ok(&[0xaa, 0xbb][..]));
//! assert_eq!(reader.end(), Ok(()));
//! assert_eq!(reader.u32(), Err(Error::Short));
//! ```
//!
//! - [`Reader::take`] and [`Reader::array`], a number of bytes as a slice
//!   and as an array; [`Reader::byte`], [`Reader::u16`], [`Reader::u32`]
//!   and [`Reader::u64`], a number written big-endian in one, two, four and
//!   eight bytes.
//! - [`Reader::counted_u8`] and [`Reader::counted_u16`], a field one byte
//!   or two count: its length, big-endian, then that many bytes, as TLS, a
//!   coded body's key id and a TPM's sized buffers write one.
//! - [`Reader::left`], what is not read yet, and [`Reader::end`], which
//!   refuses where anything is: nothing may follow a structure.
//! - [`Error`], why a read was refused, which holds nothing of the bytes,
//!   so it may be shown wherever they may not.
//!
//! The reader holds no bound of its own: it never allocates, and a length
//! is held to what is left before anything is taken. It names nothing. The
//! answers are in `vectors/bytes/`, for every implementation that reads
//! them.
//!
//! Beside it, [`calendar`] counts a date of the proleptic Gregorian
//! calendar as the days from 1 January 1970 and back, and says how many
//! days a month has: the one leap-year rule every crate that holds a date
//! to the calendar asks, as the TypeScript packages ask theirs.
//!
//! ```rust
//! use lunarlight_bytes::calendar::{civil, days, days_in};
//!
//! assert_eq!(days(2000, 3, 1), 11_017);
//! assert_eq!(civil(11_017), (2000, 3, 1));
//! assert_eq!(days_in(2100, 2), 28);
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod calendar;
mod error;
mod reader;

pub use error::Error;
pub use reader::Reader;
