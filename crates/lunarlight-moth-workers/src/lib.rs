//! Moth on Cloudflare Workers: requests through `worker`, egress through
//! `egress-workers`, the store in `store-d1` or `store-durable-object`, cron
//! triggers, Workers Queues, and connections held in a Durable Object.
//!
//! A host crate turns its own request into an `http` crate `Request`, and a
//! `Response` back into its own, and gives the application what its host
//! has. Its row in the architecture table lists `http` and `worker`, and it
//! is built for `wasm32-unknown-unknown`, where a Worker runs. A Worker's
//! values are not `Send`, so it wraps them as `egress-workers` does. It
//! names `moth`, the feature crates whose ports it gives, and the kit's
//! adapters for its host.
//!
//! The crate is empty: it is TODO's P10.5.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
