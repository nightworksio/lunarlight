//! Layer 1, values: JSON read into a tree that knows the bytes of every
//! value, and edited by path with every other byte left as it was.
//!
//! A file kept by hand, or by another tool, is changed by replacing the
//! bytes of one value and leaving the rest as its author wrote them: the
//! space, the order of the keys, the escapes, how each number is spelled.
//! A reader that builds values and a writer that prints them lose all of
//! that, so here every value and every key knows where it is written, and
//! an edit is a list of byte ranges to replace.
//!
//! - [`parse`] reads RFC 8259 JSON into a [`Document`]: each [`Node`] has
//!   its span, and each string and key its raw spelling and what it says.
//!   A key repeated in an object is kept and reported by
//!   [`Document::duplicates`], never dropped. [`parse_unique`] reads the
//!   same and refuses a text with a key twice, for a reader of a
//!   stranger's JSON, which two readers could read as saying two things.
//!   [`parse_object`] reads a stranger's bytes so in one call, as UTF-8
//!   and as one object, which is what an answer, a delivery or a record
//!   is. [`parse_frame`] reads a text so within its reader's own limits,
//!   and refuses it as one of the reader's own reasons, a [`Refusal`],
//!   which is how a message of a connection is read.
//! - [`Itemised`] reads a list of many people's things item by item, so
//!   that one nested too deep, or that is no JSON inside, costs no other: a
//!   batch of events, or what every member of every room wrote.
//! - [`Document::set`], [`put`](Document::put), [`insert`](Document::insert),
//!   [`remove`](Document::remove) and [`rename`](Document::rename) plan an
//!   edit by path as [`Edits`], which a caller applies with
//!   [`Edits::apply`] or itself, range by range.
//! - What an edit adds is written as the document writes the same: on a
//!   line of its own where the members are, with their indentation, colon
//!   and comma style, and with `\u` escapes, `\/` or upper-case hex where
//!   the document uses them.
//! - A [`Session`] makes several edits on one text, each planned on the text as
//!   the ones before it left it: a key set after it was added, or an object
//!   made and then filled. [`Session::edits`] answers them all as byte ranges
//!   of the text it was given, every byte no edit touched kept. It holds about
//!   what the text is: past four times as many bytes, it reads its text again
//!   and wipes the rest, unless `Options::compaction(false)` says not to.
//!
//! - [`Document::canonical`] and [`Node::canonical`] write a value as RFC
//!   8785, the JSON Canonicalization Scheme, writes it, for a hash or a
//!   signature over it. A value whose canonical form would not be what its
//!   author wrote has none: an object with a key twice, a number past the
//!   largest double, and, unless [`Integers::Rounded`] is asked for, an
//!   integer that no double holds.
//! - A [`Pointer`] (RFC 6901) names a value by the keys and indexes on the
//!   way to it: read within the same [`Limits`] as a document, written
//!   back escaped, resolved by [`Document::pointed`], and made for any
//!   value by [`Node::pointer`].
//! - [`Node::as_u64`] reads a number written in digits alone as the whole
//!   number it is, to 2⁶⁴ − 1, and never through a double.
//! - [`Node::duration`] reads a number as a span of time in a [`Unit`],
//!   the unit of time of `units`, as a service names a wait in a body,
//!   exactly as it is written in decimal and not through a double, so that
//!   `2500.5` milliseconds is the same wait in every language.
//! - [`quoted`] writes one string as JSON, as `JSON.stringify` and the
//!   canonical form write it, for a writer that needs nothing more, and
//!   [`New::compact`] a whole value so, its members in the order given:
//!   a document a writer serves, hashes or signs is then the same bytes in
//!   every build and every language. [`New::indented`] lays the same value
//!   out over lines, as a file kept beside code is written. [`number`]
//!   writes one double as ECMAScript writes it, for a format beside JSON
//!   that every language must write the same digits in.
//! - [`rpc`] writes a JSON-RPC call and reads its answer, and reads a
//!   server's requests and writes its replies, in 2.0 and in 1.0, one at a
//!   time or as a batch, with notifications and the standard errors: the
//!   envelope read strictly, and what it carries handed over as the
//!   document's own values.
//!
//! Only JSON is read: no comments, no comma after the last member, no
//! quotes but `"`. [`Limits`] bound the size and the depth of what is read,
//! and of what an edit makes. Nothing recurses: the tree is one list, read
//! with a list of what is open, walked and let go of without a call for
//! each level, so no text overflows the stack.
//!
//! What a string with an escape says is built apart from the text, and is
//! wiped when its document is let go of, or when the string is refused
//! partway: a caller that wipes a credential's text once it is read finds
//! no copy of it left behind here.
//!
//! - With the `serde` feature, which is off by default, [`strict`] reads
//!   JSON through serde into a caller's types as `serde_json` does, but a
//!   struct, at any depth, from an object alone: serde would read one from
//!   an array as well, item by item, where every other language's reader
//!   asks for an object.
//! - With the same feature, [`strict::unique`] reads a stranger's text in
//!   one call: within [`Limits`] and with each key of an object once, as
//!   [`parse_unique`] reads it, and then through serde as [`strict`] does.
//!   [`strict::unique_bounded`] reads bytes the caller has bounded so.
//! - With the same feature, [`strict::unread_member`] names the member of the
//!   caller's type a text was not read for, by the type's own name and never
//!   by what the text holds, for an error that says which part is wrong.
//! - With the same feature, [`canonical()`] writes a `serde_json::Value` as
//!   RFC 8785 writes it, as [`Document::canonical`] writes the value read
//!   from text, and [`Node::to_serde`] hands a value read here over as a
//!   `serde_json::Value`: a caller that holds its values so neither writes
//!   them as text nor reads them again.
//!
//! An [`Error`] says what is wrong, where, and on which line, and never
//! quotes the document. With the `problem` feature, which is off by
//! default, it explains itself as a `lunarlight_problem::Problem`, and so
//! does an [`rpc::Invalid`] envelope.
//!
//! ```
//! use lunarlight_json::{New, Options, Step, parse};
//!
//! let text = "{\n  \"greeting\": \"Hello\",\n  \"farewell\": \"Bye\"\n}\n";
//! let document = parse(text, &Options::new())?;
//! let greeting = document.find(&[Step::Key("greeting")]).expect("it is there");
//! assert_eq!(greeting.span(), 16..23);
//! assert_eq!(greeting.as_str(), Some("Hello"));
//!
//! let edits = document.set(&[Step::Key("greeting")], &New::String("Hallo"))?;
//! assert_eq!(
//!     edits.apply(text)?,
//!     "{\n  \"greeting\": \"Hallo\",\n  \"farewell\": \"Bye\"\n}\n"
//! );
//!
//! let edits = document.put(&["menu".into(), "open".into()], &New::from("Open"))?;
//! assert_eq!(
//!     edits.apply(text)?,
//!     "{\n  \"greeting\": \"Hello\",\n  \"farewell\": \"Bye\",\n  \"menu\": {\n    \"open\": \"Open\"\n  }\n}\n"
//! );
//! # Ok::<(), lunarlight_json::Error>(())
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's text counts its lengths, offsets and depth, and
// an overflow there panics in a debug build and wraps in a release one. Each
// sum is checked or saturating, and says why it cannot pass the text.
#![deny(clippy::arithmetic_side_effects)]

