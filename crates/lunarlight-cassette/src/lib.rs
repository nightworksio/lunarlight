//! Layer 4, proof: recording HTTP exchanges to a file with the secrets
//! scrubbed, and replaying them.
//!
//! A test against a real service is slow and needs a credential. A recording
//! of one is neither, provided the credential never reaches the file.
//!
//! ```
//! use lunarlight_cassette::{Cassette, Limits, Replay};
//! use lunarlight_http::{Method, Request};
//!
//! let file = r#"{ "version": 1, "exchanges": [{
//!     "request": { "method": "GET", "url": "https://api.example/notes", "headers": [],
//!                  "body": { "text": [] } },
//!     "response": { "status": 200, "headers": [], "body": { "text": ["[]"] } }
//! }] }"#;
//! let replay = Replay::new(Cassette::from_json(file, Limits::new())?);
//! // What is tested is handed `&replay`, which is an `Http`.
//! # let request = Request::new(Method::Get, "https://api.example/notes".into());
//! # drop(lunarlight_http::Http::send(&replay, request));
//! assert!(replay.finish().is_err(), "the test has not asked for its notes");
//! # Ok::<(), lunarlight_cassette::ReadError>(())
//! ```
//!
//! # What is here, and what is not
//!
//! - [`Recorder`], an `Http` around another that keeps what it sends, and
//!   [`Scrub`], which says what is kept of it and what is replaced, with [`Ids`]
//!   for the ids that change with every recording.
//! - [`Cassette`], which is read from a file's text within [`Limits`] and
//!   written to it.
//! - [`Replay`], an `Http` that answers from a cassette, and [`Matching`], which
//!   says which requests are the same.
//! - No files. A component reads none, so the text comes from the caller and
//!   goes back to it.
//!
//! # The format
//!
//! `schemas/cassette.schema.json` describes it, for a reader in any language.
//! This reads and writes version 1, [`VERSION`], and refuses a file of any
//! other: a reader that guesses may replay it wrongly. Version 1 gains only
//! optional fields, which a reader passes over, so every reader of it reads
//! every file of it. Anything else is version 2. The PHP and TypeScript readers
//! answer the vectors in `vectors/cassette/` as this crate does.
//!
//! # The leak gate
//!
//! Scrubbing looks for what it knows, and what it does not know stays. So a
//! recording is not handed over while the gate finds in it a secret that was
//! sent, one the caller named, or a credential in a header or beside the name
//! of one. The gate is `lunarlight_redact::Gate`, which shares no code with
//! what removes credentials, and reads a text as JSON, URLs, XML, Base64 and
//! hexadecimal write one. A secret that
//! nobody named, in a place nothing tells of, is found by neither: read a new
//! recording before it is committed.
//!
//! With the `problem` feature, which is off by default, a [`ReadError`] and a
//! [`Refused`] each explain themselves as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod body;
mod cassette;
mod credentials;
mod ids;
mod json;
mod leak;
mod limits;
mod marker;
mod matching;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod recorder;
mod replay;
mod scrub;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod write;

pub use body::{Body, OmittedKind};
pub use cassette::{Answered, Asked, Cassette, Exchange};
pub use ids::Ids;
pub use leak::Leaks;
pub use limits::Limits;
pub use matching::Matching;
pub use read::ReadError;
pub use recorder::Recorder;
pub use replay::{Replay, Strayed};
pub use scrub::{Refused, Scrub};

/// The version of the format this writes, and the only one it reads.
pub const VERSION: u32 = 1;
