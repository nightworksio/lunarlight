//! Layer 1, values: a type with the JSON Schema of its values beside it.
//!
//! A program that reads another's JSON, or promises some, says what it takes
//! as a JSON Schema: the body of a route, the arguments of an assistant's
//! tool, a message of a queue. This crate is where a type says it once, by a
//! name others refer to it by, so that whatever lists, checks or generates
//! from it reads the same words.
//!
//! - [`Typed`] is a type with its name and its schema as constants, and the
//!   types that schema names. An `impl` is a few lines written by hand, or a
//!   derive writes it. [`Types::join`] writes a schema while the program is
//!   compiled with each reference taken from its type's `NAME`.
//! - [`Types`] are the types something names, each once, by its name.
//! - [`Described`] is a type as a value: [`of`](Described::of) a `Typed`, or
//!   [`new`](Described::new) from a schema made when the program runs. Its
//!   [`document`](Described::document) is one schema that stands by itself,
//!   for a protocol that lists one.
//! - [`Unknown`] is a `format` a schema names that nothing holds a value to,
//!   with the one it most likely meant. A `format` nobody knows says nothing,
//!   and a value its writer meant to hold would pass.
//! - [`refs`] finds the references of a schema and writes them anew, for a
//!   document that keeps its types at another place than `$defs`.
//!
//! ```
//! use lunarlight_typed::{Described, Typed, Types};
//!
//! struct Owner;
//!
//! impl Typed for Owner {
//!     const NAME: &str = "Owner";
//!     const SCHEMA: &str = r#"{"type":"object","properties":{"id":{"type":"string"}}}"#;
//! }
//!
//! struct Note;
//!
//! impl Typed for Note {
//!     const NAME: &str = "Note";
//!     const SCHEMA: &str = r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Owner"}}}"##;
//!
//!     fn uses(types: &mut Types) {
//!         types.add::<Owner>();
//!     }
//! }
//!
//! assert_eq!(
//!     Described::of::<Note>().document()?,
//!     concat!(
//!         r##"{"type":"object","properties":{"owner":{"$ref":"#/$defs/Owner"}},"##,
//!         r#""$defs":{"Owner":{"type":"object","properties":{"id":{"type":"string"}}}}}"#,
//!     )
//! );
//! # Ok::<(), lunarlight_typed::Error>(())
//! ```
//!
//! An [`Error`] names its [`Kind`] and the type it is about. With the
//! `problem` feature, which is off by default, it explains itself as a
//! `lunarlight_problem::Problem`.
//!
//! The trait is Rust's own, so the crate has no twin and no vectors: what a
//! schema means is `lunarlight-schema`'s, which has both.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod format;
mod keyword;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod moved;
#[cfg(feature = "problem")]
mod problem;
mod types;
mod written;

pub use error::{Error, Kind};
pub use format::Unknown;
pub use types::{DEFS, Described, Typed, Types};

/// The references of a schema, found and written anew.
pub mod refs {
    pub use crate::keyword::identifiers;
    pub use crate::moved::{moved, tree};
}

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a type has no schema that is listed into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
