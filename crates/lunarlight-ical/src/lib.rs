//! Layer 2, engines: iCalendar (RFC 5545) files read within bounds and
//! written so that nothing in a value can start a property of its own.
//!
//! A calendar file is a feed one application exports and another reads:
//! a booking site's nights, a `CalDAV` server's week, an invitation sent by
//! mail. It is lines of `NAME;PARAM=VALUE:VALUE`, folded at 75 octets,
//! grouped between `BEGIN:` and `END:` into components.
//!
//! Every writer that puts a person's words into one by hand gets two things
//! wrong sooner or later: a line break in a title starts a property of the
//! title's choosing, and a fold in the middle of a character leaves a reader
//! half a letter. Both are answered here once, and so is reading such a file
//! from a stranger without letting it grow past what the caller allows.
//!
//! - [`Calendar::read`] and [`Calendar::read_all`] read the bytes of one
//!   calendar or of a stream of several into [`Component`]s of
//!   [`Property`]s, within [`Limits`] that bound the file, a line once
//!   unfolded, the components, the properties, the parameters of one
//!   property, and how deep components nest.
//! - [`Calendar::events`] reads each `VEVENT` into an [`Event`], its times
//!   as [`When`]s, its length as a [`Duration`] and its alarms as
//!   [`Alarm`]s; [`Calendar::free_busy`] reads each `VFREEBUSY` into a
//!   [`FreeBusy`].
//! - [`Calendar::new`], [`Component`], [`Property`], [`Event`] and
//!   [`FreeBusy`] build a calendar, and [`Calendar::write`] writes it: each
//!   line folded by [`fold`], each text escaped by [`escaped`], ended with
//!   `\r\n`.
//! - [`Calendar::occurrences`] expands each event's recurrence within a
//!   [`Window`] into [`Occurrence`]s, its [`Rule`]s, [`Rdate`]s, `EXDATE`s
//!   and overrides applied, within a bound of work an [`Expansion`] says it
//!   met; [`Calendar::with_time_zones`] and [`time_zone`] write a
//!   `VTIMEZONE` from the zone database.
//! - [`Calendar::alarms`] lists the instants its events' alarms fire at
//!   within a [`Window`], as [`Firing`]s, and [`Calendar::busy`] the
//!   stretches its events take, as [`BusyPeriod`]s, each within a bound of
//!   work it says it met.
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
//!
//! `BEGIN` and `END` nest, the outermost of each component being a
//! `VCALENDAR`. A component left open, an `END` that closes another, and a
//! property outside every component are each refused, with the line.
//!
//! A refusal of what was read is at a [`Place`]: the first byte of the
//! content line it is about, counted from the start of the file, a byte
//! order mark among them, and the line that content line starts on.
//!
//! The times an event is placed by, `DTSTART`, `DTEND` and `DURATION`, are
//! refused where they cannot be read, as an event placed at a guessed time
//! is a wrong answer about when someone is busy. Every other property of an
//! event that cannot be read as its type is kept as it was written,
//! beside those the event does not type, so nothing a file says is lost.
//!
//! # Passed over
//!
//! A calendar holds what others put in it: an invitation is a stranger's, and
//! lands in the week of whoever it names. So an event that cannot be read, and
//! one whose `TZID` names a zone nobody knows, hides no other, and the next
//! reading of the same file is as good as this one. Each answer leaves it out
//! whole and says why, as an [`Error`] with its line: [`Events::unread`],
//! [`Expansion::unread`], [`Alarms::unread`] and [`Busy::unread`].
//!
//! What is taken is never called free in silence. [`Busy::periods`] refuses
//! where an event is passed over or a bound was met, and [`Busy::at_least`] is
//! what is known to be taken all the same. A caller that would rather have no
//! answer than one with a gap asks [`Events::strict`], [`Expansion::strict`]
//! or [`Alarms::strict`].
//!
//! What is no line, no text or no calendar refuses the file, as there is no
//! telling where the next event begins.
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
//! length, and a time they repeat is the first, as RFC 5545 asks.
//!
//! The start is the first time whether its rule names it or not, and counts
//! toward its `COUNT`. A time named twice is one time. An override, an event
//! with the `UID` and a `RECURRENCE-ID`, replaces the time it names, and with
//! `RANGE=THISANDFUTURE` moves every later one by as much as it moves its own.
//!
//! Where the file has several events of its `UID`, it is the first's override
//! and answered once; an event with no `UID` overrides nothing and nothing
//! overrides it. An occurrence is in a window where it starts before the window
//! ends and ends after it starts, or takes no time at its start or after.
//!
//! The work is bounded whatever a file says. A rule names no time before the
//! earliest that can reach the window, and none after the window. One with a
//! `COUNT` numbers its times from its start: where each of its periods holds as
//! many times, those before the window's are counted by division, and else each
//! is walked, its times before the window counted by their number.
//!
//! One without is walked from the period the window needs first.
//!
//! A rule names at most 10,000 times, and examines at most a 400-year cycle of
//! the calendar's days, so a rule of the 30th of February ends rather than
//! spins.
//!
//! A file may hold thousands of rules, so the walks of one expansion, its
//! zones' among them, also share one bound of times named and one of days
//! examined and times of day laid out, each `RDATE`, a zone's among them, a
//! time named and each `EXDATE` a step.
//!
//! A year or a month wholly before the window is one step once one of its shape
//! was examined, its first weekday and leap years or its number, first weekday
//! and length deciding its days, so counted rules of decades ago leave the
//! bound to the walks after them.
//!
//! An expansion answers at most [`MOST_OCCURRENCES`], the earliest, and holds no
//! more than one past them at once; once it holds that many, no rule is walked
//! past the latest of them. A bound met cuts the answer short rather than
//! failing it, and [`Expansion::cut_short`] says so.
//!
//! A `TZID` of more than [`MOST_ZONE_NAME_BYTES`] is a value that cannot be
//! read, as each occurrence holds the name of its zone.
//!
//! # Alarms
//!
//! An alarm is read strictly where it says when it fires, as a reminder at a
//! guessed time is one too early or too late: it has an `ACTION` and a
//! `TRIGGER`, once each, a `REPEAT` and a `DURATION` together or neither, and
//! one that cannot be read keeps its event from being read, on its line. A
//! trigger is a length before or after its event's start or end, or a moment
//! in UTC.
//!
//! A length's days are days on the clock the event's times are read by, as
//! an event's own length is, so an alarm a day before a meeting at nine is
//! at nine the day before across a change of the clocks; its hours are
//! exact.
//!
//! An alarm set from a time fires for each time the event happens, the
//! override's own for a time an override replaces, and one set at a moment
//! fires once; each fires again as its `REPEAT` says. A cancelled event's
//! alarms do not fire, as it does not happen.
//!
//! An alarm may fire in a window for a time outside it, so the events are
//! expanded in the window widened by the furthest any alarm reaches, and
//! each firing is then kept where it is in the window. The repeats before
//! the window are counted past rather than walked.
//!
//! At most [`MOST_FIRINGS`] are answered, the earliest, as an expansion
//! answers its earliest occurrences, after at most [`MOST_FIRINGS_TRIED`]
//! instants worked out, in the window or not, [`Alarms::cut_short`] saying where
//! a bound cut the answer short. Every firing shares its alarm, which may be
//! large, rather than copying it.
//!
//! # Free and busy
//!
//! A `VFREEBUSY`'s times are moments in UTC, as RFC 5545 asks, and one
//! that is not is refused; a `FBTYPE` it does not know is `BUSY`, as RFC
//! 5545 asks a reader to take it. Its stretches are held sorted, those of
//! one type that overlap or touch merged into one, and written as one
//! `FREEBUSY` for each type, or several where a type has more than
//! [`MOST_VALUES_OF_A_PROPERTY`] stretches.
//!
//! [`Calendar::busy`] takes each time an event happens within a window, but
//! of an event that is `TRANSPARENT` or `CANCELLED`: `BUSY-TENTATIVE` where
//! it is `TENTATIVE` and `BUSY` otherwise. Each is cut to the window, those
//! of one type that overlap or touch merged, so that a day of meetings back
//! to back is one stretch.
//!
//! # Zones
//!
//! A `TZID` names the calendar's own `VTIMEZONE` where it defines the name, as
//! it says what the writer's clocks did, and else the zone the caller's lookup
//! answers for it, from the database it has. An event of a name neither knows
//! is passed over, with the line that names it. A day and a time in no zone
//! are read in the window's zone, UTC unless the caller names one.
//!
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
//! quoted where it holds `;`, `:` or `,`.
//!
//! A value that is written as it is given, such as a URL, and holds a
//! control character, and a name that is not letters, digits and `-`, are
//! refused, so no value written here ever ends its line early. A line is
//! folded at 75 octets of UTF-8, never inside a character, each further
//! piece starting with a space.
//!
//! A moment is written in UTC with `Z`, a day as `VALUE=DATE`, a wall-clock
//! time in a zone with its `TZID`, and one in no zone as it is.
//!
//! What this crate writes, it reads. An event whose recurrence its reader
//! refuses, a rule with no start or a time of another kind than the start, is
//! refused when written, with a kind of its own, rather than read back as a
//! fault in a file.
//!
//! A list of values, `FREEBUSY` and a zone's `RDATE`, is written as several
//! properties of at most [`MOST_VALUES_OF_A_PROPERTY`] values each, so no line
//! it writes passes the line a reader reads.
//!
//! # Credentials
//!
//! A calendar holds whatever its author wrote: a meeting's link with its
//! password, a phone number, a private note. The `Debug` of a
//! [`Calendar`], a [`Component`], a [`Property`], an [`Event`], an
//! [`Alarm`] and a [`FreeBusy`] says what they are named and how many
//! things they hold, never what a value says, and an [`Error`] holds a kind
//! and a place.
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
//! let events = read.events().strict().unwrap();
//! assert_eq!(events[0].summary(), Some("Closed; back\non the 27th"));
//! assert_eq!(events[0].start(), Some(&When::Date(date(2026, 12, 24))));
//! ```

