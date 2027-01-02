//! Layer 3, edges, runtime adapter: a server of the Model Context Protocol on a
//! program's standard input and output, over tokio.
//!
//! A client of the protocol, most often a language model's host, starts a
//! program and speaks with it a line at a time. `lunarlight-mcp` reads each
//! message and writes each answer. This crate does the rest: it reads and
//! writes the lines, runs what is asked for, several at once, and stops as a
//! program should. The application writes one function.
//!
//! ```no_run
//! use lunarlight_mcp::{Ask, Content, Info, Limits, Outcome, Server, Tool, ToolResult};
//! use lunarlight_mcp_tokio::{Caller, Serve};
//!
//! /// Answers each question: here there is one tool.
//! async fn answer(ask: Ask, caller: Caller) -> Outcome {
//!     let Ask::Tool { arguments, .. } = ask else {
//!         return Outcome::Failed;
//!     };
//!     caller.progress(1.0, Some(2.0), Some("Asking the station."));
//!     let said = if arguments.contains("Utrecht") { "Rain." } else { "Sun." };
//!     Outcome::Tool(ToolResult::new(vec![Content::text(said)]))
//! }
//!
//! #[tokio::main(flavor = "current_thread")]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let schema = r#"{"type":"object","required":["city"]}"#;
//!     let server = Server::new(Info::new("weather", "1.0.0"), Limits::new())
//!         .tool(Tool::new("forecast", schema).description("The weather in a city."))?;
//!     Serve::new(server).stdio(answer).await?;
//!     Ok(())
//! }
//! ```
//!
//! What is here:
//!
//! - [`Serve`] serves a `Server` to one client: [`stdio`](Serve::stdio) on
//!   the program's standard input and output until a signal says to stop, and
//!   [`over`](Serve::over) on any reader and writer until a future of the
//!   caller's is done, as a test does over a pair in memory.
//! - [`Caller`] is the client, from inside the work of a request: how far it
//!   has come, and that a list of the server's changed.
//! - [`Ended`] says why it stopped, [`ServeError`] why it could not go on, and
//!   a [`Note`] what went wrong with one request, for the program's log.
//! - With the `typed` feature, which is off by default, `Tools` takes each
//!   tool as a function of its own, whose arguments and answer are types of
//!   the application's. Its schema comes from the types, so none is written
//!   beside the code that reads the arguments.
//! - With the `problem` feature, which is off by default, a [`ServeError`]
//!   explains itself as a `lunarlight_problem::Problem`.
//!
//! # The revisions of the protocol
//!
//! `2026-07-28` and the three revisions before it are spoken, to one client
//! or to several behind one stream. A client of `2026-07-28` sends no
//! `initialize`: each of its requests states its revision and what the client
//! can do, and is answered by itself. `server/discover` tells it what is
//! spoken and offered.
//!
//! A client of `2025-11-25`, `2025-06-18` or `2025-03-26` begins with
//! `initialize` and is held in the revision it asked for. One that asks for
//! another, such as `2024-11-05`, is answered with `2025-11-25`, which it
//! takes or leaves. A request before `initialize` that states no revision is
//! refused, but for `ping`.
//!
//! # What runs at once
//!
//! Each question is a task of its own, as many at once as the server's
//! `Limits` let a session hold unanswered; one more is refused as the
//! protocol says. Lines are read while they run, so a cancellation arrives:
//! it drops the work it names where that next waits, and nothing is written
//! of it. Work that never waits, such as a long sum, cannot be dropped, and
//! belongs on a thread of its own.
//!
//! A thread of `std::thread` keeps no program from ending. A runtime waits for
//! those of `spawn_blocking` as it ends, however long they take and whatever
//! the grace.
//!
//! Work that panics is answered with a failure, and the rest goes on. A
//! program built with `panic = "abort"` has no such thing: there a panic ends
//! the whole program, as it does anywhere in it.
//!
//! # A client that does not read
//!
//! Answers are written whole, one at a time, in the order they are done. Where
//! 64 KiB of them wait for the client to read, no more lines are read and no
//! more answers are taken until it does, and progress is passed over. So a
//! client that stops reading costs that much, one answer more, a few dozen
//! notes of progress, and what the requests under way hold.
//!
//! Standard error is another matter. A note, a panic's message and what is
//! printed are written there as they come, so a client that has a pipe for it
//! and never reads it holds up the program once that is full, its end as well.
//!
//! # The end
//!
//! It ends where the input ends, a last line without a line end among what
//! was read; where it is told to stop, a line that was not begun left as it
//! is; and where the client closed the output. After the first two, what is
//! under way has a grace to finish and be written, and is then dropped.
//!
//! Each of the two has a grace of its own. [`Serve::end_grace`] is that of an
//! input that ended: its client asks no more, and may still wait for an
//! answer. [`Serve::stop_grace`] is that of a stop: whoever sent the signal
//! ends the program by force soon after. A stop is heard after the input
//! ended too, and then the grace that is over first counts.
//!
//! # Standard output
//!
//! Nothing but the protocol may reach the program's standard output, and one
//! `println!` left in a library breaks it. On Unix [`stdio`](Serve::stdio)
//! holds that: it takes the two streams for itself, and while it serves, what
//! the program or a program it starts prints goes to standard error, and
//! reading standard input finds its end. This is the whole process's, so
//! [`over`](Serve::over) never does it.
//!
//! On Windows it is not held, as the standard library has no safe call for it:
//! there a program has to print nothing by itself. `clippy`'s `print_stdout`
//! finds a `println!` of one's own, and none in a library.
//!
//! # Its place
//!
//! It is a host crate: it runs tasks and takes the process's streams, so no
//! core crate names it, and nothing of it is of use on a wasm32 target.
//! The streamable HTTP transport of the protocol, over which the same
//! revisions are spoken, is not here: that is a route of a web server.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod caller;
mod error;
mod note;
mod out;
#[cfg(feature = "problem")]
mod problem;
mod serve;
mod streams;
mod talk;
#[cfg(feature = "typed")]
mod tools;

pub use caller::Caller;
pub use error::ServeError;
pub use note::Note;
pub use serve::{Ended, Serve};
#[cfg(feature = "typed")]
pub use tools::{Call, Calling, Tools};
