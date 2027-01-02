//! Moth on AWS Lambda: an application's routes answered for a function URL
//! or an API Gateway HTTP API, its store in `DynamoDB`, its queues in SQS,
//! its files in S3, and its scheduled jobs started by `EventBridge` rules.
//!
//! A function on an OS-only runtime, such as `provided.al2023`, is a
//! program that asks Lambda's runtime API for each invocation and answers
//! it. `lunarlight-aws-lambda` holds that conversation as values over any
//! `Http`, and reads and writes an HTTP request of payload 2.0 through
//! `lunarlight-aws`; this crate hands it a Moth application, and gives the
//! application what Lambda has.
//!
//! What is here:
//!
//! - [`Lambda`], an application and what it does with each event. An HTTP
//!   request is turned into an `http` crate `Request` and answered by
//!   `App::answer`, through [`Answering`], and its response written back
//!   as payload 2.0, each `Set-Cookie` in `cookies`. A batch of SQS's
//!   messages goes to its [`Deliveries`], and a rule's scheduled event
//!   fires the application's job of the rule's name with `App::fire`,
//!   through [`Events`]; [`RuleError`] says why a job cannot be started by
//!   a rule.
//! - [`Host`], what Lambda gives an application: the function's region and
//!   its role's credentials as Lambda sets them, and the ports made of
//!   them, a store in a `DynamoDB` table through `store-dynamodb`,
//!   [`Sqs`], the `Sender` of `queue` over SQS, and the files port
//!   in an S3 bucket through `files-s3`.
//! - [`Deliveries`], each consumer of an application by its queue, and the
//!   SQS its messages come from: each message of a batch handed to its
//!   consumer, and settled in SQS as its verdict says.
//! - [`serve`], the program's whole work: the application built, started,
//!   and run until Lambda's runtime API is gone, on one thread of a
//!   runtime of tokio's; and [`ServeError`], why it ended.
//! - With the `problem` feature, which is off by default, `ServeError`, `RuleError`,
//!   `Unnamable` and `NotALambda` explain themselves as a
//!   `lunarlight_problem::Problem`.
//!
//! ```no_run
//! use std::process::ExitCode;
//!
//! use lunarlight_egress::Policy;
//! use lunarlight_moth::App;
//! use lunarlight_moth_lambda::{Lambda, serve};
//!
//! async fn hello() -> &'static str {
//!     "hello"
//! }
//!
//! fn main() -> ExitCode {
//!     let ended = serve(|name| std::env::var(name).ok(), Policy::STANDARD, |host| async move {
//!         let app = App::new(()).log(host.log()).get("/hello", hello)?;
//!         Ok::<_, Box<dyn std::error::Error>>(Lambda::new(app)?.rules("notes-")?)
//!     });
//!     eprintln!("{ended}");
//!     ExitCode::FAILURE
//! }
//! ```
//!
//! # Its log
//!
//! The application's lines are written where it names a sink with
//! `App::log`. `Host::log` is one that writes JSON lines to the standard
//! error, whose `level` and `timestamp` Lambda reads where the function's
//! log format is JSON.
//!
//! # Queues on SQS
//!
//! A Moth queue is the SQS queue of its name, after a prefix where
//! [`Sqs`] is given one, with `.fifo` after it where it is a FIFO queue,
//! and the function is the target of an event source mapping of each. A
//! message is sent as the event `queue` writes, under its id, and its
//! try is SQS's `ApproximateReceiveCount`. What its consumer answers
//! is done in SQS:
//!
//! - a message whose work was done is let go of, and Lambda deletes it;
//! - one tried again is kept out of sight for its wait with
//!   `ChangeMessageVisibility`, eleven hours and three quarters at most,
//!   which SQS takes however long the run has taken, and named as a batch
//!   item failure, so Lambda leaves it in the queue;
//! - one set aside is sent to its queue's dead-letter queue, as
//!   `queue`'s dead letter writes it, its own event with the reason
//!   among its extensions, and then deleted. A redrive of that queue
//!   sends it back as the message it was.
//!
//! The event source mapping lists `ReportBatchItemFailures` among its
//! response types, without which Lambda deletes every message of a batch
//! whose function answered. A queue's redrive policy, which moves a
//! message to the dead-letter queue after so many receipts, stands behind
//! a function that stops half way, so its count is above the queue's
//! tries: Moth sets aside the message of a try after the last itself.
//!
//! A FIFO queue is taken for its deduplication: each message is sent with
//! its id as its deduplication id, and as its group, since Moth's queues
//! keep no order and one message that waits holds no other back. SQS keeps
//! one of two messages sent under one id for five minutes, so a function
//! that must not do one twice after that hands its deliveries through
//! `queue`'s `Once`, over the store.
//!
//! # Scheduled jobs
//!
//! An application declares its jobs with `App::schedule`, and the core
//! keeps no clock: on Lambda, a job is started by the `EventBridge` rule of
//! its name, after a prefix where [`Lambda::rules`] gives one, or by the
//! schedule of that name in `EventBridge` Scheduler, in any of its groups.
//!
//! A schedule sends the event that fires a job where its target names no
//! input. One that names an input sends that in its place.
//!
//! The rule's schedule is written from the job's when it is deployed, its
//! target is the function, and its event is the one `EventBridge` sends for
//! a schedule; [`Lambda::rule_names`] names each rule.
//!
//! The job is fired for the instant the event says the rule fired at, and a
//! job that fails fails its invocation, which Lambda tries again as it does
//! any it was not waited for.
//!
//! A job of a moment, `App::schedule_at`, has a rule of its name too, which
//! fires as often as the job is to be looked at: each event asks its moment,
//! and runs the job for it where it has come by the instant the rule fired
//! at, and does nothing otherwise.
//!
//! # An event of its own
//!
//! An event that is none of these goes to the function [`Lambda::otherwise`] names,
//! which answers it as `aws-lambda`'s [`Function`](lunarlight_aws_lambda::Function) does:
//! work the function hands itself by an invocation nobody waits for, say. The
//! work the application does after its answers is done after that one too, and
//! `otherwise` leaves some through a `Leave` that `App::leaving` handed the
//! application. Without one, such an event fails as `Runtime.UnhandledEvent`.
//!
//! # The runtime
//!
//! A host crate is where a runtime lives.
//!
//! Lambda hands a function's process one invocation at a time, so [`serve`]
//! runs on one thread of a runtime of tokio's, which drives the requests of
//! `egress-reqwest`'s clients: one for the runtime API, which allows the
//! internal address it is at and which no URL of the application's is sent
//! through, and one for the application, held to the policy it gives.
//!
//! Everything else is the kit's and runs without one, so each part is
//! tested by stepping the runtime through answers a test scripted.
//!
//! The work a handler leaves through a `Leave` runs once its answer is
//! written, before the next invocation is asked for, cut at its deadline
//! by tokio's timer. The function waits for each piece, so no stop leaves
//! one undone.
//!
//! A handler that panics is answered `500` by the application, and the
//! process goes on to its next invocation. What the panic said is written
//! to the function's log through the application's redactor, unless it is
//! `App::keeping_panic_hook`. A panic of a job or of a message's consumer
//! ends the process, as does any in a build with `panic = "abort"`: Lambda
//! fails that invocation and starts the function again for the next.
//!
//! # What is not here
//!
//! A job an answer or a job wakes, a [`Wake`](lunarlight_moth::Wake): Lambda
//! freezes the function once an invocation is answered, so it waits for no
//! instant, and the job is not run for it. The application logs a warning that
//! names the job, which runs by its `EventBridge` rule alone.
//! One that work left through a `Leave` wakes is logged alike.
//!
//! A body read, or an answer written, piece by piece: Lambda hands an
//! invocation over whole and answers it whole, so an application with a
//! route that takes a `BodyStream` or an `AnswerStream` does not start.
//!
//! Nor is a connection held. So [`Lambda::new`] takes an `App<C>`,
//! which holds none, and an application with a route of `App::events` or
//! `App::socket`, an `App<C, Held>`, fails to build for it, as it is
//! compiled, and not at its first request:
//!
//! ```compile_fail
//! use lunarlight_moth::{App, EventStream, Events};
//! use lunarlight_moth_lambda::Lambda;
//!
//! async fn feed(stream: EventStream) -> Events {
//!     stream.channel(4).1
//! }
//!
//! let app = App::new(()).events("/feed", feed).unwrap();
//! let function = Lambda::new(app);
//! ```
//!
//! An HTTP API's stage other than `$default`
//! is not taken off the path, as payload 2.0 does not say it apart from
//! the path, so an application served under a named stage routes its
//! name. A schedule of `EventBridge` Scheduler whose target is told what to
//! send sends no scheduled event, and fails as an event the function does not
//! take unless what it sends is written as one.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod deliveries;
mod event;
mod handed;
mod host;
mod lambda;
#[cfg(feature = "problem")]
mod problem;
mod serve;
mod sqs;

#[cfg(test)]
mod testing;

pub use deliveries::Deliveries;
pub use host::{Host, NotALambda};
pub use lambda::{Answering, Events, JOB_FAILED, Lambda, MOST_RULE_BYTES, RuleError, UNKNOWN_JOB};
pub use serve::{Client, LambdaHost, ServeError, UNSTARTED, serve};
pub use sqs::{DEAD_LETTERS, MOST_DELAY, MOST_HIDDEN, Sqs, Unnamable};
