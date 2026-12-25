//! Layer 2, engines: a Model Context Protocol server as a state machine
//! that does no I/O.
//!
//! A server of the protocol answers a client, most often a language model's
//! host, that lists its tools, its resources and its prompts and calls
//! them. The messages are JSON-RPC, and what is easy to get wrong is around
//! them: which revision the two settle on, what may be asked before a
//! session is initialised, which failure is the protocol's and which the
//! tool's own, and what a transport may carry.
//!
//! Here each is answered once, with the reading, the writing and the
//! application's own work left to the caller, so the same server runs over
//! a process's standard input, behind an HTTP route and in a test that
//! hands it messages.
//!
//! - [`Revision`] is a revision of the protocol, and
//!   [`Revision::negotiate`] the one a client and this server settle on:
//!   `2025-11-25` and the two before it are spoken.
//! - [`Limits`] bound everything: a message's bytes and depth, the entries
//!   listed and the page they are listed by, the requests held unanswered,
//!   a batch, and the events a stream keeps.
//! - An [`Error`] names its [`Reason`] by the word every language uses, and
//!   holds nothing of a message. With the `problem` feature, which is off
//!   by default, it explains itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// A session counts tickets, entries and events, and an overflow there
// panics in a debug build and wraps in a release one. Each sum is checked
// or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod content;
mod error;
pub mod http;
mod limits;
pub mod method;
#[cfg(feature = "problem")]
mod problem;
mod revision;
mod server;
mod session;
pub mod stdio;
#[cfg(test)]
mod tables;
mod wire;

pub use content::{Content, Contents, Outcome, Prompted, ToolResult};
pub use error::{Error, Reason};
pub use limits::Limits;
pub use revision::Revision;
pub use server::{Argument, Info, Prompt, Resource, Server, Template, Tool};
pub use session::{Ask, Asked, List, Phase, Session, Step, Ticket};
