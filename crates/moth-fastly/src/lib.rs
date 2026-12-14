//! Moth on Fastly Compute: requests through `fastly`, and the store in
//! `store-fastly-kv`.
//!
//! Fastly Compute has no SQL database, no queue and no scheduled job, so an
//! application that asks for one fails to build here, by a port this host
//! does not give, and not at its first message. A host crate turns its own
//! request into an `http` crate `Request`, and a `Response` back into its
//! own. Its row in the architecture table lists `fastly` and `http`, and it
//! is built for `wasm32-wasip1`, where a Compute service runs. It names
//! `moth`, the feature crates whose ports it gives, and the kit's adapters
//! for its host.
//!
//! The crate is empty: it is TODO's P10.7.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
