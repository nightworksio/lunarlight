//! Layer 1, values: a TOML file read as a TOML reader reads its structure,
//! and edited a value at a time with every other byte as it was.
//!
//! A program that writes into a TOML file another program or a person
//! owns, a project's manifest or a tool's settings, changes one value and
//! keeps every comment, blank line and key where the author put them.
//!
//! A writer that read the values and wrote them out again would lose all
//! of that, so each edit here rewrites the bytes of one value, adds the
//! lines of one key, or takes out those of one, and a file read and
//! written back unchanged is the same bytes.
//!
//! - [`Toml::read`] reads a file within [`Limits`], and refuses what a TOML
//!   reader refuses of its structure: a table or a key defined twice among
//!   it.
//! - [`Toml::get`] reads the [`Value`] at a key path, of the types every
//!   language reads alike: text, an integer, a boolean, a list, and a
//!   table. [`Toml::settings`] names every value the file sets,
//!   [`Toml::keys`] the keys of a table, [`Toml::len`] the items of an
//!   array, [`Toml::span`] where a value is written, and
//!   [`Toml::sectioned`] whether a table is written under headers.
//! - The edits are those of `lunarlight-json`'s session, and mean what
//!   they mean there: [`Toml::set`] a value the file has, [`Toml::put`]
//!   one with what is missing on the way added, [`Toml::insert`] a key a
//!   table lacks, [`Toml::insert_at`] an index among its members,
//!   [`Toml::remove`] and [`Toml::rename`].
//! - Four are TOML's own: [`Toml::push`] an item onto an array or an
//!   array of tables, `[[…]]`, [`Toml::clear`] a table so that it is
//!   filled again in its place, [`Toml::splice`] in another file's table
//!   with its own bytes, and [`Toml::comment`] what a path names with a
//!   line above it.
//! - [`quoted`] writes a text as a basic string, and [`quote_into`] onto a
//!   buffer: the one writer of a TOML string on one line, which every
//!   edit writes through. A text of several lines written over one in
//!   three quotes, or given a line of its own, stays over lines in three
//!   quotes, so that a change to one of its lines changes one line of
//!   the file. [`bare`] reads a value written without quotes.
//! - [`spelt`] says what a value written without quotes is where it is
//!   spelt as TOML spells one, a [`Spelt`]: a boolean, an integer, a
//!   float, a date or a time. Reading leaves that spelling to the program
//!   the file is for, and [`Toml::spelling`] holds every such value of a
//!   file to it for a caller that is that program.
//! - [`Error::refused`] reads a TOML reader's refusal of a program's own
//!   settings, `toml`'s, `toml_edit`'s or the program's check of a value it
//!   holds the span of, into the line, the column and the key path of the
//!   setting it is at, and its message into a [`Reason`].
//!   [`Error::setting`] goes the other way, for a setting the program
//!   refuses by a check of its own after the reader took it: from its key
//!   path to the place it is written.
//! - An [`Error`] says what is wrong, as a [`Kind`], and where: the byte,
//!   and the line and the column an editor shows. Where it is about one
//!   setting it holds that setting's key path. It never quotes the file,
//!   the key path included, which the caller shows where it chooses. With
//!   the `problem` feature, which is off by default, it explains itself as
//!   a `lunarlight_problem::Problem`.
//!
//! Nothing here touches a disk: text goes in and text comes out, so the
//! caller writes a file the way it writes any other.
//!
//! # Which TOML is read
//!
//! The structure is read as TOML 1.1 has it, which reads every TOML 1.0
//! file as TOML 1.0 does: a header's and a key's spelling, the four kinds
//! of string and their escapes, the arrays and the inline tables, a
//! comment and a line end. Arrays and inline tables nest at most
//! [`MOST_DEPTH`] deep, and a value to write whose lists and tables nest
//! deeper is refused before it is written.
//!
//! How a number or a date is spelt is not read: no edit changes it, and
//! the program that reads the file refuses it there. A float has no one
//! spelling in every language, and a date or a time is held differently by
//! each reader, so neither is a [`Value`]: reading one answers nothing, and
//! a caller that sets one writes it as text.
//!
//! # A line
//!
//! A line ends at `\n`, and a `\r` before it is part of its end, so a file
//! written on Windows is read as the same lines. A line that is added to a
//! file is written with the line end the file's first line ends with, or
//! `\n` in a file of one line.
//!
//! # A refusal's place
//!
//! A program reads its own settings with a TOML reader and serde, and the
//! reader says where it stopped as a span of bytes and why as a message. A
//! person fixes the file in an editor, so the span is read here into the
//! line and the column the editor shows and into the key path of the
//! setting there, `vendor.1.surface.0.base`; and the message, serde's or
//! the reader's own, into a [`Reason`].
//!
//! Neither the message nor the key path is kept in the error's own
//! message: the reader's message quotes the file, a value it holds among
//! it, and the key path names a setting of the file.
//!
//! The key path is found by reading the file's structure up to that byte
//! as a TOML reader's lexer reads it, without reading a value: the table
//! each header opens, an array of tables counted item by item, the keys of
//! each line, the items of each array and the entries of each inline
//! table.
//!
//! Every TOML reader, `toml`, `toml_edit` and serde's spans alike, gives a
//! span of the same bytes, so what is taken is the span and the message,
//! never one crate's error type.
//!
//! A program also refuses a setting after the reader took it, by a check
//! of its own: a port that is taken, two entries with one name.
//!
//! It knows the setting by its key path, and the place is found the other
//! way, from the path to the byte the setting is written at, by the same
//! reading of the file's structure: each step of the path being read is
//! pushed with the byte it starts at, and the first byte the whole path is
//! pushed at is the setting's place.
//!
//! ```
//! use lunarlight_toml::{Error, Kind, Limits, Reason, Toml, Value};
//!
//! let written = "[package]\nversion = \"1.0.0\" # bumped by CI\n";
//! let mut manifest = Toml::read(written, Limits::new())?;
//! manifest.set(&["package", "version"], &Value::Text("1.1.0".to_owned()))?;
//! manifest.put(&["tool", "app", "strict"], &Value::Bool(true))?;
//! assert_eq!(
//!     manifest.text(),
//!     "[package]\nversion = \"1.1.0\" # bumped by CI\n\n[tool.app]\nstrict = true\n",
//! );
//! assert_eq!(manifest.get(&["tool", "app", "strict"]), Some(Value::Bool(true)));
//!
//! let text = "[server]\nport = \"eighty\"\n";
//! let error = Error::refused(text, Some(16..24), "invalid type: string \"eighty\", expected u16");
//! assert_eq!(error.reason(), Kind::Refused(Reason::InvalidType));
//! assert_eq!((error.line(), error.column()), (Some(2), Some(8)));
//! assert_eq!(
//!     error.with_path().to_string(),
//!     "line 2, column 8, setting server.port: a value is not of the type its setting takes",
//! );
//! # Ok::<(), lunarlight_toml::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub use document::{MOST_DEPTH, bare};
pub use error::{Error, Kind, dotted_path};
use escape::unescaped;
pub use file::Toml;
pub use limits::Limits;
use place::{path, place};
pub use reason::Reason;
pub use spelt::{Spelt, spelt};
pub use value::{Value, quote_into, quoted};

mod document;
mod error;
mod escape;
mod file;
mod lex;
mod limits;
mod lined;
mod place;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod reason;
mod spelt;
#[cfg(test)]
mod tables;
mod value;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused file into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tests;
