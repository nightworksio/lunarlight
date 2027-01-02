//! Layer 1, values: Server-Sent Events as the HTML standard defines them
//! (WHATWG HTML, "Server-sent events"), read, written and resumed.
//!
//! An event stream looks simple, and every reader written by hand gets a
//! different corner of it wrong: a carriage return alone ends a line, and
//! one at the end of a chunk may be half of `\r\n`; a byte order mark opens
//! the stream and nothing else; the last event id outlives the event that
//! set it, and an id holding NUL is ignored; `retry` is digits or nothing;
//! a blank line with no data dispatches nothing. Each is answered here once.
//!
//! - [`Parser`] reads the bytes of one connection, fed in chunks however the
//!   transport cut them, and hands back each [`Event`] as a blank line
//!   completes it. Feeding any split of the same bytes gives the same events,
//!   the same [`Reconnect`] state and the same refusal.
//! - [`Frame`] writes an event. Data with line breaks in it is written as
//!   several `data` lines, which a reader joins again, and an id or a name
//!   that would end its line is refused: nothing a caller hands it can start
//!   a field of its own.
//! - [`Reconnect`] is what outlives a connection: the last event id, sent
//!   back as `Last-Event-ID` where http's rule of a header's value takes
//!   it, and the wait the server asked for with `retry`. A parser for the
//!   next connection starts from it.
//!
//! # Bounds
//!
//! A stream is written by someone else and may never end. A [`Parser`] holds
//! at most [`Limits`]: the bytes of one line, the bytes of one event's data,
//! and the bytes it holds at once. Past one, it refuses with an [`Error`]
//! and reads nothing more. Every bound is counted in the stream's own bytes,
//! at the place in the stream where it is passed, so where a chunk ends
//! changes nothing.
//!
//! A server asked to go on after the last event read may send the one that was
//! too long again, and every connection then ends at it. Where what others
//! write decides how long an event is, set the limits to what the server lets
//! one be, or begin after it where a connection ends at the same place twice.
//!
//! # Credentials
//!
//! An event carries whatever the server put in it, a token included. The
//! `Debug` of [`Event`], [`Frame`] and [`Parser`] says how long the data is
//! and never what it says.
//!
//! With the `problem` feature, which is off by default, [`Error`] explains
//! itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_sse::{Frame, Limits, Parser};
//!
//! let frame = Frame::message("first line\nsecond").id("7")?.name("note")?;
//! let written = frame.write();
//! assert_eq!(written, "id: 7\nevent: note\ndata: first line\ndata: second\n\n");
//!
//! let mut parser = Parser::new(Limits::default());
//! let mut events = Vec::new();
//! for chunk in written.as_bytes().chunks(5) {
//!     parser.feed(chunk, &mut events)?;
//! }
//! assert_eq!(events.len(), 1);
//! assert_eq!(events[0].name(), "note");
//! assert_eq!(events[0].data(), "first line\nsecond");
//! assert_eq!(parser.reconnect().last_event_id(), Some("7"));
//! # Ok::<(), lunarlight_sse::Error>(())
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's stream counts its bytes, and an overflow there
// panics in a debug build and wraps in a release one. Each sum is
// saturating, and says why it cannot pass what is held.
#![deny(clippy::arithmetic_side_effects)]

mod error;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod parse;
#[cfg(feature = "problem")]
mod problem;
mod reconnect;
#[cfg(test)]
mod tables;
mod write;

pub use error::Error;
pub use parse::{Event, Limits, Parser};
pub use reconnect::{MOST_RETRY, Reconnect};
pub use write::Frame;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// stream is not read on, or an event not written into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
