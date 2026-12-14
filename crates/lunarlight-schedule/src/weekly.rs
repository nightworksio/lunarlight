//! Quiet hours kept on chosen days of the week, joined into one window.
//!
//! A household is quiet later at the weekend than in the week, and a team
//! is not on call on Saturday at all. So a window here is the union of
//! parts, each on a set of days: the hours of a day, or the whole of it.
//! `Mon-Fri 22:00-07:00; Sat-Sun` is the nights after each working day and
//! the whole weekend, and from Friday at 22:00 to Monday's midnight that is
//! one stretch, not three: a message held back on Saturday is held until
//! Monday.
//!
//! A part that crosses midnight belongs to the day it starts on:
//! `Fri 22:00-07:00` is Friday night into Saturday morning. A whole day is
//! from its midnight to the next.
//!
//! The parts are joined on the wall clock, once, as minutes of a week from
//! Monday's midnight, so that the stretches of two parts that touch or
//! overlap are one. Each joined run is then placed in the zone day by day,
//! as [`Quiet`](crate::Quiet) places its stretch: a time the clocks skip is
//! the instant they jump, and one they repeat is the first time it is
//! reached. Two runs that the clocks bring together, where the minutes
//! between them are skipped, are one stretch too.

use std::fmt;

use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use lunarlight_clock::Clock;

use crate::cron::MOST_BYTES;
use crate::error::Error;
use crate::quiet::{DAY, Stretch, at, clock, hours};
use crate::zone::{Gap, instant};

/// The minutes in a week.
const WEEK: u32 = 10_080;

/// The days, from Monday, as a part names them.
const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// How many days before the one an instant falls on a stretch that holds it
/// may start: two weeks. A run is shorter than a week, so the one that holds
/// the instant, or comes next, starts within a week before it. Where the
/// clocks skip the minutes between that run and the one before, the two are
/// one stretch, which starts within the week before that: the run a week
/// earlier is the earliest it can take in, as taking in an earlier one would
/// need the same minutes of the week skipped twice, a week apart, and no
/// zone of the time zone database does that.
pub(crate) const DAYS_BEFORE: i8 = 14;

/// How many days after the one an instant falls on the stretch after it is
/// looked for: two weeks. The next run ends within a week of the instant,
/// or of the day after where the clocks went back across midnight. Where the
/// clocks skip that run whole, or skip the minutes between it and the run
/// after, the next run ends within a week of it. No zone of the time zone
/// database skips or repeats more than a day, and in none do two changes of
/// its clocks fall close enough together for a third week to be needed.
pub(crate) const DAYS_AFTER: i8 = 14;

/// A set of the days of the week.
///
/// Written as English's three-letter names, `Mon` to `Sun`, in any case,
/// each alone or as a range from one to another, joined by `,`: `Mon-Fri`,
/// `Sat,Sun`. A range may run past Sunday, as a week does: `Fri-Mon` is
/// Friday to Monday. A configuration names days so, as `systemd` and most
/// crontabs do; a cron expression reads numbers alone, as its dialects
/// agree on numbers and not on names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Days {
    /// A bit for each day, Monday's the lowest.
    bits: u8,
}

impl Days {
    /// Every day of the week.
    pub const EVERY: Self = Self { bits: 0b111_1111 };

    /// No day.
    pub const NONE: Self = Self { bits: 0 };

