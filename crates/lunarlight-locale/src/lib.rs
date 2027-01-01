//! Layer 1, values: language tags, and the best match between the languages
//! someone asked for and the ones there are.
//!
//! - [`Tag`] reads a language tag as RFC 5646 (BCP 47) defines it.
//!   [`Tag::canonical`] gives the one form of the tags that mean the same,
//!   and [`Tag::validate`] asks the IANA registry whether its subtags exist.
//! - [`lookup`] chooses one tag for a list of [`Range`]s, and [`filter`] all
//!   that match (RFC 4647). [`fallbacks`] is where to look for a text that
//!   may not be translated, and [`shortened`] what a lookup tries for one
//!   range, a subtag shorter each time.
//! - [`AcceptLanguage`] reads the header, which a stranger wrote.
//! - [`Tag::maximize`] adds the script and region a tag leaves out, as
//!   CLDR finds them likely, and [`Tag::minimize`] takes away what it would
//!   add.
//! - [`Spelling`] reads a language as another system writes it, such as
//!   `pt_BR` in a POSIX locale or `pt-rBR` in an Android resource, and
//!   writes a tag back the same way, or says that it cannot.
//!   [`Spelling::read_any`] reads a name in whichever of them wrote it, and
//!   says which.
//! - [`Tag::english_name`] and [`Tag::own_name`] are what CLDR calls a
//!   language in English and in that language, and [`Tag::named`] the
//!   language a name is of, matched without case or accents.
//! - [`Tag::direction`] is which way a language is written, from its
//!   script, and [`is_iso_639_1`] whether a code is one of ISO 639-1's.
//! - [`Tag::addressing`] is the words a language addresses its reader with,
//!   formally and informally, as German `Sie` and `du`: or that it has one
//!   way only, as English has, or that nothing is known of it.
//!   [`AddressWords::marks`] finds those words in a text, each with its
//!   place and whether it may mean something else. What they add up to is
//!   the caller's to say.
//!
//! The data is the IANA registry, and CLDR's likely subtags, scripts,
//! aliases and names of languages, each in its own file, so that what is not
//! used is not carried. The words of address are closed classes of eleven
//! grammars, a file of their own. What a word is made of, and the small letter
//! of a capital, are `lunarlight-unicode`'s to say.
//!
//! With the `problem` feature, which is off by default, a [`TagError`]
//! explains itself as a `lunarlight_problem::Problem`. With the `serde`
//! feature, off by default too, a [`Tag`] is written and read through serde
//! as its text, a map's key among them.
//!
//! The PHP extension and the TypeScript package answer the same cases,
//! in `vectors/locale/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod accept;
mod address;
mod alias;
mod bitmap;
mod canonical;
mod cldr;
mod direction;
mod error;
mod fallback;
mod likely;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod names;
#[cfg(feature = "problem")]
mod problem;
mod range;
mod registry;
#[cfg(feature = "serde")]
mod serial;
mod spelling;
mod tag;
mod validate;

pub use accept::AcceptLanguage;
pub use address::{Address, AddressMark, AddressWord, AddressWords, Addressing};
pub use error::TagError;
pub use fallback::{fallbacks, shortened};
pub use range::{Range, filter, lookup};
pub use registry::is_iso_639_1;
pub use spelling::Spelling;
pub use tag::Tag;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// Which way a text is read, `lunarlight-unicode`'s, which [`Tag::direction`]
/// answers for a language.
pub use lunarlight_unicode::Direction;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused tag into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tables;
