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
//! - [`Calendar::occurrences`] expands each event's recurrence within a
//!   [`Window`] into [`Occurrence`]s, its [`Rule`]s, [`Rdate`]s, `EXDATE`s
//!   and overrides applied, within a bound of work an [`Expansion`] says it
//!   met; [`Calendar::with_time_zones`] and [`time_zone`] write a
//!   `VTIMEZONE` from the zone database.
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
//! # Recurrence
//!
//! An event's `RRULE`s, `RDATE`s, `EXDATE`s and `RECURRENCE-ID` are read
//! into its parts, and refused where they cannot be read, as RFC 5545
//! writes them: every part of a rule, `SECONDLY` to `YEARLY`, `BYSETPOS`
//! and `WKST` among them, with the combinations it forbids refused; and a
//! time of another kind than the start, a day on an event of times or a
//! time on an event of days, refused, as either would be a guess.
//!
//! A recurrence is worked out on the wall clock of its start, so a meeting
//! at nine stays at nine when the clocks change. A time the clocks skip is
//! read with the offset from before the gap, so it moves on by the gap's
//! length, and a time they repeat is the first, as RFC 5545 asks; the start
//! is the first time whether its rule names it or not, and counts toward
//! its `COUNT`. A time named twice is one time. An override, an event with
//! the `UID` and a `RECURRENCE-ID`, replaces the time it names, and with
//! `RANGE=THISANDFUTURE` moves every later one by as much as it moves its
//! own. An occurrence is in a window where it starts before the window
//! ends and ends after it starts, or takes no time at its start or after.
//!
//! The work is bounded whatever a file says. A rule is walked from the
//! period of its start where it has a `COUNT`, and else from just before
//! the window; it names at most 10,000 times, and examines at most a
//! 400-year cycle of the calendar's days, so a rule of the 30th of
//! February ends rather than spins. An expansion answers at most
//! [`MOST_OCCURRENCES`]. A bound met cuts the answer short rather than
//! failing it, and [`Expansion::cut_short`] says so.
//!
//! # Zones
//!
//! A `TZID` names the calendar's own `VTIMEZONE` where it defines the
//! name, as it says what the writer's clocks did, and else the zone the
//! caller's lookup answers for it, from the database it has; a name neither
//! knows is refused with the line that names it. A day and a time in no
//! zone are read in the window's zone, UTC unless the caller names one.
//! The writer writes a `VTIMEZONE` from the database for the years its
//! events' times span, each change of offset as the instant it happened at
//! rather than a rule guessed from them.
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
mod days;
mod error;
mod event;
mod expand;
mod limits;
mod line;
#[cfg(feature = "problem")]
mod problem;
mod read;
mod rule;
#[cfg(test)]
mod tables;
mod text;
mod tree;
mod value;
mod vtimezone;
mod walk;
mod write;
mod zone;

pub use calendar::Calendar;
pub use error::{Error, Kind};
pub use event::{Event, Range, Rdate, Status, Transparency};
pub use expand::{Expansion, MOST_OCCURRENCES, Occurrence, Window};
pub use limits::Limits;
pub use line::{MOST_LINE_OCTETS, fold};
pub use rule::{ByDay, Frequency, Rule};
pub use text::{escaped, unescaped};
pub use tree::{Component, Param, Property};
pub use value::{Duration, Period, When};
pub use vtimezone::time_zone;
