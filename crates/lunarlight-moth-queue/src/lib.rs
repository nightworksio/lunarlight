//! Moth's queues: a queue's name, the type of its messages and a handler,
//! each message that fails tried again by `backoff`'s and `pace`'s rules,
//! and set aside after its last try.
//!
//! A host gives the queue it has: Workers Queues on Cloudflare Workers, SQS
//! on AWS Lambda, and a table in the SQL store natively and on Spin. A
//! feature crate is a part an application may leave out, so it names `moth`
//! and the components and no other feature crate, builds for both wasm32
//! targets, and reaches no runtime. Its row in the architecture table lists
//! no outside crate.
//!
//! The crate is empty: it is TODO's P10.11.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
