//! Layer 0, base: a domain name in any script, as IDNA reads it.
//!
//! A name a person types in their own script reaches DNS written in
//! ASCII, each label that holds more than ASCII written in Punycode after
//! `xn--`. Two standards say which names may be written so and how. A
//! reader that checks a name against one and a client that sends it by the
//! other disagree on what the name is, so both are written here once, over
//! one set of Unicode's tables:
//!
//! - IDNA2008 (RFC 5890 to 5893), which says what a registered name holds:
//!   [`u_label`], a label in any script as RFC 5891 takes one; [`a_label`],
//!   the U-label an `xn--` label writes; and [`bidi_domain`], the Bidi rule
//!   a name with a label written right to left holds each label to.
//! - UTS #46, which says how a name a person typed is read: [`to_ascii`]
//!   and [`to_unicode`] map it, fold its case and width, normalise it and
//!   check each label by the [`Options`] a caller asks, as a browser reads
//!   a URL's host.
//! - [`host`], a host name as DNS writes it in ASCII, RFC 1123's grammar
//!   with the root's dot or a wildcard where a caller's standard takes
//!   one: the one check of a host's name every component holds a name to.
//!   Its answers are in `vectors/idna/host/`, for every implementation of
//!   the grammar that reads them.
//! - [`punycode`], RFC 3492's encoding, and [`nfc`], Normalization Form C,
//!   which both read.
//!
//! Every property is read at Unicode 17.0.0, from the tables of
//! `lunarlight-unicode`, which are written from the Unicode Character
//! Database and UTS #46's mapping table of that version.
//!
//! Every sum is checked, and a label is held to [`MOST_LABEL_CHARACTERS`]
//! before a rule that reads the whole label for each of its characters
//! reads it.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

pub mod host;
mod label;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod normal;
pub mod punycode;
#[cfg(test)]
mod tables;
mod uts46;

pub use label::{ACE, a_label, bidi_domain, u_label};
pub use normal::{is_nfc, nfc};
pub use uts46::{Error, MOST_LABEL_CHARACTERS, Options, to_ascii, to_unicode};

/// The version of Unicode every table is read at.
pub use lunarlight_unicode::UNICODE;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a host name was refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
