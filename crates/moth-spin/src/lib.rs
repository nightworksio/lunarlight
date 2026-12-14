//! Moth on Spin: requests through `spin-sdk`'s wasi-http, egress through
//! `egress-spin`, the store in `store-spin`, Spin's SQLite, and its cron
//! trigger, by which a scheduled job polls a table where a queue would be.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. Its row in the architecture table lists `http` and `spin-sdk`, and
//! it is built for `wasm32-wasip2`, where a Spin component runs. Spin's
//! values are not `Send`, so it wraps them as `egress-spin` does. It names
//! `moth`, the feature crates whose ports it gives, and the kit's adapters
//! for its host.
//!
//! The crate is empty: it is TODO's P10.6.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
