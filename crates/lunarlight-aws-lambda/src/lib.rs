//! Layer 2, engines, backend: a function run under AWS Lambda's runtime API,
//! each HTTP request it is handed read as `aws`'s payload 2.0.
//!
//! A function on a custom runtime, or on an OS-only one such as
//! `provided.al2023`, is a program that asks Lambda for its next
//! invocation, answers it, and asks again, over a small HTTP API on the
//! machine it runs on: the runtime API
//! (<https://docs.aws.amazon.com/lambda/latest/dg/runtimes-api.html>, API
//! version `2018-06-01`).
//!
//! Every request of that conversation, and how each answer is read, is here
//! as values that do no I/O, so it is the same on any client and is tested
//! without one. A loop of a few lines sends them through whatever
//! [`Http`](lunarlight_http::Http) the program hands over.
//!
//! What is here:
//!
//! - [`Runtime`], where the runtime API is, read from
//!   `AWS_LAMBDA_RUNTIME_API` as Lambda sets it, and the requests made of
//!   it: the next invocation, an answer, a failure, and a failure to start.
//!   [`Runtime::invoked`] reads what the runtime API answered into the
//!   [`Next`] thing to do, and [`Given::of`] what it said to an answer.
//! - [`Invocation`], the event and its [`Context`]: the request's id, its
//!   deadline, the function's ARN and the trace header.
//! - [`Function`], what a function does with each invocation, and
//!   [`Served`], a function that reads each HTTP request with
//!   `lunarlight_aws::lambda` and writes the [`Serve`]r's response back as
//!   payload 2.0, cookies included, handing any other event to a function
//!   of its own.
//! - [`run`], the loop, [`step`], one turn of it, and [`unstarted`], which
//!   tells Lambda that the function could not start.
//!
//! ```
//! use std::collections::BTreeMap;
//!
//! use lunarlight_aws::lambda::RequestPayload;
//! use lunarlight_aws_lambda::{Context, RunError, Runtime, RuntimeError, Serve, Served, run};
//! use lunarlight_http::{Headers, Http, Response};
//!
//! struct Hello;
//!
//! impl Serve for Hello {
//!     async fn serve(&self, request: RequestPayload, _: Context) -> Response {
//!         Response::new(200, Headers::new(), format!("hello from {}", request.path()))
//!     }
//! }
//!
//! /// The program's whole work, given its environment and a client: it
//! /// returns only when Lambda cannot be reached, after which the process
//! /// ends and Lambda starts another.
//! async fn function(
//!     vars: &BTreeMap<String, String>,
//!     http: &impl Http,
//! ) -> Result<RunError, RuntimeError> {
//!     let runtime = Runtime::from_vars(|name| vars.get(name).cloned())?;
//!     Ok(run(&runtime, http, &Served::new(Hello)).await)
//! }
//! ```
//!
//! With the `problem` feature, which is off by default, the errors explain
//! themselves as a `lunarlight_problem::Problem`.
//!
//! # The client
//!
//! The program hands over the client, and with it the policy it keeps: the
//! runtime API is plain HTTP on a loopback address, so a client held to an
//! egress policy has to allow internal addresses.
//!
//! Lambda asks a runtime to set no timeout on the request for the next
//! invocation, which waits until there is one, and a client's timeout counts
//! on while Lambda holds the function frozen between invocations. So a wait
//! that timed out is asked again, and only a runtime API that cannot be
//! reached, or that answers with an error of its own, ends the loop.
//!
//! # What is not here
//!
//! A response streamed back as it is written, and the extensions API: an
//! answer is sent whole. The trace header is handed to the function in its
//! context, and is not set as `_X_AMZN_TRACE_ID`: a component never writes
//! the process's environment, so a program that has the X-Ray SDK read it
//! there sets it itself.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod failure;
mod function;
mod invocation;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod run;
mod runtime;

pub use error::{RunError, RuntimeError};
pub use failure::Failure;
pub use function::{DynFunction, DynServe, Function, Serve, Served, Unhandled};
pub use invocation::{Context, Invocation, RequestId};
pub use run::{run, step, unstarted};
pub use runtime::{Given, MOST_EVENT_BYTES, Next, RUNTIME_API, Runtime, VERSION};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// runtime stopped, or could not read an invocation, into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
