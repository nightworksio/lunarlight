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
//! - [`Revision`] is a revision of the protocol: `2026-07-28` and the three
//!   before it are spoken. The three hold a session, and
//!   [`Revision::negotiate`] is the one a client and this server settle on.
//! - [`Limits`] bound everything: a message's bytes and depth, the entries
//!   listed and the page they are listed by, the requests held unanswered,
//!   a batch, and the events a stream keeps.
//! - A [`Server`] is who the server is and what it offers: each [`Tool`]
//!   with the JSON Schema of its arguments and the [`Hints`] of what it does
//!   to the world, each [`Resource`] and [`Template`], and each [`Prompt`],
//!   held to the limits as it is given.
//! - A [`Session`] reads one message at a time, and each [`Step`] it gives
//!   is a reply to write, a question to the application, an [`Asked`] that
//!   is answered with an [`Outcome`] by its [`Ticket`], or a cancellation.
//!   It writes how far a request has come and that a [`List`] changed.
//! - An [`Exchange`] is one request of `2026-07-28`, which has no session:
//!   each request says its revision and is answered by itself, so any
//!   process of many may answer it. [`Session::on_lines`] answers them on a
//!   transport that has no headers.
//! - [`stdio`] frames one message a line, in and out, within the bound.
//! - [`http`] judges a request of the streamable HTTP transport by its
//!   method and its headers, draws a session's id, and numbers the events
//!   of a stream so a client that lost it is sent what it missed.
//! - With the `typed` feature, which is off by default, `typed` lists a tool
//!   by the types of its arguments and of what it gives, and reads and writes
//!   the two through serde.
//! - An [`Error`] names its [`Reason`] by the word every language uses, and
//!   holds nothing of a message. With the `problem` feature, which is off
//!   by default, it explains itself as a `lunarlight_problem::Problem`.
//!
//! # A session
//!
//! ```
//! use lunarlight_mcp::{
//!     Ask, Content, Info, Limits, Outcome, Server, Session, Step, Tool, ToolResult,
//! };
//!
//! let schema = r#"{"type":"object","required":["city"]}"#;
//! let server = Server::new(Info::new("weather", "1.0.0"), Limits::new())
//!     .tool(Tool::new("forecast", schema))?;
//! let mut session = Session::new();
//!
//! let hello = concat!(
//!     r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"#,
//!     r#""protocolVersion":"2025-06-18","capabilities":{},"#,
//!     r#""clientInfo":{"name":"host","version":"1"}}}"#,
//! );
//! let steps = session.receive(&server, hello);
//! let [Step::Reply(greeting)] = steps.as_slice() else {
//!     unreachable!()
//! };
//! assert!(greeting.contains(r#""protocolVersion":"2025-06-18""#));
//!
//! let call = concat!(
//!     r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"#,
//!     r#""name":"forecast","arguments":{"city":"Utrecht"}}}"#,
//! );
//! let steps = session.receive(&server, call);
//! let [Step::Ask(asked)] = steps.as_slice() else {
//!     unreachable!()
//! };
//! assert!(matches!(asked.ask(), Ask::Tool { name, .. } if name == "forecast"));
//!
//! let given = Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]));
//! let reply = session.answer(&server, asked.ticket(), &given)?;
//! assert_eq!(
//!     reply.as_deref(),
//!     Some(concat!(
//!         r#"{"jsonrpc":"2.0","result":{"content":"#,
//!         r#"[{"type":"text","text":"Rain."}]},"id":2}"#,
//!     ))
//! );
//! # Ok::<(), lunarlight_mcp::Error>(())
//! ```
//!
//! # What is left to the caller
//!
//! The application answers each question: it calls the tool, reads the
//! resource, fills the prompt. The host reads and writes: the lines of a
//! process's input and output, or the requests of a route. Sampling,
//! elicitation, roots, tasks, completion and authorization are not here.
//!
//! Nor is `subscriptions/listen`, so in `2026-07-28` a server says that no
//! list of its changes, and a client goes by how long it may keep one, as
//! [`Server::fresh_for`] says.
//!
//! # The revisions over each transport
//!
//! Every revision is spoken over both transports, and one server serves
//! clients of all of them.
//!
//! | Transport | `2026-07-28` | `2025-11-25`, `2025-06-18`, `2025-03-26` |
//! |---|---|---|
//! | Standard input and output | [`Session::on_lines`], with no `initialize` | [`Session::on_lines`], once `initialize` was answered |
//! | Streamable HTTP | an [`Exchange`] for each post | a [`Session`], which [`http`] names by its id |
//!
//! A client that asks `initialize` for an older revision, such as
//! `2024-11-05`, is answered with `2025-11-25`, which it takes or leaves. A
//! request that states in its `_meta` a revision that is not answered that
//! way is refused with −32022 and those that are spoken.

#![forbid(unsafe_code)]
// A session counts tickets, entries and events, and an overflow there
// panics in a debug build and wraps in a release one. Each sum is checked
// or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod content;
mod error;
pub mod http;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
pub mod method;
#[cfg(feature = "problem")]
mod problem;
mod revision;
mod server;
mod session;
pub mod stdio;
#[cfg(test)]
mod tables;
#[cfg(feature = "typed")]
pub mod typed;
mod wire;

pub use content::{Content, Contents, Outcome, Prompted, ToolResult};
pub use error::{Error, Reason};
pub use limits::Limits;
pub use revision::Revision;
pub use server::{Argument, Hints, Info, Prompt, Resource, Server, Template, Tool};
pub use session::{Ask, Asked, Exchange, List, MOST_PLACES, Opened, Phase, Session, Step, Ticket};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// server is not built, an answer not taken or a request not let in into
/// its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
