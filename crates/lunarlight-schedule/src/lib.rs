//! Layer 1, values: when a cron expression fires and whether a quiet window
//! holds, on every day or on chosen days of the week, read on the wall clock
//! of a time zone, daylight saving included.
//!
//! A schedule worked out from an offset is in the wrong hour for half of
//! every year, and one worked out from a wall clock alone does not know what
//! to do on the two nights a year the clock is not a line. So every time of
//! day here is read in a zone, through the time zone database, and the two
//! nights are answered one way:
//!
//! - **A time the clocks skip happens at the instant they jump.** On the
//!   night the clocks go from two to three, a job set for half past two
//!   runs at three, rather than not at all; a schedule that names several
//!   skipped minutes fires once, at the jump.
//! - **A time the clocks repeat happens the first time it is reached.** On
//!   the night the clocks go from three back to two, a job set for half past
//!   two runs once, at the first half past two, rather than twice.
//!
//! The conversion is public as [`instant`], for a caller that places its own
//! times on a wall clock: it takes a [`Gap`], which is either the jump above
//! or RFC 5545's reading of a skipped time, moved on by the gap's length,
//! which a calendar's events keep their length by.
//!
//! A job set for half past two runs at the jump on the night it is
//! skipped, and once on the night it is repeated:
//!
//! ```
//! use jiff::Timestamp;
//! use jiff::tz::TimeZone;
//! use lunarlight_schedule::{Cron, Schedule};
//!
//! let zone = TimeZone::get("Europe/Amsterdam")?;
//! let nightly = Schedule::new(Cron::parse("30 2 * * *")?, zone);
//!
//! // On 29 March 2026 the clocks go from two to three, at 01:00 UTC.
//! let spring: Timestamp = "2026-03-28T12:00:00Z".parse()?;
//! assert_eq!(nightly.next_after(spring), Some("2026-03-29T01:00:00Z".parse()?));
//!
//! // On 25 October they go from three back to two: the first half past two.
//! let autumn: Timestamp = "2026-10-24T12:00:00Z".parse()?;
//! let times: Vec<Timestamp> = nightly.fires(autumn).take(2).collect();
//! let expected: [Timestamp; 2] =
//!     ["2026-10-25T00:30:00Z".parse()?, "2026-10-26T01:30:00Z".parse()?];
//! assert_eq!(times, expected);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`Cron`]: a five-field expression, or one of [`SHORTCUTS`] (`@hourly`,
//!   `@daily`, `@midnight`, `@weekly`, `@monthly`, `@yearly` and
//!   `@annually`), read within [`MOST_BYTES`]. Each field takes numbers,
//!   `*`, ranges `a-b`, steps `/n` after `*` or a range, and lists joined
//!   by `,`; Sunday is both `0` and `7`. A step of a whole hour or day,
//!   `*/60` or `*/24`, names the first value alone, and a longer one is
//!   refused. Where both the day of the month and
//!   the day of the week are narrowed, either is enough, and a field that
//!   starts with `*` is not narrowed, as Vixie cron reads it. Names of
//!   months and days, `L`, `W`, `#` and `?`, a step after a single number,
//!   other shortcuts and a sixth field are refused, each with its own
//!   [`Error`], and so is an expression that names only days its months
//!   never have.
//! - [`Schedule`]: a `Cron` in a zone, with the next instant it fires at
//!   after another, after a [`Clock`](lunarlight_clock::Clock)'s now, and
//!   every one after an instant, in order.
//! - [`Interval`]: an instant every so many minutes counted from the Unix
//!   epoch, so every process names the same ones, for what a cron expression
//!   cannot say: every seven minutes, or every ninety.
//! - [`When`]: either of the two, for what runs a job and does not mind how its
//!   instants are named.
//! - [`Quiet`]: a window of `HH:MM-HH:MM` in a zone, crossing midnight where
//!   its end is before its start, with whether an instant is inside it and
//!   the [`Stretch`] of it an instant is in or comes before.
//! - [`Weekly`]: quiet hours on chosen [`Days`] of the week, each [`Part`]
//!   the hours of a day or the whole of it, joined into one window:
//!   `Mon-Fri 22:00-07:00; Sat-Sun` is one stretch from Friday at 22:00 to
//!   Monday's midnight. The parts are joined on the wall clock and placed in
//!   the zone as a `Quiet` is, so a stretch runs on across the nights the
//!   clocks change, and a window that holds the whole week is refused.
//!
//! The zone is a `jiff` [`TimeZone`](jiff::tz::TimeZone), which the caller
//! makes from the database it has: `TimeZone::get` with a build of `jiff`
//! that carries one or reads the system's, or `TimeZone::tzif` from the
//! bytes of a zone's file.
//!
//! Nothing here reaches for a database or for the host's zone, so the crate
//! builds small for wasm32, and the time "now" is read only through the
//! clock it is handed. Vectors under `vectors/schedule/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod cron;
mod error;
mod interval;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod quiet;
mod schedule;
#[cfg(test)]
mod tables;
mod weekly;
mod when;
mod zone;

pub use cron::{Cron, MOST_BYTES, SHORTCUTS};
pub use error::{Error, Field};
pub use interval::Interval;
pub use quiet::{Quiet, Stretch};
pub use schedule::{Fires, Schedule};
pub use weekly::{Days, Part, Weekly};
pub use when::When;
pub use zone::{Gap, instant};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a text is not a schedule or a quiet window into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