#![forbid(unsafe_code)]
// A reader of a stranger's file counts its bytes, lines, components and
// properties, and an overflow there panics in a debug build and wraps in a
// release one. Every count is of a text held in memory, so none reaches
// `usize::MAX`: each sum saturates or is checked, and says why.
#![deny(clippy::arithmetic_side_effects)]

mod alarm;
mod busy;
mod calendar;
mod days;
mod error;
mod event;
mod expand;
mod freebusy;
mod limits;
mod line;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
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

pub use alarm::{
    Action, Alarm, Alarms, Firing, MOST_FIRINGS, MOST_FIRINGS_TRIED, Related, Trigger,
};
pub use busy::{Busy, BusyPeriod, BusyType};
pub use calendar::{Calendar, Events};
pub use error::{Error, Kind};
pub use event::{Event, Range, Rdate, Status, Transparency};
pub use expand::{Expansion, MOST_OCCURRENCES, Occurrence, Window};
pub use freebusy::FreeBusy;
pub use limits::Limits;
pub use line::{MOST_LINE_OCTETS, fold};
pub use rule::{ByDay, Frequency, Rule};
pub use text::{escaped, unescaped};
pub use tree::{Component, Param, Property};
pub use value::{Duration, MOST_ZONE_NAME_BYTES, Period, When};
pub use vtimezone::time_zone;
pub use write::MOST_VALUES_OF_A_PROPERTY;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// Where a refusal is: the first byte of its content line, and the line
/// that starts on.
pub use lunarlight_lines::Place;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused calendar into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
