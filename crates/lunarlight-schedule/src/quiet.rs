//! The hours someone does not want to be woken in.
//!
//! A window is two times of day, read in the zone of the person it is for,
//! and the conversion is left to the time zone database rather than to
//! arithmetic on an offset: a window worked out from an offset is in the
//! wrong hour for half of every year.
//!
//! What it decides is narrow: whether an instant is inside the window, and
//! when that stretch of it ends. Whether something is urgent enough to go
//! anyway is the caller's answer, and keeping the two apart is what stops a
//! quiet hour from ever swallowing an emergency.

use std::fmt;

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use lunarlight_clock::Clock;

use crate::cron::MOST_BYTES;
use crate::error::Error;
use crate::zone::{Gap, instant};

/// The minutes in a day.
pub(crate) const DAY: u16 = 1440;

/// How many days on from the day an instant falls on a stretch is looked
/// for: two. The next day's stretch ends after the instant, unless the
/// clocks skip it whole, or the instant is in a stretch of the clock lived
/// twice whose first time took the next day's stretch with it; either way
/// the day after that has one. No zone of the time zone database skips or
/// repeats more than a day, as Samoa skipped 30 December 2011 and Alaska
/// lived a day of October 1867 twice, and none changes its clocks twice
/// within six days, so that day is never skipped as well.
pub(crate) const DAYS_AHEAD: i8 = 2;

/// A window someone asked not to be disturbed in: from one time of day to
/// another, every day, in a zone.
///
/// A window whose end is before its start crosses midnight: `22:00-07:00` is
/// late evening and early morning, one stretch and not two.
#[derive(Debug, Clone, PartialEq)]
pub struct Quiet {
    /// When it starts, in minutes from midnight.
    from: u16,
    /// When it ends, in minutes from midnight.
    to: u16,
    /// The zone the two times of day are read in.
    ///
    /// Carried with the window rather than beside it, so nothing can ask
    /// whether an instant is inside it without saying whose evening it means.
    zone: TimeZone,
}

/// One stretch of a [`Quiet`] window, as instants: from its start, which it
/// holds, to its end, which it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stretch {
    /// The first instant inside it.
    start: Timestamp,
    /// The first instant after it.
    end: Timestamp,
}

impl Stretch {
    /// The stretch from `start` to `end`.
    pub(crate) const fn new(start: Timestamp, end: Timestamp) -> Self {
        Self { start, end }
    }

    /// The first instant inside it.
    #[must_use]
    pub const fn start(&self) -> Timestamp {
        self.start
    }

    /// The first instant after it.
    #[must_use]
    pub const fn end(&self) -> Timestamp {
        self.end
    }

    /// Whether `at` is inside it.
    #[must_use]
    pub fn holds(&self, at: Timestamp) -> bool {
        self.start <= at && at < self.end
    }
}

impl Quiet {
    /// The window `text` describes, as `HH:MM-HH:MM`, read in `zone`. An
    /// hour may be one digit; a minute is two. Spaces and tabs around each
    /// time are let be.
    ///
    /// # Errors
    ///
    /// [`Error::Window`] where it is not two times joined by `-`,
    /// [`Error::Time`] where a time has an hour past 23 or a minute past 59,
    /// [`Error::NoWidth`] where it starts and ends at the same minute, and
    /// [`Error::TooLong`] past [`MOST_BYTES`]. A window that cannot be read
    /// is no window rather than a guess, because guessing here means silence
    /// in the wrong hours.
    pub fn parse(text: &str, zone: TimeZone) -> Result<Self, Error> {
        if text.len() > MOST_BYTES {
            return Err(Error::TooLong { limit: MOST_BYTES });
        }
        let (from, to) = hours(text)?;
        Ok(Self { from, to, zone })
    }

    /// When it starts, in minutes from midnight.
    #[must_use]
    pub const fn from(&self) -> u16 {
        self.from
    }

    /// When it ends, in minutes from midnight.
    #[must_use]
    pub const fn to(&self) -> u16 {
        self.to
    }

    /// The zone it is read in.
    #[must_use]
    pub const fn zone(&self) -> &TimeZone {
        &self.zone
    }

