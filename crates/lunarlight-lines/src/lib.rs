//! Layer 0, base: where a byte offset is in a text, as a line and a column,
//! and the way back.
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
//!   byte and its line, written `line 3`. [`Limits`] are the bytes and the
//!   depth a reader takes on, with the reader's own defaults.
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
//! `Debug` of [`Lines`] and of [`Split`] says how long the text is and never
//! what it says, and everything else here is numbers.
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

mod error;
mod lines;
mod place;
mod position;
mod split;

pub use error::Error;
pub use lines::Lines;
pub use place::{Limits, Place};
pub use position::{Position, Unit};
pub use split::{Ends, Line, Split, line_of, split};
