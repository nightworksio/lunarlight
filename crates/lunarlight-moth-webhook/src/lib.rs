//! Moth's outgoing webhooks: an application's, handed to the handlers that
//! write them and sent from a scheduled job.
//!
//! The webhooks themselves are a component, `lunarlight-webhook-sender`,
//! which a program takes with no crate of Moth: how each is signed, where
//! it may be sent, how often it is tried, when a subscriber is switched off
//! and what is written down. An application names it for each of those, and
//! this crate for joining it.
//!
//! What is here:
//!
//! - [`AppWebhooks`], through which an application runs its webhooks,
//!   `app.run_webhooks(webhooks, schedule)`: their tables are made as it
//!   starts, and what is due is sent from the job [`JOB`].
//! - [`Sending`], the webhooks as a handler takes them, to write one with the
//!   data it tells of. It says what it needs in its wiring: an application
//!   that has a handler write webhooks and runs none does not start.
//!
//! A webhook that comes in is another matter, and is the core's:
//! `app.webhook`.
//!
//! # Hosts
//!
//! A host with a SQL database and scheduled jobs runs them: natively, on
//! Cloudflare Workers over D1, on Spin and on AWS Lambda. Fastly Compute has
//! neither, and refuses to start an application that has the job.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. This one names Moth's core, the engine, and the ports the engine
//! is made of. Its row in the architecture table lists `http` alone.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error of the engine explains itself as a `lunarlight_problem::Problem`
//! under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;

pub use app::{AppWebhooks, JOB, Sending};