    /// The days `text` names.
    ///
    /// # Errors
    ///
    /// [`Error::Days`] where it is not names of days, alone or as ranges,
    /// joined by `,`: empty, with a part empty, or a name it does not know.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut days = Self::NONE;
        for item in text.split(',') {
            let (first, last) = match item.split_once('-') {
                Some((first, last)) => (offset(first)?, offset(last)?),
                None => (offset(item)?, offset(item)?),
            };
            let mut day = first;
            loop {
                days.bits |= bit(day);
                if day == last {
                    break;
                }
                day = day.saturating_add(1).checked_rem(7).unwrap_or(0);
            }
        }
        Ok(days)
    }

    /// The set of `days`.
    #[must_use]
    pub fn of(days: impl IntoIterator<Item = Weekday>) -> Self {
        let bits = days
            .into_iter()
            .fold(0, |bits, day| bits | bit(day.to_monday_zero_offset()));
        Self { bits }
    }

    /// Whether `day` is among them.
    #[must_use]
    pub fn holds(self, day: Weekday) -> bool {
        self.bits & bit(day.to_monday_zero_offset()) != 0
    }

    /// Whether there is no day among them.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }

    /// The days among them, from Monday.
    pub fn iter(self) -> impl Iterator<Item = Weekday> {
        (0..7)
            .filter(move |day| self.bits & bit(*day) != 0)
            .filter_map(|day| Weekday::from_monday_zero_offset(day).ok())
    }
}

/// Writes the days from Monday, each run of two or more as a range:
/// `Mon-Fri`, `Mon,Wed-Thu`, `Mon-Sun`. A set read from `Fri-Mon` is
/// written `Mon,Fri-Sun`, which reads as the same days.
impl fmt::Display for Days {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for day in self.iter() {
            let day = usize::from(day.to_monday_zero_offset().unsigned_abs());
            match runs.last_mut() {
                Some((_, last)) if last.saturating_add(1) == day => *last = day,
                _ => runs.push((day, day)),
            }
        }
        for (place, (first, last)) in runs.into_iter().enumerate() {
            if place > 0 {
                f.write_str(",")?;
            }
            f.write_str(NAMES.get(first).copied().unwrap_or_default())?;
            if last != first {
                write!(f, "-{}", NAMES.get(last).copied().unwrap_or_default())?;
            }
        }
        Ok(())
    }
}

/// One part of a [`Weekly`] window: the hours of a day, or the whole of
/// it, on each of a set of days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part {
    /// The days it is kept on.
    days: Days,
    /// When it starts and ends, in minutes from midnight, or nothing for
    /// the whole day.
    hours: Option<(u16, u16)>,
}

impl Part {
    /// The part `text` describes: days, as [`Days::parse`] reads them, and
    /// after spaces or tabs a window as [`Quiet`](crate::Quiet) reads one,
    /// or no window for the whole of each day. `Mon-Fri 22:00-07:00`,
    /// `Sat,Sun`. Spaces and tabs around it are let be.
    ///
    /// # Errors
    ///
    /// [`Error::Days`] for the days, [`Error::Window`], [`Error::Time`] and
    /// [`Error::NoWidth`] for the window, and [`Error::TooLong`] past
    /// [`MOST_BYTES`].
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MOST_BYTES {
            return Err(Error::TooLong { limit: MOST_BYTES });
        }
        let text = text.trim_matches([' ', '\t']);
        match text.split_once([' ', '\t']) {
            Some((days, window)) => {
                let days = Days::parse(days)?;
                let (from, to) = hours(window)?;
                Self::between(days, from, to)
            }
            None => Self::whole(Days::parse(text)?),
        }
    }

    /// The whole of each of `days`, from its midnight to the next.
    ///
    /// # Errors
    ///
    /// [`Error::Days`] where there are none: a part kept on no day would be
    /// written as nothing, and read as nothing again.
    pub const fn whole(days: Days) -> Result<Self, Error> {
        if days.is_empty() {
            return Err(Error::Days);
        }
        Ok(Self { days, hours: None })
    }

    /// From `from` to `to`, in minutes from midnight, on each of `days`,
    /// into the next day where `to` is before `from`.
    ///
    /// # Errors
    ///
    /// [`Error::Days`] where there are no days, [`Error::Time`] where a time
    /// is past 23:59, and [`Error::NoWidth`] where the two are the same.
    pub const fn between(days: Days, from: u16, to: u16) -> Result<Self, Error> {
        if days.is_empty() {
            return Err(Error::Days);
        }
        if from >= DAY || to >= DAY {
            return Err(Error::Time);
        }
        if from == to {
            return Err(Error::NoWidth);
        }
        Ok(Self {
            days,
            hours: Some((from, to)),
        })
    }

    /// The days it is kept on.
    #[must_use]
    pub const fn days(&self) -> Days {
        self.days
    }

    /// When it starts and ends, in minutes from midnight, or nothing where
    /// it is the whole of each day.
    #[must_use]
    pub const fn hours(&self) -> Option<(u16, u16)> {
        self.hours
    }

    /// Each minute of the week it starts at, from Monday's midnight, with
    /// how many minutes it lasts.
    fn spans(&self) -> impl Iterator<Item = (u32, u32)> {
        let (from, length) = match self.hours {
            Some((from, to)) => (
                from,
                to.saturating_add(DAY)
                    .saturating_sub(from)
                    .checked_rem(DAY)
                    .unwrap_or(0),
            ),
            None => (0, DAY),
        };
        self.days.iter().map(move |day| {
            let day = u32::from(day.to_monday_zero_offset().unsigned_abs());
            let start = day
                .saturating_mul(u32::from(DAY))
                .saturating_add(u32::from(from));
            (start, start.saturating_add(u32::from(length)))
        })
    }
}

