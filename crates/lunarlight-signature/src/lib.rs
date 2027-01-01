//! Layer 2, engines: signatures that travel with a message, and what they
//! are made over.
//!
//! A signature is made over bytes that both sides build alike from the
//! message: a request's method, its target and some of its fields, or a
//! JSON document written one way. This crate builds those bytes and reads
//! the fields a signature travels in. It holds no key and runs no
//! signature algorithm: the caller signs and checks the bytes it is handed
//! through the ports of `lunarlight-crypto`, with the library it chose.
//!
//! What is here:
//!
//! - [`multibase`]: bytes written as multibase base58btc, and public keys
//!   written as Multikeys, as Data Integrity proofs carry them.
//! - [`digest`]: a body's `Content-Digest` or `Repr-Digest` (RFC 9530),
//!   which a signature covers in place of the body.
//! - [`message`]: HTTP message signatures (RFC 9421): the signature base
//!   of a request or a response, the `Signature-Input` and `Signature`
//!   fields, and what a receiver demands of a signature: what it covers,
//!   when it was made and until when it holds.
//! - [`cavage`]: the HTTP signatures of the draft RFC 9421 came of, which
//!   many servers still send and expect: its `Signature` header, its
//!   signing string and the `Digest` header that goes with it.
//! - [`proof`]: Data Integrity proofs by `eddsa-jcs-2022`: a JSON document
//!   that carries its signature, made over its canonical form.
//!
//! A receiver checks that a signature or a proof meets what it demands, which
//! answers a `Met`, and verifies that alone. A signature that does not hold is
//! the error `forged`, never an answer left unread.
//!
//! Every reader is bounded: a field is read only up to the bytes its caller
//! allows, and decoding that grows faster than the text is refused before
//! it starts.
//!
//! With the `problem` feature, which is off by default, every error here
//! explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod cavage;
pub mod digest;
pub mod message;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod multibase;
#[cfg(feature = "problem")]
mod problem;
pub mod proof;
#[cfg(test)]
mod testing;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a signature, a digest or a proof is refused into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
