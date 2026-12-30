//! Moth's contract: each route an application describes held to the route
//! it has, kept as the application's `lunarlight-contract` contract, and a
//! request's body held to its type and its rules before the handler has it.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime. Its row in the architecture table
//! lists no outside crate but `http`.
//!
//! The contract itself, its `OpenAPI` document, the diff against the one
//! released and the clients written from it, is `lunarlight-contract`'s, a
//! component an application names beside this crate: its `Contract`, its
//! `Operation` and the rest.
//!
//! # A route's types
//!
//! A handler reads its body and answers through extractors of any type, and
//! the core keeps no word of which. So an application says it: each route a
//! client calls is described, after it is added, as an `Operation`, and
//! [`AppContract::describe`] holds the description to a route the
//! application has.
//!
//! - An operation of a route that is going, as `lunarlight_moth::Group::retired`
//!   has it, goes as its route does, and one of a route held to an
//!   `Idempotency-Key`, as `lunarlight_moth::Group::idempotent` has it, is
//!   asked with one as its route is. An operation said to be otherwise is
//!   refused.
//! - An operation of a route the application admits somebody to before it
//!   looks for one names the refusal of a stranger, which
//!   [`AppContract::refusing_first`] gives its code and status.
//! - [`AppContract::guarded_by`] says how each operation but a public one is
//!   sent its credential, and [`AppContract::sends`] lists each webhook the
//!   application sends.
//!
//! # What is here
//!
//! - [`AppContract`]: an application's contract, each route described.
//! - [`Valid`] reads a request's body as its type says it is: a body that
//!   is off its type's schema is answered `422` with one problem that
//!   names every place it is off, before the handler has it. A `format`
//!   the schema names is held as every other keyword is.
//! - [`Rules`] hold that body to what no schema says, once it is of its
//!   type: a rule over the value, or an [`Ask`] of a store. The route names
//!   them, in the order they run, and the same `422` names each place that
//!   breaks one, by the kind the route gave the rule. `Operation::ruled`
//!   names those kinds in the document.
//! - [`MESSAGES`], the catalog that puts a refused body into its reader's
//!   language.
//!
//! With the `problem` feature, on by default as it is in every crate of
//! Moth, the contract's errors and a refused body each explain themselves
//! as a `lunarlight_problem::Problem`.
//!
//! Moth is written in Rust alone, so this crate has no twin and no vectors:
//! its tests are its own.
//!
//! ```
//! use lunarlight_contract::{Contract, Operation, Typed, diff};
//! use lunarlight_moth::App;
//! use lunarlight_moth_contract::AppContract;
//!
//! struct Note;
//!
//! impl Typed for Note {
//!     const NAME: &str = "Note";
//!     const SCHEMA: &str = r#"{"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]}"#;
//! }
//!
//! async fn show() -> &'static str {
//!     "{\"text\": \"Buy milk\"}"
//! }
//!
//! let app = App::new(())
//!     .get("/notes/{id}", show)?
//!     .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))?;
//! let contract = app.contract().ok_or("a route is described")?;
//!
//! let released = Contract::read(&contract.openapi("Notes", "1.0.0"))?;
//! assert!(diff(&released, contract).holds().is_ok());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod places;
mod rule;
#[cfg(test)]
mod testing;
mod valid;

pub use app::AppContract;
/// The contract's own types, `lunarlight-contract`'s, which an application
/// describes its routes with.
pub use lunarlight_contract::{
    Breaking, Carrier, Change, Client, Contract, Declined, Delivery, Diff, Difference, Error, Form,
    Held, Keyed, Kind, Language, Method, Operation, Query, Reason, Refusal, Skipped, Source,
    Success, Version, What, diff, diff_on,
};
/// A JSON Pointer (RFC 6901), `lunarlight-json`'s: the place in a body a
/// rule names.
pub use lunarlight_json::Pointer;
/// A type and its schema, `lunarlight-typed`'s, which a body is read as;
/// and a format one names that is not known.
pub use lunarlight_typed::{Described, Typed, Types, Unknown};
pub use rule::{Ask, Asking, Faults, Ruled, Rules};
pub use valid::{INVALID, Invalid, MOST_PLACES, MOST_PLACES_BYTES, UNCHECKED, Unchecked, Valid};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a body that was refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