/// Writes the part as it is read: its days, and its window where it has
/// one.
impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.days)?;
        if let Some((from, to)) = self.hours {
            write!(f, " {}-{}", clock(from), clock(to))?;
        }
        Ok(())
    }
}

/// One run of a [`Weekly`] window's joined parts, on the wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    /// The day it starts on, from Monday as 0.
    day: i8,
    /// The minute of that day it starts at.
    minute: u16,
    /// How many minutes it lasts, fewer than a week's.
    length: u32,
}

/// Quiet hours on chosen days of the week, in a zone: the union of its
/// parts, as the module says.
#[derive(Debug, Clone, PartialEq)]
pub struct Weekly {
    /// The parts, as they were given.
    parts: Vec<Part>,
    /// The parts joined, by the minute of the week each starts at.
    runs: Vec<Run>,
    /// The zone the days and times of day are read in.
    zone: TimeZone,
}

impl Weekly {
    /// The window of `parts`, joined, read in `zone`. No part is no window:
    /// it holds no instant.
    ///
    /// # Errors
    ///
    /// [`Error::Always`] where the parts hold every minute of the week:
    /// such a window has no stretch that ends, and something held back for
    /// it would never go.
    pub fn new(parts: impl IntoIterator<Item = Part>, zone: TimeZone) -> Result<Self, Error> {
        let parts: Vec<Part> = parts.into_iter().collect();
        let runs = runs(&parts)?;
        Ok(Self { parts, runs, zone })
    }

    /// The window `text` describes: parts, as [`Part::parse`] reads each,
    /// joined by `;`. `Mon-Fri 22:00-07:00; Sat-Sun`.
    ///
    /// # Errors
    ///
    /// As [`Part::parse`] for the first part that is none, [`Error::Always`]
    /// as [`new`](Self::new) says, and [`Error::TooLong`] past
    /// [`MOST_BYTES`].
    pub fn parse(text: &str, zone: TimeZone) -> Result<Self, Error> {
        if text.len() > MOST_BYTES {
            return Err(Error::TooLong { limit: MOST_BYTES });
        }
        let parts = text.split(';').map(Part::parse);
        Self::new(parts.collect::<Result<Vec<_>, _>>()?, zone)
    }

    /// The parts, as they were given.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The zone it is read in.
    #[must_use]
    pub const fn zone(&self) -> &TimeZone {
        &self.zone
    }

