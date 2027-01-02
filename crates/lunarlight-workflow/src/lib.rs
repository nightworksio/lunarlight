//! Layer 3, edges: work in steps that survives a restart, each step's value
//! recorded before the next step runs, and a run after a restart going on
//! at the first step that was not.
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
//!   takes, with [`WorkflowNameError`].
//! - [`Flow`], a workflow by its name and the type of its input, which an
//!   instance is started through; [`Instances`], the port each host
//!   starts one through and says where one stands, with [`DynInstances`],
//!   [`Started`], [`Status`] and [`InstanceError`].
//! - [`Workflow`], a flow and its [`Body`], which any async closure of the
//!   [`Steps`] and the input is, and [`Running`], the run it makes; and
//!   [`Workflows`], each workflow of an application by its name, for a host
//!   that runs an instance, with [`DoubledWorkflow`], and how long it waits for
//!   another version, a [`Backoff`].
//! - [`Steps`], through which a body does its work: a step that is
//!   [`run`](Steps::run), tried as [`Tries`] says, each try handed its
//!   [`Attempt`] and failing as [`WorkError`], `pace`'s, says, and a
//!   [`sleep`](Steps::sleep). Where a run cannot go on it [`StopError`]s, as
//!   [`StopKind`] says.
//! - [`Journal`], the port a host records the steps of a run in, with
//!   [`DynJournal`] and the [`Work`] of a try.
//! - [`Engine`], the workflows over a store's `Kv` for a host without
//!   workflows of its own, each instance held by the store's lease, with
//!   [`Came`] and [`Ran`]: a pass runs each instance that is due, from
//!   whatever wakes the program, a timer or a scheduled job.
//!
//! ```
//! use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
//! use lunarlight_workflow::{
//!     Attempt, Engine, WorkError, Flow, InstanceId, LIFETIME, STANDARD_TRIES, Started, Status, Steps,
//!     StopError, Workflow, WorkflowName, Workflows,
//! };
//!
//! let orders: Flow<String> = Flow::new(WorkflowName::new("orders")?);
//! let body = |steps: Steps, order: String| async move {
//!     let charge = move |_: Attempt| {
//!         let order = order.clone();
//!         async move { Ok::<String, WorkError>(format!("charged {order}")) }
//!     };
//!     steps.run("charge", STANDARD_TRIES, charge).await?;
//!     Ok::<(), StopError>(())
//! };
//! let workflows = Workflows::new().with(Workflow::new(orders.clone(), body))?;
//! let (kv, clock, random) = (FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1));
//! let engine = Engine::new(kv, clock, random, "one", LIFETIME)?;
//!
//! let id = InstanceId::new("o-1")?;
//! let started = answered(orders.start(&engine, &id, &"milk".to_owned()))??;
//! assert_eq!(started, Started::Created);
//! answered(engine.run_due(&workflows))??;
//! assert_eq!(answered(orders.status(&engine, &id))??, Some(Status::Done));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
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
//! Steps of several names may be asked for at once. Over a store a run ends
//! once every branch of the body sleeps or came to its end, and the next is due
//! at the earliest instant any of them waits for. A platform that waits itself
//! stops no branch.
//!
//! A step that fails for good is handed to the body once the work under way
//! beside it is recorded, so a charge that was made has its record. The body may
//! take a step for the failure, a refund say. No sleep is waited for: a body that
//! returns lets go of the branches it was handed no stop of.
//!
//! A step that sleeps or cannot be read answers a [`StopError`], and no step begins
//! after. An instance ends, by a value or a failure, only in a run in which the
//! body was handed none. So a charge that waits is not refunded, and a refund
//! that is to be tried again is made before the instance fails.
//!
//! So a body does all it does through its steps, and asks for them in the
//! same order on every run.
//!
//! A step whose work fails in a way that may pass is tried again after
//! `lunarlight-backoff`'s doubling wait, spread at random, or after the
//! wait its failure names, by the rule `pace`'s
//! [`Tries::decide`](lunarlight_pace::Tries::decide) holds for a queue's
//! message as well.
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
//! # Two versions of an application
//!
//! An instance outlives the version of the application that started it, so its
//! input and its steps' values are read by later code. While a version is
//! rolled out, copies of both run, and one of the version before may be handed
//! an instance the new one started, or went on with.
//!
//! A run that cannot read an input or a step's value, or has no workflow of the
//! instance's name, leaves the instance open and comes back to it for as long
//! as it takes: a minute after, then two, and so on up to six hours, as
//! [`Workflows::unread`] says. It never fails the instance, since a version that
//! reads it may be live already.
//!
//! A sentence says at each pass which instance waits, for what, and on which
//! pass. An instance no version is ever to go on with is ended by one that
//! reads it, or has its workflow, and whose body answers [`StopError::failed`].
//!
//! The passes are counted from the first again once a version read the
//! instance: [`Engine`] keeps them in the instance's record, and another host
//! as its [`Journal::unread`] says.
//!
//! What was recorded stays as it is: a step that charged is not asked to charge
//! again, and a try that was not recorded is made again on the key it had.
//!
//! [`Engine::run_due`] runs the instances of the workflows it is given alone:
//! one of another name waits until a version that has it runs, however long.
//! [`Engine::run_due_saying`] tells once an hour how many are due so, of which
//! workflows, and which it was given: one taken out too early shows by nothing
//! else, and one of another application over the same store is no fault.
//!
//! No run is told that a body changed. A record of a step the body does not
//! ask for is passed over, so an older copy may end an instance without the
//! steps a newer one adds. A step asked for by another name, or at another
//! turn, has no record, and does its work again, under another key.
//!
//! The engine says so where an instance came to its end beside such records:
//! [`Engine::run_due_saying`] names their steps, and [`Engine::unasked`]
//! answers them after. It fails nothing. A platform's own workflows do not
//! tell a run what they recorded, so nothing says it there. So:
//!
//! - An input and a step's value are read as every version whose instances are
//!   still open wrote them. What is new in one is read by every copy first, in
//!   one deployment, and written by the next.
//! - A workflow is added in one deployment, and started by the next.
//! - A step keeps its name and its place among those of its name, and its
//!   value its meaning, while an instance that recorded it is open. A body that
//!   changes more than that is a workflow of another name, beside the one
//!   whose instances come to their end.
//!
//! # Hosts
//!
//! A host with workflows of its own gives its own [`Instances`] and records
//! each run's steps in its own [`Journal`], as Cloudflare's Workflows do on
//! Workers.
//!
//! The tries, the waits and what each try came to are this crate's on every
//! host, written into the host's steps, so that a workflow does the same
//! everywhere.
//!
//! A host with a store and scheduled jobs, and no workflows of its own,
//! runs them over [`Engine`]: natively, on Spin and on AWS Lambda, each
//! over the `Kv` its host gives, from a job that calls
//! [`Engine::run_due`].
//!
//! One pass runs every instance that is due, unless [`Engine::most_runs`] says
//! how many of each workflow at most: for a host that ends a run after a
//! while. Those left are due still, and the next pass runs them.
//!
//! Each instance is run by one runner at a time, under its lease, so the
//! copies of an application that run the job together share the work
//! between them.
//!
//! A run reads what the steps before it recorded, so the store is one that is
//! [`Current`](lunarlight_store::Current): over one that answers what was there before the last write, a
//! step that was done would be done again. A Fastly KV store is none, and does
//! not compile here.
//!
//! [`Engine`] keeps an instance's input and why it failed in one value of its
//! store. It refuses an input that leaves less than 512 bytes of the store's
//! largest value, as [`InstanceErrorKind::Unfit`], and cuts the reason to what is
//! left, of the 2048 characters a [`StopError`] keeps.
//!
//! An instance started before with less room keeps why it failed, and its input
//! is let go of where the two do not fit: no run reads the input of one that
//! failed.
//!
//! A step's value larger than the store holds, or that the store refuses, fails
//! its instance, with a reason that says so: the step's work is done, and is
//! not done again. So it is where the store names no largest value, as Spin's
//! and Fastly's.
//!
//! Where the store refuses the short record of that failure too, the instance
//! fails in the same run. The work is done again only where the body goes on
//! from that failure and sleeps, or the store keeps no end of the instance.
//!
//! The engine keeps every key below `lunarlight-workflow`, and reads no
//! other. Instances kept below another first part are brought there before
//! a program runs, or it takes none of them up. Where the store is a table
//! of a database, as `store`'s `SqlKv` keeps one, with `<first>` that part
//! and `<store>` the store's name:
//!
//! ```text
//! UPDATE lunarlight_kv
//!     SET name = 'lunarlight-workflow~' || substr(name, length('<first>~') + 1)
//!     WHERE store = '<store>'
//!     AND substr(name, 1, length('<first>~')) = '<first>~';
//! ```
//!
//! A host without scheduled jobs, Fastly Compute, has no runner, and runs
//! no workflow.
//!
//! With the `problem` feature, which is off by default, each error explains
//! itself as a `lunarlight_problem::Problem` under the application's code,
//! its own sentence the detail.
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

