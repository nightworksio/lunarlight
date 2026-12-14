//! Moth's tracing: a span for each request and job, sent over OTLP where the
//! host lets it, each attribute through `redact` first, so that no span
//! carries a credential.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime: a span leaves through the host's
//! egress. Its row in the architecture table lists no outside crate.
//!
//! The crate is empty: it is TODO's P10.22.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
