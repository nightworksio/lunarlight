//! Layer 2, engines: requests to machine translation services, DeepL,
//! Google's Cloud Translation, Azure's Translator and LibreTranslate, with
//! the parts of a text kept as they are, each service's limits refused by
//! name and split into batches, DeepL's glossaries managed, and each
//! answer read as its translations or a refusal of a known kind.
//!
//! Nothing here sends a request. A [`Call`] is the request a service's API
//! reads and the reading of what it answers, so the same code runs on any
//! client, in any runtime and against a recording.
//!
//! `lunarlight-http`'s [`run`](lunarlight_http::run) sends it through an
//! [`Http`](lunarlight_http::Http), and a caller that sends in its own way
//! takes its [`request`](Call::request) and hands the answer to
//! [`read`](Call::read).
//!
//! ```
//! use lunarlight_locale::Tag;
//! use lunarlight_secret::Secret;
//! use lunarlight_translate::{Api, Text, Translate};
//!
//! let translate = Translate::new("nl".parse::<Tag>()?)?
//!     .from("en".parse::<Tag>()?)?
//!     .text("Good morning")
//!     .text(Text::new().keep("{count}").translate(" new messages"));
//! let api = Api::azure().key(Secret::new("test-key".to_owned()))?.region("westeurope")?;
//! for batch in api.batches(&translate)? {
//!     let call = api.call(&batch)?;
//!     assert!(call.request().url.expose().as_str().ends_with("&from=en&textType=html"));
//!     // `lunarlight_http::run(call, &client).await?` sends it and reads the answer.
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`Api`], a [`Service`]'s API at its base, with the key or the token
//!   its requests carry, each service's own way, as a
//!   [`Secret`](lunarlight_secret::Secret); the [`Bounds`] one request is
//!   held to; and the [`Limits`] its answers are read within.
//! - [`Translate`], what a service is asked: the [`Text`]s, each in
//!   [`Piece`]s to translate and to keep, the language to translate them
//!   to and the one they are in, a [`Formality`], a glossary and a
//!   context. A language is a [`Tag`](lunarlight_locale::Tag), written as
//!   each service names it, a deprecated one by its successor.
//! - [`Translated`], a [`Translation`] of each text, with the language the
//!   service detected and the characters it billed; a translation whose
//!   kept parts could not be read back is [`MarkupError`], on its own.
//! - [`Api::batches`], texts too many for one request split into as few as
//!   hold them, in order.
//! - DeepL's glossaries: a [`Glossary`] of [`Dictionary`]s created, the
//!   glossaries listed, and one deleted, each a [`Manage`] answered with
//!   what DeepL holds, a [`GlossaryInfo`].
//! - [`Error`], whose [`Kind`] tells a refused key, a rate limit, a spent
//!   quota, a service that cannot answer now, a language it does not
//!   translate, more texts or longer ones than it takes, and a failure on
//!   its side apart, with the wait the service asked for as its
//!   [`retry_after`](Error::retry_after) and what it said as its
//!   [`said`](Error::said).
//!
//! What stays with the caller: which service to ask, retries and their
//! waits, caching, which parts of a text to keep, checking that a
//! translation holds the placeholders its source does, and getting and
//! renewing Google's OAuth token and Google's glossaries.
//!
//! An answer is read within bounds: its bytes, how deep its JSON nests,
//! and how much of what was said an error quotes, which is withheld as
//! another system's words are, since a service may repeat a text.
//!
//! A translation's kept parts are read back in time linear in its length,
//! whatever a service wrote: a tag is one of this crate's within
//! [`MOST_TAG`] bytes, and each end tag is looked for once.
//!
//! With the `problem` feature, which is off by default, an [`Error`] and a
//! [`MarkupError`] translation each explain themselves as a
//! `lunarlight_problem::Problem`.
//!
//! The answers are shared with any other implementation in
//! `vectors/translate/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod api;
mod call;
mod error;
mod glossary;
mod language;
mod markup;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod refusal;
#[cfg(test)]
mod tables;
mod text;
mod wire;

pub use api::{
    ANSWER_BYTES, AZURE_API, AZURE_VERSION, Api, Bounds, DEEPL_API, DEEPL_FREE_API,
    DEEPL_FREE_SUFFIX, DEPTH, EXCERPT, GOOGLE_API, GOOGLE_BASIC_API, Limits, MOST_AZURE_CHARACTERS,
    MOST_AZURE_TEXTS, MOST_DEEPL_BYTES, MOST_DEPTH_SET, MOST_GOOGLE_BASIC_BYTES,
    MOST_GOOGLE_BASIC_TEXTS, MOST_GOOGLE_CHARACTERS, MOST_GOOGLE_TEXTS, MOST_NAME, Service,
};
pub use call::{Call, Translated, Translation};
pub use error::{Error, Kind};
pub use glossary::{
    Dictionary, DictionaryInfo, Glossary, GlossaryInfo, MOST_GLOSSARY, MOST_TERM, Manage, Managed,
};
pub use language::{BRAZILIAN_PORTUGUESE, LATIN_AMERICAN_SPANISH, US_ENGLISH};
pub use markup::{MOST_TAG, MarkupError};
pub use text::{Formality, Piece, Text, Translate};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_http::{Flow, Step};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// translation service was not asked, or its answer is no translation, into its
/// reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
