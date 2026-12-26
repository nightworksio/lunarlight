//! Moth's workflows: work in steps that survives a restart, each step's
//! value recorded before the next step runs, and a run after a restart
//! going on at the first step that was not.
//!
//! Work that takes longer than a request, waits between its parts, or must
//! not be lost half way is a workflow: an order charged, then its goods
//! reserved, then its receipt sent an hour later.
//!
//! Each part is a step, and what a step answered is kept, so that a process
//! that stops after the charge does not charge again when the work goes on.
//!
//! Each host has its own way to run such work, or none, and an application
//! names none of that: it declares a workflow once, starts an instance of
//! it with an input of its own type, and the host runs it.
//!
//! What is here:
//!
//! - [`WorkflowName`] and [`InstanceId`], each held to what every host
//!   takes, with [`Misnamed`].
//! - [`Flow`], a workflow by its name and the type of its input, which an
//!   instance is started through; [`Instances`], the port each host
//!   starts one through and says where one stands, with [`DynInstances`],
//!   [`Started`], [`Status`] and [`InstanceError`].
//! - [`Workflow`], a flow and its [`Body`], which any async closure of the
//!   [`Steps`] and the input is, and [`Running`], the run it makes; and
//!   [`Workflows`], each workflow of an application by its name, for a host
//!   that runs an instance, with [`Doubled`].
//! - [`Steps`], through which a body does its work: a step that is
//!   [`run`](Steps::run), tried as [`Tries`] says, each try handed its
//!   [`Attempt`] and failing as [`Failure`], Moth's core's, says, and a
//!   [`sleep`](Steps::sleep). Where a run cannot go on it [`Stop`]s, as
//!   [`StopKind`] says.
//! - [`Journal`], the port a host records the steps of a run in, with
//!   [`DynJournal`] and the [`Work`] of a try.
//! - [`Engine`], the workflows over a store's `Kv` for a host without
//!   workflows of its own, each instance held by the store's lease, with
//!   [`Came`] and [`Ran`]; and [`AppWorkflows`], through which a Moth
//!   application keeps its workflows for its host, or runs them over an
//!   engine from a scheduled job.
//!
//! # A step, a replay and a restart
//!
//! A body is an `async` closure of the steps and the input. Each step's
//! work runs once its step is asked for and has no record; what it answers
//! is written as the step's value, through `lunarlight-store`'s `Record`,
//! and recorded before the step answers it.
//!
//! A run after a restart calls the body again from its start: each step
//! recorded answers its value and does no work, and the first that was not
//! does its work.
//!
//! So a body does all it does through its steps, and asks for them in the
//! same order on every run.
//!
//! A step whose work fails in a way that may pass is tried again after
//! `lunarlight-backoff`'s doubling wait, spread at random, or after the
//! wait its failure names, by the rule Moth's core's
//! [`Failure::decide`](lunarlight_moth::Failure::decide) holds for a
//! queue's message as well.
//!
//! Each try is a step of its own, and so is each wait, so a restart between
//! two tries waits the rest of the wait and no more.
//!
//! A step that fails for good, after its last try, or naming a wait longer
//! than its [`Tries::longest_named`], fails its instance, which keeps why.
//!
//! A step's work is done at least once: a runner that stops after the work
//! and before its record leaves the work to be done again by the run that
//! goes on.
//!
//! So work that must not be done twice is keyed by its try's
//! [`Attempt::key`], as a request's `Idempotency-Key` or a row's key.
//!
//! The key carries the instance's start, a name the host gives each start
//! of an instance through [`Journal::start`], so that an instance forgotten
//! and started again under its id keys its work afresh, and a service does
//! not answer it with what an earlier start's work came to.
//!
//! # Hosts
//!
//! A host with workflows of its own gives its own [`Instances`] and records
//! each run's steps in its own [`Journal`]: Cloudflare's Workflows on
//! Workers, through `lunarlight-moth-workers`.
//!
//! The tries, the waits and what each try came to are this crate's on every
//! host, written into the host's steps, so that a workflow does the same
//! everywhere.
//!
//! A host with a store and scheduled jobs, and no workflows of its own,
//! runs them over [`Engine`]: natively, on Spin and on AWS Lambda, each
//! over the `Kv` its host gives, from a job [`AppWorkflows::run_workflows`]
//! adds.
//!
//! Each instance is run by one runner at a time, under its lease, so the
//! copies of an application that run the job together share the work
//! between them.
//!
//! A host without scheduled jobs, Fastly Compute, has no runner, and runs
//! no workflow.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. This one names Moth's core, whose application it keeps its
//! workflows in, and the components. Its row in the architecture table
//! lists no outside crate.
//!
//! With the `problem` feature, on by default as Moth's core has it, each
//! error explains itself as a `lunarlight_problem::Problem` under the
//! application's code, its own sentence the detail.
//!
//! An input and a step's value are the application's, and may hold a
//! person's address or a credential. So nothing here prints one: the
//! `Debug` of a workflow, its steps and the engine shows their names, and
//! a reason a step or a body gives has every credential in it withheld
//! before it is kept.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
mod engine;
mod instances;
mod journal;
mod name;
#[cfg(feature = "problem")]
mod problem;
mod steps;
mod stop;
mod tries;
mod workflow;

pub use app::{AppWorkflows, JOB, KeptWorkflows};
pub use engine::{Came, Engine, LIFETIME, MOST_LAPSES, Ran};
pub use instances::{DynInstances, InstanceError, InstanceErrorKind, Instances, Started, Status};
pub use journal::{DynJournal, Journal, Work};
pub use lunarlight_moth::Failure;
pub use lunarlight_store::{Record, Unfit};
pub use name::{
    InstanceId, MOST_ID_BYTES, MOST_NAME_BYTES, MOST_STEP_BYTES, Misnamed, MisnamedKind,
    WorkflowName,
};
pub use steps::{Attempt, Steps};
pub use stop::{Stop, StopKind};
pub use tries::Tries;
pub use workflow::{Body, Doubled, Flow, Running, Workflow, Workflows};
