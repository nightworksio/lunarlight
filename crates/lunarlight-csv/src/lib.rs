//! Layer 1, values: CSV read from the bytes a person or a tool exports, and
//! written so that a spreadsheet opens it as text.
//!
//! A CSV file comes from a spreadsheet, a bank or a script, and each writes
//! its own dialect: a comma, a semicolon where the comma is the decimal
//! sign, a tab from "Unicode text", a byte order mark, UTF-16, or
//! Windows-1252 from an old export. A file written for a person is opened
//! in a spreadsheet, which runs a cell that starts like a formula. Both
//! sides are answered here once.
//!
//! - [`Reading`] reads bytes, or text already read, into a [`Table`] of
//!   [`Row`]s, each with the line it starts on, within [`Limits`] that
//!   bound the file, its rows, a row, the cells of a row and a cell. It finds the delimiter
//!   unless the caller names one, and gives the text alone where a caller
//!   looks at it before it is cut.
//! - [`Writer`] writes a row, each cell guarded and quoted as it must be,
//!   ended with `\r\n` as RFC 4180 and every spreadsheet read it.
//!   [`MARK`] is the byte order mark that makes Excel read UTF-8.
//! - [`guarded`] and [`unguarded`] put the guard on a cell a spreadsheet
//!   would run as a formula, and take it off again.
//!
//! # Reading
//!
//! The bytes are read through `lunarlight-lines`: UTF-8, its byte order
//! mark left out; UTF-16 in the byte order its mark says, as Excel saves
//! "Unicode text"; and, where the caller asks, bytes that are not UTF-8 as
//! Windows-1252, for the exports of software that never moved on. The
//! bound on the file counts its bytes before they are decoded.
//!
//! A cell may be wrapped in double quotes, and then holds the delimiter, a
//! line break or a doubled quote as text. A quote opens a cell only at its
//! very start: one further in is an inch mark or a typing error, and is
//! kept as written.
//!
//! A row ends at `\n`, with the `\r` before it outside quotes, and its line
//! end counts toward no limit; a `\r` inside quotes, and one that no `\n`
//! follows, is a character of its cell. The last row needs no line end, and
//! a line end after it adds no row.
//!
//! The delimiter, unless the caller names one, is the one of `,`, `;`, tab
//! and `|` under which the first row has the most cells, cut as every row
//! is; of two with as many, the first in that order, and `,` where none
//! cuts the first row at all.
//!
//! Each limit is held as the file is read, so a file of one endless row is
//! refused before anything is built from it. A refusal is
//! `lunarlight_lines::Refusal`, as every reader's is: it says which limit, and
//! where, the byte of the file the row it was met in starts at and the line
//! that row starts on.
//!
//! A file of more rows than are read is refused at the first row past the
//! limit; a byte that is not text where it is; and a file of more bytes than
//! are read at the limit.
//!
//! # Writing, and the formula guard
//!
//! A spreadsheet runs a cell that starts with `=`, `+`, `-` or `@`, or with
//! their full-width forms, which some locales read as the same, and a cell
//! that starts with a tab or a carriage return, which OWASP counts among
//! the dangerous starts. It skips spaces, tabs and line ends before it
//! looks, so a sign after them counts too.
//!
//! Such a cell is written with a `'` before it, as OWASP advises, and the
//! spreadsheet shows it as text.
//!
//! A plain decimal number, an optional sign, digits, and optionally one decimal
//! sign, a `.` or a `,`, and digits, is a number to a spreadsheet and runs
//! nothing, so `-5`, `+5.5` and `-12,50` are written as they are and a column
//! of amounts still adds up, in a locale of either decimal sign; `-5e3`, `- 5`,
//! `-5+1` and `-1,000.50` are guarded.
//!
//! The guard is one a reader can take off again: a cell that starts with
//! `'`s before a formula is guarded too, so [`unguarded`] takes one `'` off
//! exactly the cells [`guarded`] put one on, and every cell reads back as
//! it was written.
//!
//! A cell is quoted where it holds a quote, a line end, or any delimiter a
//! reader may cut at, so that it reads back whole whichever one the reader
//! finds, and where it starts with a byte order mark, which a reader takes
//! for the file's own at the start of a file.
//!
//! # Credentials
//!
//! A cell may hold anything its author wrote, a credential included. The
//! `Debug` of a [`Table`] and of a [`Row`] says how many rows and cells
//! there are and never what they hold, and an [`Error`] holds numbers.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_csv::{Delimiter, Reading, Writer, unguarded};
//!
//! let written = Writer::new().row(["name", "=1+1", "a;b"]);
//! assert_eq!(written, "name,'=1+1,\"a;b\"\r\n");
//!
//! let table = Reading::new().read(b"\xEF\xBB\xBFname;amount\r\nCaf\xC3\xA9;-5\r\n").unwrap();
//! assert_eq!(table.delimiter(), Delimiter::Semicolon);
//! assert_eq!(table.rows()[1].cells(), ["Café", "-5"]);
//! assert_eq!(unguarded("'=1+1"), "=1+1");
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's file counts its bytes, rows and cells, and an
// overflow there panics in a debug build and wraps in a release one. Every
// count is of a text held in memory, so none reaches `usize::MAX`: each sum
// saturates, which says so and cannot panic.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod guard;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod tables;
mod write;

pub use error::{Error, Kind};
pub use guard::{SIGNS, guarded, unguarded};
pub use limits::Limits;
pub use read::{DELIMITERS, Reading, Row, Table};
pub use write::{Delimiter, MARK, Writer};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_lines::Encoding;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused file into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