mod canonical;
mod document;
mod edit;
mod edits;
mod error;
mod frame;
#[cfg(feature = "serde")]
mod held;
mod itemised;
mod live;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod new;
mod options;
mod parse;
mod plan;
mod pointer;
#[cfg(feature = "problem")]
mod problem;
pub mod rpc;
mod scan;
mod session;
#[cfg(feature = "serde")]
pub mod strict;
mod style;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;

pub use canonical::{Integers, number, quote_into, quoted};
pub use document::{Array, Document, Key, Node, Object, Step, Value};
pub use edits::{Edits, Replacement};
pub use error::{Error, Kind};
pub use frame::{Refusal, Refused, parse_frame};
#[cfg(feature = "serde")]
pub use held::canonical;
pub use itemised::{Item, Itemised, Toward};
pub use new::{New, Number};
pub use options::{Indent, Limits, LineEnd, MOST_INDENT, Options};
pub use parse::{parse, parse_object, parse_unique};
pub use pointer::{Pointer, PointerError, PointerKind};
pub use session::{COMPACTS_PAST, Session};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// The unit a number of time counts, which [`Node::duration`] takes: `units`'
/// own, so that a caller names a second as every crate that reads one does.
pub use lunarlight_units::time::Unit;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a text was not read as JSON into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
