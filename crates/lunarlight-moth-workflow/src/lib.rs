//! Moth's workflows: an application's workflows, kept for its host, or run
//! over a store from a scheduled job.
//!
//! The workflows themselves are a component, `lunarlight-workflow`, which a
//! program takes with no crate of Moth: a workflow and its body, its steps
//! and how often each is tried, the port an instance is started through,
//! and the engine that runs each over a store's lease. An application names
//! it for each of those, and this crate for their place in it.
//!
//! What is here:
//!
//! - [`AppWorkflows`], through which an application keeps its workflows for
//!   a host with workflows of its own, `app.keep_workflows(workflows)`, or
//!   runs them over an engine from the job [`JOB`],
//!   `app.run_workflows(workflows, engine, schedule)`, and through which its
//!   host reads them, `app.workflows()`.
//! - [`KeptWorkflows`], the part of an application they are, which a host with
//!   workflows of its own names among what it runs.
//!
//! # Hosts
//!
//! Cloudflare's Workflows run them on Workers, through
//! `lunarlight-moth-workers`. A host with a store and scheduled jobs, and
//! no workflows of its own, runs them over the engine: natively, on Spin
//! and on AWS Lambda. A host without scheduled jobs, Fastly Compute, has no
//! runner, and runs no workflow.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. This one names Moth's core, whose application it keeps its
//! workflows in, the engine, and the ports an engine is made of. Its row
//! in the architecture table lists no outside crate.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error of the engine explains itself as a `lunarlight_problem::Problem`
//! under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;

pub use app::{AppWorkflows, JOB, KeptWorkflows};