    /// The first stretch of the window that ends after `after`: the one
    /// `after` is inside, or else the next. Nothing where there is none
    /// before the end of the year 9999, or none by two days on from the day
    /// `after` falls on, which only a zone made to skip more days than any
    /// zone of the time zone database does can lack.
    ///
    /// Each day's stretch starts at the window's start on that day and ends
    /// at its end, on the same day or, where it crosses midnight, the next.
    /// A time of day the clocks skip happens at the instant they jump, and
    /// one they repeat the first time it is reached, so a stretch is one
    /// unbroken stretch of time even on the nights the clocks change. A
    /// stretch that falls wholly inside a skipped stretch of the clock is
    /// empty, and is passed over.
    #[must_use]
    pub fn stretch(&self, after: Timestamp) -> Option<Stretch> {
        let today = self.zone.to_datetime(after).date();
        // Near either end of the calendar the days looked at stop where it
        // does, so a stretch on a day it holds is still found.
        let mut day = today.checked_sub(1.day()).unwrap_or(Date::MIN);
        let last = today.checked_add(DAYS_AHEAD.days()).unwrap_or(Date::MAX);
        loop {
            if let Some(stretch) = self.on(day)
                && stretch.end > after
                && stretch.start < stretch.end
            {
                return Some(stretch);
            }
            day = day.tomorrow().ok().filter(|next| *next <= last)?;
        }
    }

    /// Whether `at` is inside the window.
    #[must_use]
    pub fn holds(&self, at: Timestamp) -> bool {
        self.stretch(at).is_some_and(|stretch| stretch.holds(at))
    }

    /// Whether `clock`'s now is inside the window.
    #[must_use]
    pub fn holds_now(&self, clock: &impl Clock) -> bool {
        self.holds(clock.now())
    }

    /// Where `at` is inside the window, when that stretch of it ends: the
    /// instant something held back for it may go.
    #[must_use]
    pub fn ends(&self, at: Timestamp) -> Option<Timestamp> {
        self.stretch(at)
            .filter(|stretch| stretch.holds(at))
            .map(|stretch| stretch.end)
    }

    /// The stretch that starts on `day`.
    fn on(&self, day: Date) -> Option<Stretch> {
        // The window is as long on the wall clock every day: from its start
        // to its end, past midnight where the end is before the start.
        let length = self
            .to
            .checked_add(DAY)?
            .checked_sub(self.from)?
            .checked_rem(DAY)?;
        let start = at(day, self.from)?;
        let end = start.checked_add(i64::from(length).minutes()).ok()?;
        Some(Stretch {
            start: instant(&self.zone, start, Gap::Jump)?,
            end: instant(&self.zone, end, Gap::Jump)?,
        })
    }
}

/// Writes the window as it is read, `HH:MM-HH:MM`.
impl fmt::Display for Quiet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", clock(self.from), clock(self.to))
    }
}

/// `minute` minutes past midnight as a clock shows it, `HH:MM`.
pub(crate) fn clock(minute: u16) -> String {
    let hour = minute.checked_div(60).unwrap_or(0);
    let minute = minute.checked_rem(60).unwrap_or(0);
    format!("{hour:02}:{minute:02}")
}

/// The two times of day `text` writes as `HH:MM-HH:MM`, in minutes from
/// midnight, each with spaces and tabs around it.
///
/// # Errors
///
/// [`Error::Window`] where it is not two times joined by `-`, [`Error::Time`]
/// where a time has an hour past 23 or a minute past 59, and
/// [`Error::NoWidth`] where they are the same minute.
pub(crate) fn hours(text: &str) -> Result<(u16, u16), Error> {
    let (from, to) = text.split_once('-').ok_or(Error::Window)?;
    let (from, to) = (minute_of_day(from)?, minute_of_day(to)?);
    if from == to {
        return Err(Error::NoWidth);
    }
    Ok((from, to))
}

/// `minute` minutes past midnight on `day`.
pub(crate) fn at(day: Date, minute: u16) -> Option<DateTime> {
    let hour = i8::try_from(minute.checked_div(60)?).ok()?;
    let minute = i8::try_from(minute.checked_rem(60)?).ok()?;
    DateTime::new(day.year(), day.month(), day.day(), hour, minute, 0, 0).ok()
}

/// The minute of the day `text` names, as `H:MM` or `HH:MM` with spaces and
/// tabs around it.
fn minute_of_day(text: &str) -> Result<u16, Error> {
    let text = text.trim_matches([' ', '\t']);
    let (hour, minute) = text.split_once(':').ok_or(Error::Window)?;
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !(1..=2).contains(&hour.len()) || minute.len() != 2 || !digits(hour) || !digits(minute) {
        return Err(Error::Window);
    }
    let hour: u16 = hour.parse().map_err(|_| Error::Window)?;
    let minute: u16 = minute.parse().map_err(|_| Error::Window)?;
    if hour > 23 || minute > 59 {
        return Err(Error::Time);
    }
    hour.checked_mul(60)
        .and_then(|hours| hours.checked_add(minute))
        .ok_or(Error::Time)
}

#[cfg(test)]
mod tests;
