//! Moth on AWS Lambda: requests through `lambda_runtime`, the store in
//! `store-dynamodb`, a queue in SQS, and scheduled jobs started by
//! EventBridge rules.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. Its row in the architecture table lists `http`, `lambda_runtime` and
//! `tokio`, which `lambda_runtime` runs a function on. It names `moth`, the
//! feature crates whose ports it gives, and the kit's adapters for its host.
//!
//! The crate is empty: it is TODO's P10.8.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
