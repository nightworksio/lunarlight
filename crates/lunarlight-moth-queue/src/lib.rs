//! Moth's queues: the consumers of an application's queues, added to it and
//! kept for its host.
//!
//! The queue itself is a component, `lunarlight-queue`, which a program
//! takes with no crate of Moth: a message, a consumer and its handler, how
//! often a message is tried and why one is set aside, the port a host sends
//! through, the marks that have a message done once, and a queue in a
//! table. An application names it for each of those, and this crate for
//! joining it.
//!
//! What is here:
//!
//! - [`AppQueues`], through which an application adds a consumer for each
//!   of its queues, `app.queue(consumer)`, each queue's name taken once,
//!   and through which its host reads them, `app.queues()`, to hand each
//!   delivery to.
//!   `app.receivers(receivers)` adds one for each receiver of an event.
//!   `app.over_lasting(&queue)` refuses to start over a queue that ends with
//!   its process, for a host whose events may each reach another.
//! - [`Consumers`], the part of an application they are, which a host that
//!   delivers messages names among what it runs.
//! - [`SetAside`], where the application keeps the messages set aside, given
//!   with `app.keep_letters(letters)`, which the `letters` commands of
//!   `moth-cli` read.
//!
//! # Hosts
//!
//! A host gives the queue it has: Workers Queues on Cloudflare Workers, SQS
//! on AWS Lambda, and a table in the SQL store natively and on Spin. Where it
//! has none it polls one the application keeps itself, a `Backlog`. It
//! reads an application's consumers once, as it sets up, and does with each
//! delivery what its consumer's verdict says.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. This one names Moth's core, whose application it adds its
//! queues to, and the engine. Its row in the architecture table lists no
//! outside crate.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error of the engine explains itself as a `lunarlight_problem::Problem`
//! under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;

pub use app::{AppQueues, Consumers, SetAside};
