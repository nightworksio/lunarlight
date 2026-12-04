//! Layer 2, engines: removing credentials from text, JSON values and streams.
//!
//! When every project writes its own scrubber, the rules differ slightly and
//! a fix in one never reaches the others. This is the one engine, with three
//! kinds of rule that work together in a [`Redactor`]:
//!
//! - **by key** ([`Keys`]): a JSON value under `authorization` or
//!   `client_secret` goes whatever it looks like, because a header logged as
//!   a key and a value never has the word and the token in one string for a
//!   pattern to see;
//! - **by shape** ([`Shape`]): text that only a credential is written as, so
//!   a token nobody registered is still caught;
//! - **by value** ([`Builder::known`]): the exact secrets this process holds,
//!   which need no shape at all.
//!
//! It is tested in both directions, against what must be removed and against
//! ordinary lines that must be left alone, because a redactor that eats a
//! diagnosis is as broken as one that leaks.
//!
//! Three promises hold for every one of them:
//!
//! - **The rules read the text as it arrived.** What any rule matched is
//!   removed, and where matches overlap the whole of them becomes one marker.
//!   No rule's replacement hides the rest of a credential from another rule.
//! - **Redacting twice is redacting once.** A marker that is already in the
//!   text is a wall no rule reads into or across.
//! - **A [`Stream`] answers as [`Redactor::text`] does**, wherever its input
//!   was cut.
//!
//! What it does not do: read inside a JSON number, or look for a known value
//! in another encoding. A secret that is also written as Base64 or
//! percent-encoded is handed over in that spelling too.
//! `lunarlight_secret::withheld` is the other tool, for one line of a
//! service's own words, read for settings as prose writes them.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/redact/`.

#![forbid(unsafe_code)]

mod error;
mod keys;
mod redactor;
mod report;
mod rules;
mod shape;
mod stream;

#[cfg(test)]
mod testing;

pub use error::RuleError;
pub use keys::Keys;
pub use redactor::{Builder, Redactor};
pub use report::Report;
pub use shape::Shape;
pub use stream::Stream;
