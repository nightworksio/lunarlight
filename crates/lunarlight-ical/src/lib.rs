//! Layer 2, engines: iCalendar (RFC 5545) files read within bounds and
//! written so that nothing in a value can start a property of its own.
//!
//! A calendar file is a feed one application exports and another reads:
//! a booking site's nights, a `CalDAV` server's week, an invitation sent by
//! mail. It is lines of `NAME;PARAM=VALUE:VALUE`, folded at 75 octets,
//! grouped between `BEGIN:` and `END:` into components. Every writer that
//! puts a person's words into one by hand gets two things wrong sooner or
//! later: a line break in a title starts a property of the title's choosing,
//! and a fold in the middle of a character leaves a reader half a letter.
//! Both are answered here once, and so is reading such a file from a
//! stranger without letting it grow past what the caller allows.
//!
//! - [`Calendar::read`] and [`Calendar::read_all`] read the bytes of one
//!   calendar or of a stream of several into [`Component`]s of
//!   [`Property`]s, within [`Limits`] that bound the file, a line once
//!   unfolded, the components, the properties, the parameters of one
//!   property, and how deep components nest.
//! - [`Calendar::events`] reads each `VEVENT` into an [`Event`], its times
//!   as [`When`]s and its length as a [`Duration`].
//! - [`Calendar::new`], [`Component`], [`Property`] and [`Event`] build a
//!   calendar, and [`Calendar::write`] writes it: each line folded by
//!   [`fold`], each text escaped by [`escaped`], ended with `\r\n`.
//!
//! # Reading
//!
//! A line ends at `\r\n`, `\n` or a lone `\r`, as files written on every
//! system end them, and a line that starts with a space or a tab continues
//! the one before it. Lines are joined before they are read as UTF-8,
//! because some writers fold in the middle of a character, and the halves
//! read as one again once joined. A byte order mark at the start is passed
//! over, and so is a line with nothing on it.
//!
//! A line is read as RFC 5545 writes it, and one that is not is refused: a
//! name of letters, digits and `-`, parameters each with one or more
//! values, a value quoted where it holds `;`, `:` or `,`, and no control
//! character but the tab. A parameter's value is read with RFC 6868's
//! `^n`, `^'` and `^^`. Names are read in any case and held in upper case.
//! `BEGIN` and `END` nest, the outermost of each component being a
//! `VCALENDAR`; a component left open, an `END` that closes another, and a
//! property outside every component are each refused, with the line.
//!
//! The times an event is placed by, `DTSTART`, `DTEND` and `DURATION`, are
//! refused where they cannot be read, as an event placed at a guessed time
//! is a wrong answer about when someone is busy. Every other property of an
//! event that cannot be read as its type is kept as it was written,
//! beside those the event does not type, so nothing a file says is lost.
//!
//! # Writing
//!
//! A text is escaped as RFC 5545 asks: `\` as `\\`, `;` as `\;`, `,` as
//! `\,`, and each line break, `\r\n`, `\r` or `\n`, as `\n`. Every other
//! control character but the tab is left out, as RFC 5545 allows none. A
//! parameter's value is written with RFC 6868's `^n`, `^'` and `^^`, and
//! quoted where it holds `;`, `:` or `,`. A value that is written as it is
//! given, such as a URL, and holds a control character, and a name that is
//! not letters, digits and `-`, are refused, so no value written here ever
//! ends its line early. A line is folded at 75 octets of UTF-8, never
//! inside a character, each further piece starting with a space.
//!
//! A moment is written in UTC with `Z`, a day as `VALUE=DATE`, a wall-clock
//! time in a zone with its `TZID`, and one in no zone as it is.
//!
//! # Credentials
//!
//! A calendar holds whatever its author wrote: a meeting's link with its
//! password, a phone number, a private note. The `Debug` of a
//! [`Calendar`], a [`Component`], a [`Property`] and an [`Event`] says what
//! they are named and how many things they hold, never what a value says,
//! and an [`Error`] holds a kind and a line.
//!
//! With the `problem` feature, which is off by default, an [`Error`]
//! explains itself as a `lunarlight_problem::Problem`. Vectors under
//! `vectors/ical/`.
//!
//! ```
//! use jiff::Timestamp;
//! use jiff::civil::date;
//! use lunarlight_ical::{Calendar, Event, Limits, When};
//!
//! let stamp: Timestamp = "2026-12-03T10:00:00Z".parse().unwrap();
//! let event = Event::new("a@example.com", stamp)
//!     .with_start(When::Date(date(2026, 12, 24)))
//!     .with_summary("Closed; back\non the 27th");
//! let written = Calendar::new("-//Example//Shop//EN")
//!     .with_event(&event)
//!     .unwrap()
//!     .write()
//!     .unwrap();
//! assert!(written.contains("\r\nSUMMARY:Closed\\; back\\non the 27th\r\n"));
//!
//! let read = Calendar::read(written.as_bytes(), Limits::new()).unwrap();
//! let events = read.events().unwrap();
//! assert_eq!(events[0].summary(), Some("Closed; back\non the 27th"));
//! assert_eq!(events[0].start(), Some(&When::Date(date(2026, 12, 24))));
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's file counts its bytes, lines, components and
// properties, and an overflow there panics in a debug build and wraps in a
// release one. Every count is of a text held in memory, so none reaches
// `usize::MAX`: each sum saturates or is checked, and says why.
#![deny(clippy::arithmetic_side_effects)]

mod calendar;
mod error;
mod event;
mod limits;
mod line;
#[cfg(feature = "problem")]
mod problem;
mod read;
#[cfg(test)]
mod tables;
mod text;
mod tree;
mod value;
mod write;

pub use calendar::Calendar;
pub use error::{Error, Kind};
pub use event::{Event, Status, Transparency};
pub use limits::Limits;
pub use line::{MOST_LINE_OCTETS, fold};
pub use text::{escaped, unescaped};
pub use tree::{Component, Param, Property};
pub use value::{Duration, When};