mod engine;
mod instances;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod journal;
mod name;
#[cfg(feature = "problem")]
mod problem;
mod steps;
mod stop;
mod tries;
mod under_way;
mod workflow;

pub use engine::{Came, Engine, LIFETIME, MOST_LAPSES, Ran};
pub use instances::{DynInstances, InstanceError, InstanceErrorKind, Instances, Started, Status};
pub use journal::{DynJournal, Journal, Work};
pub use name::{
    InstanceId, MOST_ID_BYTES, MOST_NAME_BYTES, MOST_STEP_BYTES, WorkflowName, WorkflowNameError,
};
pub use steps::{Attempt, Steps};
pub use stop::{MOST_REASON_CHARS, StopError, StopKind};
pub use tries::STANDARD_TRIES;
pub use workflow::{Body, DoubledWorkflow, Flow, Running, Workflow, Workflows};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_backoff::Backoff;
/// Why a workflow's name, an instance's id or a step's name was refused:
/// `lunarlight-named`'s, which every component holds a name it keeps to,
/// so a caller names it from the crate it configures.
pub use lunarlight_named::HeldKind;
/// How many times a step is tried and how far apart: `pace`'s, which a
/// queue's message is tried by too, so a caller names it from the crate it
/// configures. [`STANDARD_TRIES`] are a step's own.
pub use lunarlight_pace::Tries;
pub use lunarlight_pace::WorkError;
pub use lunarlight_store::{Record, Unfit};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a workflow is not set up, started or taken to its end into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
