//! Layer 1, values: a JSON document checked against a JSON Schema (draft
//! 2020-12), the schema read into a model of types, and two such models
//! compared for what a change breaks.
//!
//! A schema is a promise about a document, and a reader that half keeps it
//! is worse than none: a keyword it does not know is passed over, so a
//! `minimun` that was meant as `minimum` checks nothing, and a `$ref` it
//! follows over the network makes every check a request to whoever wrote
//! the schema.
//!
//! So the keywords taken are stated, in [`KEYWORDS`], and a schema that
//! uses any other is refused by its name and its place, never read in part:
//!
//! - every keyword of the 2020-12 core, applicator, validation, meta-data,
//!   format-annotation and content vocabularies but five: `$dynamicRef`,
//!   `$dynamicAnchor`, `$vocabulary`, `unevaluatedItems` and
//!   `unevaluatedProperties`, which are refused as any unknown keyword is;
//! - `format`, `contentEncoding`, `contentMediaType` and `contentSchema`
//!   as the 2020-12 dialect reads them by default: as words about a value
//!   that assert nothing; and `format` as an assertion where a caller asks
//!   for the format-assertion vocabulary ([`Schema::asserting_formats`]),
//!   each of the [`FORMATS`] read as its RFC writes it, three of them asked
//!   of a text without a schema too, by [`is_date_time`], [`is_uri`] and
//!   [`is_uri_reference`];
//! - `pattern` and `patternProperties` in the part of ECMA-262's regular
//!   expressions that every language reads alike, searched for in linear
//!   time by one machine, written here and in the TypeScript package
//!   alike, so no pattern of a stranger's can stall a check; lookaround,
//!   backreferences and Unicode properties are refused.
//!
//! A schema is read from the documents a caller hands over, each under a
//! name: a path such as `defs/Panel.json`, resolved as RFC 3986 resolves
//! a reference, or a URI.
//!
//! A `$ref` resolves among them, by a document's name, its `$id` or that of
//! a schema within it, a JSON Pointer or an `$anchor`, and a reference to
//! anything else is refused as remote: nothing is ever fetched. A schema
//! that reaches itself without reading into the value, which would check
//! forever, is refused as a cycle.
//!
//! - [`Schema::read`] reads one document, [`Schema::read_all`] several.
//! - [`Schema::check`] holds a document to it, and answers the first place
//!   it is off as a [`Failure`]: the keyword, its place in the schema, and
//!   the bytes of the value it refused, never the value itself.
//! - [`Schema::check_every`] answers every place it is off, up to a count
//!   the caller gives: each an [`Unmet`], the place in the value as a JSON
//!   Pointer and the first keyword it does not meet there.
//! - [`Schema::model`] reads the schema's types into a [`Model`]: structs,
//!   tagged and untagged unions, aliases, lists, tuples, maps and closed
//!   sets of values, with a field that may be left out told apart from one
//!   that may be null.
//! - [`Schema::read_marking`] takes a keyword of the caller's that marks a
//!   secret, such as `x-secret`, and the model has what is so marked as a
//!   [`Type::Secret`], for a generator to keep out of what is printed.
//! - [`compare`] tells what changed between two models, and for each
//!   [`Change`] whether it breaks a client that reads values of that type,
//!   one that writes them, or both.
//!   The options of an untagged union are matched by the key each has of its
//!   own, where every one has, so that an option added is an addition.
//!
//! Numbers are read as they are written, in decimal and not through a
//! double, so `0.1` is a multiple of `0.01` and `1e400` is greater than
//! any double, in every language. A string's length is counted in
//! characters, as JSON Schema counts it.
//!
//! Everything is bounded by [`Limits`]: the bytes and depth of each
//! document, how many documents and schemas there are, how many
//! instructions a pattern compiles to, how deep a check nests, and how much
//! work one check does. An [`Error`] names its kind, the document and the
//! place in it, and never quotes a value of the document checked.
//!
//! A limit passed is `too_large`, `too_deep` or `too_much`, with the `Bound` it
//! is and what it is set to, and `Kind::is_bound` tells it from a fault. A text
//! the JSON reader refuses keeps the reader's own kind, its line and its byte;
//! the reader's bytes and depth are this crate's bounds.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`.
//!
//! The answers are in `vectors/schema/`, the official JSON Schema Test
//! Suite's among them, for every implementation that reads them, and the
//! TypeScript package gives the same.
//!
//! ```
//! use lunarlight_schema::Schema;
//!
//! let schema = Schema::read(r#"{
//!     "type": "object",
//!     "properties": { "age": { "type": "integer", "minimum": 0 } },
//!     "required": ["age"]
//! }"#)?;
//! assert!(schema.check(r#"{"age": 42}"#)?.is_none());
//!
//! let failure = schema.check(r#"{"age": -1}"#)?.expect("it is off");
//! assert_eq!(failure.keyword(), "minimum");
//! assert_eq!(failure.at(), "/properties/age/minimum");
//! assert_eq!(failure.span(), 8..10);
//!
//! let refused = Schema::read(r#"{"minimun": 0}"#).expect_err("not a keyword");
//! assert_eq!(refused.kind(), "untaken");
//! assert_eq!(refused.keyword(), Some("minimun"));
//! # Ok::<(), lunarlight_schema::Error>(())
//! ```

#![forbid(unsafe_code)]
// A checker counts its work, its depth and the places of what it reads, and
// an overflow there panics in a debug build and wraps in a release one.
// Each count is checked or saturating, and says why it cannot pass what it
// counts.
#![deny(clippy::arithmetic_side_effects)]

mod check;
mod compare;
mod compile;
mod error;
mod format;
mod index;
mod keyword;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod model;
mod number;
#[cfg(feature = "problem")]
mod problem;
mod regex;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod value;

pub use check::{Every, Failure, Unmet};
pub use compare::{Change, What, compare};
pub use compile::Schema;
pub use error::{Bound, Error, Kind};
pub use format::{FORMATS, is_date_time, is_uri, is_uri_reference};
pub use keyword::{DIALECT, KEYWORDS};
pub use limits::Limits;
pub use model::{
    Constant, Definition, Field, Model, Preset, Rest, Shape, Struct, Tagged, Type, Variant,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused schema into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
