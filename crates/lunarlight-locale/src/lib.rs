//! Layer 1, values: language tags, and the best match between the languages
//! someone asked for and the ones there are.
//!
//! - [`Tag`] reads a language tag as RFC 5646 (BCP 47) defines it.
//!   [`Tag::canonical`] gives the one form of the tags that mean the same,
//!   and [`Tag::validate`] asks the IANA registry whether its subtags exist.
//! - [`lookup`] chooses one tag for a list of [`Range`]s, and [`filter`] all
//!   that match (RFC 4647). [`fallbacks`] is where to look for a text that
//!   may not be translated.
//! - [`AcceptLanguage`] reads the header, which a stranger wrote.
//!
//! The registry is the only data here. What needs more, such as that Taiwan
//! writes Chinese in the traditional script, is not known.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/locale/`.

#![forbid(unsafe_code)]

mod accept;
mod canonical;
mod error;
mod fallback;
mod range;
mod registry;
mod tag;
mod validate;

pub use accept::AcceptLanguage;
pub use error::TagError;
pub use fallback::fallbacks;
pub use range::{Range, filter, lookup};
pub use tag::Tag;
