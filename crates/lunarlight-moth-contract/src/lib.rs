//! Moth's contract: each route's request and response types read as a
//! contract in the JSON Schema subset `schema` reads, written as an `OpenAPI`
//! 3.1 document, held by a diff against the contract last released that
//! fails a change that would break a client, and written as a client in
//! Rust, TypeScript, PHP and Python through `codegen`'s emitters.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime. Its row in the architecture table
//! lists no outside crate.
//!
//! The crate is empty: it is TODO's P10.24.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
