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
//!   says which requests are the same. [`Replay::finish`] fails where a
//!   request was one the cassette lacks or an exchange was not asked for;
//!   with [`Replay::strays_answered`], a request the cassette lacks is
//!   refused as always and passes at `finish`, for a test of what the code
//!   does with that refusal, while an exchange not asked for still fails it.
//! - No files. A component reads none, so the text comes from the caller and
//!   goes back to it.
//!
//! # The format
//!
//! `schemas/cassette.schema.json` describes it, for a reader in any language.
//! This reads and writes version 1, [`VERSION`], and refuses a file of any
//! other: a reader that guesses may replay it wrongly. Version 1 gains only
//! optional fields, which a reader passes over, so every reader of it reads
//! every file of it. Anything else is version 2. The TypeScript reader
//! answers the vectors in `vectors/cassette/` as this crate does.
//!
//! # A secret in a URL
//!
//! A URL is scrubbed as a header's value is, by `lunarlight-redact`, around
//! the markers a request already holds: a key in its query, a login before
//! its host, and a secret in its path, where a webhook's URL carries its
//! token.
//!
//! Slack's, Discord's and Telegram's are found by their shapes; a path of
//! the caller's own is named by the segment's prefix with
//! `lunarlight_redact::Shape::segment_after`, given to
//! [`Scrub::redacting`] beside the shapes that ship. What is taken reads
//! `[REDACTED]`, which a replay takes for any text, so the request with the
//! secret in it still finds its exchange.
//!
//! What is taken out of a request's URL is a known secret of the whole
//! recording: the answer may echo it, as a reset token in a hidden field, a
//! header may carry it where no rule looks, and an answer before it may have
//! handed the URL out, as a mail API's answer holds the reset link.
//!
//! It is taken out of every exchange's headers and bodies, escaped or not
//! and in each of redact's spellings, and the gate refuses the recording
//! while it still holds it in another way. A value shorter than [`SHORTEST_FROM_URL`]
//! characters is taken out of the URL alone, as one that short is a word or
//! a number of an answer as often as it is the secret.
//!
//! # The leak gate
//!
//! Scrubbing looks for what it knows, and what it does not know stays. So a
//! recording is not handed over while the gate finds in it a secret that was
//! sent, one the caller named, or a credential in a header or beside the name
//! of one.
//!
//! A header carries a credential where `lunarlight-http` withholds its value
//! by its name: `Authorization`, and `X-Csrf-Token` or `X-Hub-Signature` by
//! a word of it. [`Scrub::showing`] keeps one as it is, for a test that
//! checks a webhook's signature.
//!
//! The gate reads nothing compressed, so a body is left out whole where a
//! `Content-Encoding` says it is compressed, where its `Content-Type` names a
//! compressed container, or where it is no text and opens as gzip, zlib,
//! zip, zstd, xz, bzip2 or 7-Zip does.
//!
//! The gate is `lunarlight_redact::Gate`, which shares no code with what
//! removes credentials, and reads a text as JSON, URLs, XML, Base64,
//! hexadecimal, quoted-printable and UTF-16 write one. A secret that nobody
//! named, in a place nothing tells of, is found by neither: read a new
//! recording before it is committed.
//!
//! With the `problem` feature, which is off by default, a [`ReadError`] and a
//! [`ScrubError`] each explain themselves as a `lunarlight_problem::Problem`.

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
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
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
pub use leak::{Leaks, Part, Place, Side};
pub use limits::Limits;
pub use matching::Matching;
pub use read::{ReadError, Wanted};
pub use recorder::Recorder;
pub use replay::{Replay, ReplayError};
pub use scrub::{SHORTEST_FROM_URL, Scrub, ScrubError};

/// The version of the format this writes, and the only one it reads.
pub const VERSION: u32 = 1;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// cassette is not read, written or answered from into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
