//! Layer 1, values: gzip read from bytes to bytes, within limits.
//!
//! A release, a backup and an upload each arrive packed, and each is a
//! stranger's bytes. A kilobyte of gzip says nothing of how much it holds:
//! one packed from zeros holds a megabyte, and one written by hand says it
//! holds whatever its writer likes. A reader that makes the bytes first and
//! counts them after runs out of memory.
//!
//! So gzip is read here against bounds that hold before a byte is made:
//!
//! - [`read`] reads the members of RFC 1952, each a header, a deflate stream
//!   of RFC 1951 and the CRC-32 and the size it ends with, and answers the
//!   bytes they hold. Several members one after the other are read as the
//!   one file the RFC says they are.
//! - The bits are read many at once: bytes are taken ahead, a code's
//!   symbol is looked up from the bits to come, and a match is read out a
//!   run at a time. [`read_bit_by_bit`] reads the same input one bit at a
//!   time, and the two are held to the same answer, the same refusal and
//!   the same place.
//! - Deflate is read whole: stored blocks, blocks packed by the code every
//!   reader knows, and blocks packed by a code of their own. A code that
//!   gives more codes than its bits hold, or leaves some that are no
//!   symbol's, is refused, as is a match that starts before its member's
//!   first byte: no member reads what another made.
//! - [`Limits`] bound how many bytes come out, how many come out for each
//!   that went in, which is what stops a bomb, how many members there are,
//!   how many blocks hold nothing, which cost a reader work and give it
//!   no byte to count, and how long a member's name, comment and extra
//!   field are. Each is refused by a kind of its own, before the bytes it
//!   speaks of are made.
//! - Every checksum is held: the header's own where it has one, and each
//!   member's CRC-32 and size. What follows the last member must be a
//!   member.
//!
//! Nothing here touches a disk or waits: bytes go in and bytes come out.
//! There is no writer.
//!
//! # What is not read
//!
//! A member's name, comment, time and extra field are read past and not
//! answered. The zlib wrapper of RFC 1950 and a bare deflate stream are not
//! gzip, and are refused as no member.
//!
//! # Nothing printed
//!
//! An [`Error`] holds a kind and a place in the input, and nothing of the
//! bytes.
//!
//! With the `problem` feature, which is off by default, [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_gzip::{Kind, Limits, read};
//!
//! // "hello", stored as it is, with its CRC-32 and its size after it.
//! let packed = [
//!     0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0, 1, 5, 0, 0xfa, 0xff, b'h', b'e', b'l', b'l', b'o',
//!     0x86, 0xa6, 0x10, 0x36, 5, 0, 0, 0,
//! ];
//! assert_eq!(read(&packed, Limits::new())?, b"hello");
//!
//! // A bound on what comes out is held before the bytes are made.
//! let small = read(&packed, Limits::new().output_bytes(4)).unwrap_err();
//! assert_eq!(small.reason(), Kind::TooLarge { most: 4 });
//! assert_eq!((small.kind(), small.place()), ("too_large", 15));
//! # Ok::<(), lunarlight_gzip::Error>(())
//! ```

#![forbid(unsafe_code)]
// A member is a stranger's bytes, and an overflow in a count of them
// panics in a debug build and wraps in a release one. A place within the
// bytes held or made saturates, as none passes their length; the codes a
// set of lengths leaves are checked, and a set that takes more than there
// are is refused; a mask of low bits wraps, as a mask of every bit must.
#![deny(clippy::arithmetic_side_effects)]

mod bits;
mod crc;
mod error;
mod huffman;
mod inflate;
mod limits;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod table;
#[cfg(test)]
mod tables;
mod window;

pub use error::{Error, Kind};
pub use limits::Limits;
pub use read::{read, read_bit_by_bit};
