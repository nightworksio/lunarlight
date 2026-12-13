//! Layer 0, base: where a byte offset is in a text, as a line and a column,
//! and the way back, and text read from bytes.
//!
//! A parser knows where a thing is in bytes, and a person, an editor and an
//! annotation want a line and a column. Every tool that reports a place in
//! a text needs the same small answer, and the places it goes wrong are the
//! same too: `\r\n` counted as two line ends, a column counted in bytes for
//! a reader who counts characters, an offset inside a character, an offset
//! past the end. They are answered here once.
//!
//! - [`Lines`] indexes a text once, and then answers the line of an offset,
//!   the [`Position`] of an offset, the offset of a position, and the bytes
//!   of a line.
//! - [`split`] walks the lines of a text and [`line_of`] finds the line of
//!   one offset, both without an index, for a text asked about once.
//! - [`Place`] is where a reader that refuses a text says the fault is: the
//!   byte and its line, written `line 3`. A [`Refusal`] is the error each
//!   such reader gives: a kind of the reader's own, a [`Reason`], and the
//!   place. [`Limits`] are the bytes and the depth a reader takes on, with
//!   the reader's own defaults.
//! - [`Decoding`] reads bytes as text: UTF-8, UTF-16 in either byte order,
//!   or Windows-1252 for old exports, within a bound of bytes, into a
//!   [`Decoded`] text that knows the bytes each part was read from.
//!
//! # Line ends
//!
//! `\n` and `\r\n` end a line, and `\r\n` is one line end. Whether a lone
//! `\r` ends one too is the caller's choice, as [`Ends`]: editors, the
//! Language Server Protocol and `CommonMark` count it, and compilers,
//! tree-sitter and `git` read it as a character of its line. A position
//! agrees with the tool it is shown beside only when both count the same
//! line ends. [`Ends::All`] counts all three and is the default. No other
//! character ends a line.
//!
//! # Columns
//!
//! A column is counted from 1 in the [`Unit`] the caller asks for: bytes,
//! characters, or UTF-16 code units, which the Language Server Protocol and
//! JavaScript count in.
//!
//! # Text from bytes
//!
//! A file from another tool is bytes, and says what it is written in only
//! by how it starts, if at all: a byte order mark, a first character that
//! is half zeros in UTF-16, or bytes that are not UTF-8 because they were
//! written in Windows-1252. [`Decoding`] reads those signs in one order,
//! which the reader of each format chooses from, so that readers of
//! different formats read one file alike.
//!
//! Nothing is replaced. A byte that is not UTF-8, and half of a UTF-16
//! surrogate pair without the other half, are each a [`DecodeError`] that
//! says where, so text read here is the text that was sent. A bound counts
//! the bytes before they are decoded, so it holds whatever they decode
//! into. Windows-1252 is read as WHATWG's encoding standard reads it: its
//! five bytes that Microsoft's table leaves undefined, `0x81`, `0x8D`,
//! `0x8F`, `0x90` and `0x9D`, are the control characters of their number,
//! so every byte is a character, as it is in every browser.
//!
//! # What has no answer
//!
//! Nothing here panics. An offset past the end of the text, an offset that
//! is a byte inside a character when the column counts characters or
//! UTF-16, a line the text does not have and a column its line does not
//! have are each an [`Error`] that says which. The one question that always
//! has an answer is the line of an offset: past the end it is the last line,
//! where the text stops.
//!
//! # Credentials
//!
//! A text may hold anything its author wrote, a credential included. The
//! `Debug` of [`Lines`], [`Split`] and [`Decoded`] says how long the text is
//! and never what it says, and everything else here is numbers, or a
//! reader's kind of fault, which holds numbers at most.
//!
//! ```
//! use lunarlight_lines::{Lines, Position, Unit};
//!
//! let lines = Lines::new("first\r\nsecond é line\rthird");
//! let at = lines.text().find("line").unwrap_or_default();
//! assert_eq!(lines.line_of(at), 2);
//! assert_eq!(lines.position(at, Unit::Char), Ok(Position::new(2, 10)));
//! assert_eq!(lines.position(at, Unit::Byte), Ok(Position::new(2, 11)));
//! assert_eq!(lines.offset(Position::new(2, 10), Unit::Char), Ok(at));
//! assert_eq!(lines.line(3).map(|line| line.content), Some(22..27));
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's text counts its lengths and offsets, and an
// overflow there panics in a debug build and wraps in a release one. Each
// sum is checked or saturating, and says why it cannot pass the text.
#![deny(clippy::arithmetic_side_effects)]

mod decode;
mod error;
mod lines;
mod place;
mod position;
mod refusal;
mod split;

pub use decode::{DecodeError, DecodeKind, Decoded, Decoding, Encoding, windows_1252};
pub use error::Error;
pub use lines::Lines;
pub use place::{Limits, Place};
pub use position::{Position, Unit};
pub use refusal::{Reason, Refusal};
pub use split::{Ends, Line, Split, line_of, split};
