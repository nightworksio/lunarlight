//! Layer 2, engines: signatures that travel with a message, and what they
//! are made over.
//!
//! A signature is made over bytes that both sides build alike from the
//! message: a request's method, its target and some of its fields, or a
//! JSON document written one way. This crate builds those bytes and reads
//! the fields a signature travels in. It holds no key and runs no
//! signature algorithm: the caller signs and checks the bytes it is handed
//! with the library or port it chose.
//!
//! What is here:
//!
//! - [`multibase`]: bytes written as multibase base58btc, and public keys
//!   written as Multikeys, as Data Integrity proofs carry them.
//! - [`digest`]: a body's `Content-Digest` or `Repr-Digest` (RFC 9530),
//!   which a signature covers in place of the body.
//!
//! Every reader is bounded: a field is read only up to the bytes its caller
//! allows, and decoding that grows faster than the text is refused before
//! it starts.

#![forbid(unsafe_code)]

pub mod digest;
pub mod multibase;
