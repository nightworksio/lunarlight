//! Layer 0, base: CBOR (RFC 8949) read within bounds, in its one
//! deterministic form, and nothing else.
//!
//! A passkey's public key, an authenticator's attestation and the
//! extensions it answers with are CBOR. Each is read from bytes an
//! attacker chose, so a reader that takes more than one spelling of a
//! value lets two readers see two values in the same bytes, and a reader
//! that trusts a length allocates what the bytes only claim.
//!
//! So the bytes are read in RFC 8949's deterministic form (§4.2.1), which
//! is CTAP2's canonical form for the integer and text keys every COSE key
//! and attestation has (Web Authentication says a reader should refuse any
//! other), and every length is held to what is left before anything is
//! taken:
//!
//! - every head is written in its shortest form, and every length is
//!   given before its item: an indefinite length is refused;
//! - the keys of a map are in order, each written after the one before
//!   it as their encoded bytes compare, so no key is written twice. This
//!   is RFC 8949's bytewise order: CTAP2 puts a shorter key first, which
//!   agrees for integer and text keys and differs only for an array or a
//!   map as a key;
//! - text is UTF-8;
//! - no tag, no floating-point number and no simple value but `false`,
//!   `true` and `null` is read, since none of what is read with this has
//!   one.
//!
//! [`Document::read`] reads one item and nothing after it, and
//! [`Document::read_prefix`] one item at the start of bytes that go on,
//! as a credential's public key is followed by the authenticator's
//! extensions.
//!
//! The reader never recurses: it walks the bytes once with a stack of its
//! own, as deep as [`Limits`] lets it go, and no string is copied: an
//! [`Item`] borrows its bytes and its text from the input. [`Item::raw`]
//! gives the bytes an item is written in, which a caller keeps as they were
//! handed over.
//!
//! An [`Error`] says why and at which byte, and holds nothing of the
//! bytes, so it may be shown wherever they may not.
//!
//! The answers are in `vectors/cbor/`, for every implementation that reads
//! them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod document;
mod error;
mod head;
mod item;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod limits;

pub use document::Document;
pub use error::{Error, Reason};
pub use item::{Entries, Integer, Item, Items, Value};
pub use limits::Limits;

#[cfg(test)]
mod tables;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why bytes
/// are not read as CBOR into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
