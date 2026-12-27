//! Moth's contract: each route's request and response types read as a
//! contract in the JSON Schema subset `schema` reads, written as an `OpenAPI`
//! 3.1 document, held by a diff against the contract last released that
//! fails a change that would break a client, and written as a client in
//! Rust, TypeScript, PHP and Python through `codegen`'s emitters.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime. Its row in the architecture table
//! lists no outside crate.
//!
//! # A route's types
//!
//! A handler reads its body and answers through extractors of any type, and
//! the core keeps no word of which.
//!
//! So an application says it: each type a route reads or answers with
//! implements [`Typed`], its name and its JSON Schema, written by hand or
//! by the `Typed` derive of `lunarlight-moth-derive`, an optional crate
//! this one does not name.
//!
//! Each route a client calls is described, after it is added, as an
//! [`Operation`]: its name, its method and template, the parameters of
//! its query, the type of its body, and what it answers on each status of
//! success.
//!
//! An operation may answer on several: `200` with what it made and `202`
//! with a job that makes it, say, which each client tells apart. A
//! parameter of its query is a text, or texts repeated, `?tag=a&tag=b`.
//!
//! An application whose schemas are made when it runs, derived from its
//! types, describes each as a [`Described`] instead: the types a schema
//! holds in its `$defs` are types of the contract beside it.
//!
//! A body or an answer may be one of a few objects as well as one, which a
//! client reads as whichever it is: each named, or written in place as serde
//! writes a variant of an enum tagged by its name, an object of one member.
//! Each client names one after the union and that member (`SetBody` and
//! `font-size` make `SetBodyFontSize`).
//!
//! A body or an answer may be a list of such objects too, as a route that
//! lists answers: [`Operation::body_list`] and [`Operation::answers_list`]
//! name the type of each item, and each client takes and answers a list of
//! it.
//!
//! [`AppContract::describe`] holds the description to a route the
//! application has, and keeps it in the application's [`Contract`].
//!
//! [`AppContract::guarded_by`] says, by a [`Carrier`], how each operation
//! but a [`public`](Operation::public) one is sent its credential: in a
//! header of its own, or as a bearer token. Each client holds the one its
//! caller gives it, sends it, and never prints it.
//!
//! An operation names the problems a caller acts on with
//! [`Operation::refuses`], by their code and status. Each client tells one
//! its operation names from any other error by the problem's `code`.
//!
//! An operation may answer with a stream of server-sent events, each one's
//! data JSON of a type, with [`Operation::streams`]. Each client hands the
//! stream over unread, typed by its events: heartbeats and resuming are
//! read by the caller's own code.
//!
//! An operation may answer with a file, with [`Operation::answers_file`],
//! held in memory or streamed as the contract chooses. A client answers a
//! file in memory as a `Download`, its bytes with its name and its content
//! type, and hands a streamed one over unread, as a stream of events. A
//! file of one content type, a picture of `image/png`, is told with
//! [`Operation::answers_file_of`], and each client asks for that type.
//!
//! An application lists each webhook it sends, with [`AppContract::sends`]:
//! a [`Delivery`] of its name and the type of its body, which a subscriber
//! reads. The document names each, and a change that breaks a subscriber is
//! one that breaks a client.
//!
//! # What is here
//!
//! - [`Contract`]: the operations, and every type they name read as one
//!   schema of `lunarlight-schema`'s, each under its name in `$defs`. An
//!   operation is checked as it is added, so a contract is always one
//!   every client can be written from: each name of an operation or a
//!   parameter one every language can write and none two names fold to
//!   alike, each type's name kept and written by each client as
//!   `lunarlight-codegen` names it, each type a schema names in
//!   it, each body and answer an object or a list of objects, each of
//!   which can gain a field without
//!   breaking a client, one route named by one set of parameters, and no
//!   body where its method or its status carries none.
//! - [`Contract::openapi`] writes it as an `OpenAPI` 3.1 document, and
//!   [`Contract::openapi_in`] as one of the [`Version`] it is asked for:
//!   3.2 says what each event of a stream is, which 3.1 has no word for,
//!   and [`Contract::unsaid`] lists what a version leaves out.
//!   [`Contract::read`] reads one back, so the contract released is kept as
//!   the document it was published as.
//! - [`Contract::read_any`] reads a document of any writer, of `OpenAPI`
//!   3.2, 3.1 or 3.0: it keeps what a contract holds, and lists each part it
//!   does not as a [`Skipped`], by its place and its [`Reason`].
//! - [`diff`] compares the contract released with the one an application
//!   builds, and [`Diff::holds`] fails where a change breaks a client
//!   written against the first: a release's check. An operation of a route
//!   that is going, as `lunarlight_moth::Group::retired` has it, is
//!   `deprecated` in the document with the day it goes, and [`diff_on`]
//!   lets it be taken out on that day and no sooner. One of a route that is
//!   asked with an `Idempotency-Key`, as `lunarlight_moth::Group::idempotent`
//!   has it, names the header in the document and the kind of each problem a
//!   key is refused by, and each client's function takes the key.
//! - [`Client`] writes a client of the contract in Rust, TypeScript, PHP
//!   or Python: the types through `lunarlight-codegen`'s generator, and
//!   the operations beside them, over a transport of the caller's. Two
//!   names of a type that the language writes alike are refused, unless
//!   [`Client::numbered`] asks for a number after the second. An operation
//!   that is going is marked deprecated as each language marks one.
//!
//! - [`Valid`] reads a request's body as [`Typed`] says it is: a body that
//!   is off its type's schema is answered `422` with one problem that
//!   names every place it is off, before the handler has it. A `format`
//!   the schema names is held as every other keyword is.
//! - [`Rules`] hold that body to what no schema says, once it is of its
//!   type: a rule over the value, or an [`Ask`] of a store. The route names
//!   them, in the order they run, and the same `422` names each place that
//!   breaks one, by the kind the route gave the rule. [`Operation::ruled`]
//!   names those kinds in the document.
//! - A type's schema names only a `format` the contract knows for a value
//!   of its type: a string's that a body is held to, a whole number's
//!   width, or a number's `float` or `double`. [`Contract::with`] refuses
//!   another as an [`Unknown`] says it, with the one it most likely
//!   meant, since a format no reader knows holds nothing. A document
//!   [`Contract::read`] or [`Contract::read_any`] reads keeps each format it
//!   names.
//!
//! With the `problem` feature, on by default as it is in every crate of
//! Moth, an [`Error`] and a [`Breaking`] each explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! Each client reads the places a `422` names from the answer it was
//! refused with, by `invalid` on its error, or on its answer in Rust.
//!
//! Each client refuses an answer that is not of its type, and
//! [`Client::open`] writes one that takes a word or a variant the contract
//! does not name yet, for a client released apart from its service. They
//! are alike but in two things:
//!
//! - the client in TypeScript reads a number as JavaScript does, so it
//!   cannot tell `1` from `1.0`, and takes an integer to be one no larger in
//!   magnitude than `Number.MAX_SAFE_INTEGER`;
//! - the client in Rust holds an integer in the width its `format` names,
//!   so it refuses one that does not fit, `-1` where it is a `uint32`.
//!
//! Moth is written in Rust alone, so the contract has no twin and no
//! vectors: its tests are its own, and each client it writes in Rust,
//! TypeScript and PHP is read back by its language's grammar in them. The
//! client in Rust is compiled and run in them too, and the clients in
//! Python, PHP and TypeScript are compiled and run by their own programs
//! in tests that are asked for, as `just contract-clients` asks.
//!
//! The client in Rust they compile, under `tests/clients/rust/`, is
//! generated and never written by hand. A test of its own holds it to the
//! generator, and writes it anew where testkit's switch asks:
//! `LUNARLIGHT_REFRESH_GOLDEN=1 cargo test -p lunarlight-moth-contract
//! --test clients_written`.
//!
//! ```
//! use lunarlight_moth::App;
//! use lunarlight_moth_contract::{AppContract, Client, Contract, Language, Operation, Typed, diff};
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
//! let openapi = contract.openapi("Notes", "1.0.0");
//! assert!(openapi.contains(r##""$ref": "#/components/schemas/Note""##));
//!
//! let released = Contract::read(&openapi)?;
//! assert!(diff(&released, contract).holds().is_ok());
//! assert!(diff(&released, &Contract::new()).holds().is_err());
//!
//! let files = Client::new(Language::TypeScript).files(contract)?;
//! let client = files.iter().find(|file| file.path == "client.ts").ok_or("a client")?;
//! assert!(client.text.contains("async showNote(id: string): Promise<_types.Note> {"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod any;
mod app;
mod carrier;
mod client;
mod contract;
mod delivery;
mod diff;
mod error;
mod format;
mod keyed;
mod media;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod openapi;
mod operation;
mod places;
#[cfg(feature = "problem")]
mod problem;
mod retirement;
mod rule;
#[cfg(test)]
mod testing;
mod valid;

pub use any::{Reason, Skipped};
pub use app::AppContract;
pub use carrier::Carrier;
pub use client::{Client, Source};
pub use contract::Contract;
pub use delivery::Delivery;
pub use diff::{Breaking, Change, Diff, Difference, diff, diff_on};
pub use error::{Error, Kind};
/// The languages a client is written in: `lunarlight-codegen`'s, so that a
/// caller names one as every generator does.
pub use lunarlight_codegen::Language;
/// A JSON Pointer (RFC 6901), `lunarlight-json`'s: the place in a body a
/// rule names.
pub use lunarlight_json::Pointer;
/// Whether each request names an `Idempotency-Key`, as Moth's
/// `App::keyed` says of a route.
pub use lunarlight_moth::Keyed;
/// How a type changed, as `lunarlight-schema` compares two: what a
/// [`Change::Type`] holds.
pub use lunarlight_schema::What;
/// A type and its schema, `lunarlight-typed`'s, so that a program that is no
/// application of Moth's says its types the same way; and a format one names
/// that is not known.
pub use lunarlight_typed::{Described, Typed, Types, Unknown};
pub use openapi::Version;
pub use operation::{Declined, Form, Held, Method, Operation, Query, Refusal, Success};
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