    /// The first stretch of the window that ends after `after`: the one
    /// `after` is inside, or else the next. Nothing where there is none
    /// before the end of the year 9999, or where the window has no part.
    ///
    /// A stretch runs over as many parts as touch or overlap, and over a
    /// gap the clocks skip between two of them, so that it ends only where
    /// the window does. One that falls wholly in a gap the clocks skip is
    /// empty, and is passed over. Its runs are looked for two weeks either
    /// side of the day `after` falls on, which is as far as any zone of the
    /// time zone database needs; in a zone made to change its clocks more
    /// often than those do, a stretch may reach past them.
    #[must_use]
    pub fn stretch(&self, after: Timestamp) -> Option<Stretch> {
        let today = self.zone.to_datetime(after).date();
        // Near either end of the calendar the days looked at stop where it
        // does, so a stretch on a day it holds is still found.
        let mut day = today.checked_sub(DAYS_BEFORE.days()).unwrap_or(Date::MIN);
        let last = today.checked_add(DAYS_AFTER.days()).unwrap_or(Date::MAX);
        let mut joined: Option<Stretch> = None;
        loop {
            let offset = day.weekday().to_monday_zero_offset();
            for run in self.runs.iter().filter(|run| run.day == offset) {
                let Some(next) = self.on(day, *run) else {
                    continue;
                };
                joined = match joined {
                    Some(held) if next.start() <= held.end() => {
                        Some(Stretch::new(held.start(), held.end().max(next.end())))
                    }
                    Some(held) if ends_after(held, after) => return Some(held),
                    _ => Some(next),
                };
            }
            match day.tomorrow().ok().filter(|next| *next <= last) {
                Some(next) => day = next,
                None => return joined.filter(|held| ends_after(*held, after)),
            }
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
            .map(|stretch| stretch.end())
    }

    /// The stretch of `run` that starts on `day`.
    fn on(&self, day: Date, run: Run) -> Option<Stretch> {
        let start = at(day, run.minute)?;
        let end = start.checked_add(i64::from(run.length).minutes()).ok()?;
        Some(Stretch::new(
            instant(&self.zone, start, Gap::Jump)?,
            instant(&self.zone, end, Gap::Jump)?,
        ))
    }
}

/// Writes the window as it is read: its parts, joined by `; `.
impl fmt::Display for Weekly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (place, part) in self.parts.iter().enumerate() {
            if place > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{part}")?;
        }
        Ok(())
    }
}

/// Whether `stretch` is a stretch of time, and ends after `after`.
fn ends_after(stretch: Stretch, after: Timestamp) -> bool {
    stretch.start() < stretch.end() && stretch.end() > after
}

/// The runs of `parts` joined on the wall clock: each minute of the week
/// one of them holds is in exactly one run, and no two runs touch.
fn runs(parts: &[Part]) -> Result<Vec<Run>, Error> {
    let mut spans: Vec<(u32, u32)> = parts.iter().flat_map(Part::spans).collect();
    spans.sort_unstable();
    let mut joined: Vec<(u32, u32)> = Vec::new();
    for (start, end) in spans {
        match joined.last_mut() {
            Some((_, last)) if start <= *last => *last = (*last).max(end),
            _ => joined.push((start, end)),
        }
    }
    // The week is a circle: a run that goes on past Sunday's midnight takes
    // in the runs it reaches at the start of the next week.
    while let [first, .., last] = joined.as_mut_slice() {
        if last.1 < first.0.saturating_add(WEEK) {
            break;
        }
        last.1 = last.1.max(first.1.saturating_add(WEEK));
        joined.remove(0);
    }
    if let [(start, end)] = joined.as_slice()
        && end.saturating_sub(*start) >= WEEK
    {
        return Err(Error::Always);
    }
    let day = u32::from(DAY);
    Ok(joined
        .into_iter()
        .map(|(start, end)| Run {
            day: start
                .checked_div(day)
                .and_then(|day| i8::try_from(day).ok())
                .unwrap_or(0),
            minute: start
                .checked_rem(day)
                .and_then(|minute| u16::try_from(minute).ok())
                .unwrap_or(0),
            length: end.saturating_sub(start),
        })
        .collect())
}

/// The day `name` names, from Monday as 0.
fn offset(name: &str) -> Result<i8, Error> {
    NAMES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))
        .and_then(|day| i8::try_from(day).ok())
        .ok_or(Error::Days)
}

/// The bit of the day `day` from Monday.
fn bit(day: i8) -> u8 {
    u32::try_from(day)
        .ok()
        .and_then(|day| 1_u8.checked_shl(day))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
