//! A host of Moth for Azure Functions: the custom handler a Function app
//! starts, a native process the Functions host forwards to on the port
//! `FUNCTIONS_CUSTOMHANDLER_PORT` names.
//!
//! [`Azure`] serves the application there over `hyper` and `tokio`, as a
//! native process does. Each HTTP trigger is forwarded as its client sent
//! it, where `host.json` sets `enableForwardingHttpRequest`. A timer's
//! trigger fires the application's job of the function's name, and a
//! queue's trigger hands its message to the consumer of the queue of the
//! function's name.
//!
//! An invocation is a `POST` to the path of the function's name, as
//! `/nightly`.
//!
//! A client's request is forwarded under the route prefix, `/api` unless
//! `host.json` says otherwise, and nothing else tells it from an invocation. So
//! an application with a job or a queue is not served where the prefix is
//! empty, or is the name of one of them: anyone could start it.
//!
//! The handler reads the prefix where the Functions host does, the app's
//! setting `AzureFunctionsJobHost__extensions__http__routePrefix` and then
//! `host.json`, and where it can read neither it does not serve either, unless
//! [`Azure::route_prefix`] names the prefix.
//!
//! # What is here
//!
//! - [`Azure`], the handler, and [`handler_address`], where it listens, as
//!   the setting [`PORT`] says.
//! - [`PrefixError`], why an application whose jobs a client could start is not
//!   served.
//! - With the `problem` feature, which is off by default, a `PrefixError`
//!   explains itself as a `lunarlight_problem::Problem`.
//! - [`MESSAGE`] and [`ASIDE`], the names of the bindings a queue's
//!   function hands its message through and sets one aside through.
//! - [`DUE_BEFORE`] and [`DUE_AFTER`], how far from its invocation the
//!   instant a timer's job was due at is looked for.
//!
//! # A job an answer wakes
//!
//! A [`Wake`](lunarlight_moth::Wake) an answer carries, or a job answers, is
//! kept in the handler's memory, and its job is run in the process at its
//! instant, as a native process with no database runs one. The platform ends
//! the process as it likes: one whose instant has not come by then is not run,
//! and is named in the notes where the process is told to stop.
//!
//! A job that must run at an instant is a timer's function. Work left through a
//! `Leave` wakes one alike.
//!
//! # Its deployment
//!
//! `deploy/` lays out a Function app of an application that answers under
//! `/api`, runs the job `nightly` at three each morning and consumes the
//! queue `errands`. Its `host.json` forwards each client's request, and
//! each function's `function.json` is in a directory of the function's
//! name. The handler is built as `handler` beside them.
//!
//! A job of a moment, `App::schedule_at`, has a timer's function too, whose
//! schedule says how often the job is looked at, `0 * * * * *` for each minute:
//! it runs at the first look at or after its moment.
//!
//! A queue's message is tried as often as its consumer tries it, by
//! `maxDequeueCount`. One set aside is sent through the output [`ASIDE`]
//! to `<queue>-poison`, where the Functions host also puts one it gave up
//! on.
//!
//! # Its place
//!
//! It is a host, on Moth's host line, built over `lunarlight-moth-hyper`,
//! which every native host shares: its row in the architecture table lists
//! `http`, `jiff` and `tokio`. It names `moth`, `moth-hyper`, `moth-queue`,
//! whose consumers it takes out of the application, and `queue`, whose
//! letters it sets aside. It names no other host.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod azure;
mod invocations;
mod prefix;
#[cfg(feature = "problem")]
mod problem;

pub use azure::{Azure, PORT, handler_address};
pub use invocations::{ASIDE, DUE_AFTER, DUE_BEFORE, MESSAGE};
pub use prefix::PrefixError;
