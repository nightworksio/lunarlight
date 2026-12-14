//! Moth on a native process: requests served by `hyper` over `tokio`,
//! egress through `egress-tokio`, the store in `store-postgres` or
//! `store-sqlite`, a queue as a table in the SQL store, and a timer for
//! scheduled jobs.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. It is the one kind of Moth crate that names a runtime: its row in
//! the architecture table lists `http`, `hyper` and `tokio`. It names
//! `moth`, the feature crates whose ports it gives, and the kit's adapters
//! for its host.
//!
//! The crate is empty: it is TODO's P10.4.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
