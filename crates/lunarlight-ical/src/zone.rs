//! The zone a `TZID` names: the file's own `VTIMEZONE` where it defines the
//! name, else the zone the caller's database has under it.
//!
//! A file that defines a zone says what its sender's clocks did, which is
//! what its times were written by, so it is read first. A name the file
//! does not define is looked up in the caller's database, by a function the
//! caller passes, so that this crate carries none and the caller may map
//! the names other programs write, such as Windows', to the ones it has. A
//! name neither knows is refused, as a time placed by a guessed zone is an
//! hour wrong for half of every year.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use lunarlight_schedule::{Gap, instant};

use crate::days::{DAY, of_wall, to_wall};
use crate::error::{Error, Kind};
use crate::rule::Rule;
use crate::tree::{Component, Param, Property};
use crate::value::{Period, When, number};
use crate::walk::{Budget, Ends, walk};

/// Three days, in seconds: past any offset, and past the most two offsets
/// differ by, which is the longest the clocks skip.
const THREE_DAYS: i64 = 259_200;

/// The name of a zone's component.
pub(crate) const TIME_ZONE: &str = "VTIMEZONE";

/// A zone a time is read in.
///
/// Each occurrence holds the zone its times are read in, so that an alarm
/// set a day before it is a day on that zone's clock; a defined zone's
/// changes are shared rather than copied for each.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Zone {
    /// One of the caller's database, or UTC.
    Database(TimeZone),
    /// One a `VTIMEZONE` defines.
    Defined(Arc<Defined>),
}

/// A zone a `VTIMEZONE` defines: each instant its offset changes at, with
/// the offsets before and after, and the offset each wall clock is read
/// with, worked out once so that a clock is placed by a search.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Defined {
    transitions: Box<[Transition]>,
    /// Each wall clock, in seconds from 1970, from which on to the next
    /// one the clocks are read with one offset, and that offset; nothing
    /// where they are on no clock of the zone.
    reads: Box<[(i64, Option<i64>)]>,
}

/// An instant a defined zone's offset changes at, in seconds from 1970,
/// with the offsets before and after, in seconds east of UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Transition {
    at: i64,
    from: i64,
    to: i64,
}

impl Defined {
    /// The zone of `transitions`, sorted, each instant once.
    ///
    /// Each change's offset is in force from it to the next change, and
    /// the first one's offset before it until it. A wall clock is read
    /// with each offset, and holds for an instant in the time that offset
    /// is in force; of those that hold, the first instant is taken, which
    /// is the one of the greatest offset. One that holds for none is in a
    /// gap, where one change's clocks before and after it both pass it by,
    /// and is read with the offset from before the first such change.
    ///
    /// The clocks each offset holds for, and each gap, are a stretch of
    /// wall clocks, so the offset a clock is read with changes only where
    /// one of them starts or ends. Those are passed in order, each stretch
    /// taken in where it starts and let go where it ends, so a zone of `n`
    /// changes is worked out in `n log n` steps and a clock read by a
    /// search, however many changes a file names.
    pub(crate) fn new(transitions: Vec<Transition>) -> Self {
        let first = transitions.first().map_or(0, |first| first.from);
        // The stretch of clocks each offset holds for: from where the
        // change it is in force from is read with it, to where the next
        // is, the first from all clocks before and the last to all after.
        let mut held: Vec<(i64, i64, i64)> =
            Vec::with_capacity(transitions.len().saturating_add(1));
        let starts = std::iter::once((i64::MIN, first)).chain(
            transitions
                .iter()
                .map(|change| (change.at.saturating_add(change.to), change.to)),
        );
        let ends = transitions
            .iter()
            .map(|next| Some(next.at))
            .chain(std::iter::once(None));
        for ((start, offset), end) in starts.zip(ends) {
            let end = end.map_or(i64::MAX, |end| end.saturating_add(offset));
            held.push((start, end, offset));
        }
        // The gap of each change the clocks go forward at, by the order of
        // the changes.
        let mut gaps: Vec<(i64, i64, usize, i64)> = transitions
            .iter()
            .enumerate()
            .filter(|(_, change)| change.from < change.to)
            .map(|(rank, change)| {
                (
                    change.at.saturating_add(change.from),
                    change.at.saturating_add(change.to),
                    rank,
                    change.from,
                )
            })
            .collect();
        let mut points: Vec<i64> = held
            .iter()
            .flat_map(|&(start, end, _)| [start, end])
            .chain(gaps.iter().flat_map(|&(start, end, ..)| [start, end]))
            .filter(|&point| point != i64::MAX)
            .collect();
        points.sort_unstable();
        points.dedup();
        held.sort_unstable_by_key(|&(start, ..)| start);
        gaps.sort_unstable_by_key(|&(start, ..)| start);
        let (mut held, mut gaps) = (held.into_iter().peekable(), gaps.into_iter().peekable());
        // The offsets in force, the greatest on top, and the gaps, the
        // first on top, each with where it ends: one that has ended is let
        // go once it is on top.
        let mut holding: BinaryHeap<(i64, i64)> = BinaryHeap::new();
        let mut skipping: BinaryHeap<Reverse<(usize, i64, i64)>> = BinaryHeap::new();
        let mut reads: Vec<(i64, Option<i64>)> = Vec::new();
        for point in points {
            while let Some((_, end, offset)) = held.next_if(|&(start, ..)| start <= point) {
                holding.push((offset, end));
            }
            while let Some((_, end, rank, from)) = gaps.next_if(|&(start, ..)| start <= point) {
                skipping.push(Reverse((rank, end, from)));
            }
            while holding.peek().is_some_and(|&(_, end)| end <= point) {
                holding.pop();
            }
            while skipping
                .peek()
                .is_some_and(|Reverse((_, end, _))| *end <= point)
            {
                skipping.pop();
            }
            let read = holding
                .peek()
                .map(|&(offset, _)| offset)
                .or_else(|| skipping.peek().map(|Reverse((_, _, from))| *from));
            if reads.last().is_none_or(|&(_, last)| last != read) {
                reads.push((point, read));
            }
        }
        Self {
            transitions: transitions.into(),
            reads: reads.into(),
        }
    }

    /// The offset at the instant `at`, in seconds from 1970.
    fn offset(&self, at: i64) -> i64 {
        let transitions = &self.transitions;
        let after = transitions.partition_point(|transition| transition.at <= at);
        match after.checked_sub(1).and_then(|last| transitions.get(last)) {
            Some(transition) => transition.to,
            None => transitions.first().map_or(0, |first| first.from),
        }
    }

    /// The instant the wall clock `local`, in seconds from 1970, stands
    /// for, as [`Defined::new`] works it out.
    fn instant(&self, local: i64) -> Option<i64> {
        let after = self.reads.partition_point(|&(from, _)| from <= local);
        let (_, offset) = self.reads.get(after.checked_sub(1)?)?;
        Some(local.saturating_sub((*offset)?))
    }
}

impl Zone {
    /// A zone of the changes `transitions`, sorted, each instant once.
    pub(crate) fn defined(transitions: Vec<Transition>) -> Self {
        Self::Defined(Arc::new(Defined::new(transitions)))
    }

    /// The instant the wall clock `wall` stands for: the first where the
    /// clocks repeat it, and read with the offset from before the gap where
    /// they skip it, as RFC 5545 asks.
    pub(crate) fn instant(&self, wall: DateTime) -> Option<Timestamp> {
        match self {
            Self::Database(zone) => instant(zone, wall, Gap::Shift),
            Self::Defined(defined) => Timestamp::from_second(defined.instant(of_wall(wall))?).ok(),
        }
    }

    /// The least and the greatest offset in force at an instant from three
    /// days before `at`, in seconds from 1970, to three days after it.
    ///
    /// A wall clock is read with the offset in force at its instant, or,
    /// where the clocks skip it, with the one in force just before they do,
    /// which is at most a skip earlier. So a wall clock whose instant is `at`
    /// or later is no earlier than `at` with the least of these, and one
    /// whose instant is `at` or earlier no later than `at` with the
    /// greatest. No offset or skip is as long as three days, so an instant
    /// further away than that is on a wall clock past either bound.
    pub(crate) fn offsets(&self, at: i64) -> (i64, i64) {
        let (early, late) = (at.saturating_sub(THREE_DAYS), at.saturating_add(THREE_DAYS));
        let offsets: Vec<i64> = match self {
            Self::Database(zone) => {
                let instant = |seconds: i64| {
                    Timestamp::from_second(
                        seconds.clamp(Timestamp::MIN.as_second(), Timestamp::MAX.as_second()),
                    )
                    .unwrap_or(Timestamp::UNIX_EPOCH)
                };
                let from = instant(early);
                let changes = zone
                    .following(from)
                    .take_while(|change| change.timestamp() <= instant(late))
                    .map(|change| change.offset());
                std::iter::once(zone.to_offset(from))
                    .chain(changes)
                    .map(|offset| i64::from(offset.seconds()))
                    .collect()
            }
            Self::Defined(defined) => {
                let transitions = &defined.transitions;
                let first = transitions.partition_point(|transition| transition.at <= early);
                let last = transitions.partition_point(|transition| transition.at <= late);
                let near = transitions.get(first..last).unwrap_or_default();
                std::iter::once(defined.offset(early))
                    .chain(
                        near.iter()
                            .flat_map(|transition| [transition.from, transition.to]),
                    )
                    .collect()
            }
        };
        let least = offsets.iter().copied().min().unwrap_or(0);
        let greatest = offsets.iter().copied().max().unwrap_or(0);
        (least, greatest)
    }

    /// The wall clock the instant `at` is on.
    pub(crate) fn wall(&self, at: Timestamp) -> Option<DateTime> {
        match self {
            Self::Database(zone) => Some(zone.to_datetime(at)),
            Self::Defined(defined) => {
                let seconds = at.as_second();
                to_wall(seconds.saturating_add(defined.offset(seconds)))
            }
        }
    }
}

/// An offset from UTC as a `VTIMEZONE` writes one, `+0100`, `-0330` or
/// `+053045`, in seconds east of UTC; nothing where it is not one.
pub(crate) fn offset(value: &str) -> Option<i64> {
    let (negative, digits) = match value.as_bytes().first() {
        Some(b'+') => (false, value.get(1..)?),
        Some(b'-') => (true, value.get(1..)?),
        _ => return None,
    };
    if digits.len() != 4 && digits.len() != 6 {
        return None;
    }
    let part = |range: std::ops::Range<usize>| digits.get(range).and_then(number);
    let (hours, minutes) = (part(0..2)?, part(2..4)?);
    let seconds = if digits.len() == 6 { part(4..6)? } else { 0 };
    if hours > 23
        || minutes > 59
        || seconds > 59
        || negative && hours == 0 && minutes == 0 && seconds == 0
    {
        return None;
    }
    let total = i64::from(hours)
        .saturating_mul(3600)
        .saturating_add(i64::from(minutes).saturating_mul(60))
        .saturating_add(i64::from(seconds));
    Some(if negative {
        total.saturating_neg()
    } else {
        total
    })
}

/// The zones a calendar's `TZID`s name, each read once.
pub(crate) struct Zones<'a> {
    defined: BTreeMap<String, &'a Component>,
    lookup: &'a dyn Fn(&str) -> Option<TimeZone>,
    /// The days a defined zone's rules are walked through, from 1970.
    days: (i64, i64),
    read: BTreeMap<String, Zone>,
    pub(crate) cut_short: bool,
}

impl<'a> Zones<'a> {
    /// The zones of `calendar`, the caller's `lookup` for any it does not
    /// define, a defined zone's changes found from the day `first` to the
    /// day `last` (from 1970) and wherever its `DTSTART`s and `RDATE`s are.
    pub(crate) fn new(
        calendar: &'a Component,
        lookup: &'a dyn Fn(&str) -> Option<TimeZone>,
        first: i64,
        last: i64,
    ) -> Self {
        let mut defined = BTreeMap::new();
        for component in calendar.components() {
            if component.name() == TIME_ZONE
                && let Some(name) = component.find("TZID")
            {
                defined.entry(name.as_text()).or_insert(component);
            }
        }
        Self {
            defined,
            lookup,
            days: (first, last),
            read: BTreeMap::new(),
            cut_short: false,
        }
    }

    /// The zone `name` names, where it was [read](Self::reads).
    pub(crate) fn get(&self, name: &str) -> Option<&Zone> {
        self.read.get(name)
    }

    /// Reads the zone `name` names, and says whether the file or the caller
    /// knows it, the walks of a defined zone's rules taken from `budget`,
    /// which the expansion's own walks share.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where the file defines it and a part of the
    /// definition cannot be read, on the line of that part.
    pub(crate) fn reads(&mut self, name: &str, budget: &mut Budget) -> Result<bool, Error> {
        if !self.read.contains_key(name) {
            let zone = match self.defined.get(name) {
                Some(component) => {
                    let (transitions, cut_short) = defined(component, self.days, budget)?;
                    self.cut_short |= cut_short;
                    Zone::defined(transitions)
                }
                None => match (self.lookup)(name) {
                    Some(zone) => Zone::Database(zone),
                    None => return Ok(false),
                },
            };
            self.read.insert(name.to_owned(), zone);
        }
        Ok(true)
    }
}

/// The changes of offset a `VTIMEZONE` defines: each `STANDARD` and
/// `DAYLIGHT` observance's onsets, its `DTSTART`, its `RDATE`s and the
/// times its rules name from the day `days.0` to the day `days.1`, as
/// instants, sorted, each `RDATE` named and each rule walked within
/// `budget`. An onset is a wall clock read with the offset before it,
/// `TZOFFSETFROM`.
fn defined(
    component: &Component,
    days: (i64, i64),
    budget: &mut Budget,
) -> Result<(Vec<Transition>, bool), Error> {
    let mut transitions = Vec::new();
    let mut cut_short = false;
    for observance in component.components() {
        if observance.name() != "STANDARD" && observance.name() != "DAYLIGHT" {
            continue;
        }
        let refused = |property: &Property| Error::at(Kind::Value, property.place());
        let needed = |name: &str| {
            observance
                .find(name)
                .ok_or_else(|| Error::at(Kind::Value, observance.place()))
        };
        let start = needed("DTSTART")?;
        let from_property = needed("TZOFFSETFROM")?;
        let to_property = needed("TZOFFSETTO")?;
        let from = offset(from_property.value()).ok_or_else(|| refused(from_property))?;
        let to = offset(to_property.value()).ok_or_else(|| refused(to_property))?;
        let onset = |wall: DateTime| Transition {
            at: of_wall(wall).saturating_sub(from),
            from,
            to,
        };
        let Some(When::Floating(begins)) = When::read(start) else {
            return Err(refused(start));
        };
        transitions.push(onset(begins));
        'rdates: for property in observance.find_all("RDATE") {
            for value in property.value().split(',') {
                // Each is a time named, as an event's `RDATE` is: past what
                // the expansion may name, the rest of the observance's are
                // not, and the zone is cut short.
                if !budget.names() {
                    cut_short = true;
                    break 'rdates;
                }
                let kind = property.find_param("VALUE").map(Param::value);
                let when = match kind {
                    Some(kind) if kind.eq_ignore_ascii_case("PERIOD") => {
                        Period::read(value, None).map(|period| period.start().clone())
                    }
                    _ => When::read_value(value, kind, None),
                };
                transitions.push(match when {
                    Some(When::Floating(wall)) => onset(wall),
                    Some(When::Utc(moment)) => Transition {
                        at: moment.as_second(),
                        from,
                        to,
                    },
                    _ => return Err(refused(property)),
                });
            }
        }
        for property in observance.find_all("RRULE") {
            let rule = Rule::parse(property.value()).map_err(|_| refused(property))?;
            let past_until = |wall: DateTime| match rule.until() {
                Some(When::Utc(until)) => of_wall(wall).saturating_sub(from) > until.as_second(),
                Some(until) => wall > until.wall(),
                None => false,
            };
            let ends = Ends {
                // From a year before the first day, so that the offset in
                // force on it is among them. A rule of a count may have
                // ended long before, and its last change is the one in
                // force, so each of its changes is named.
                from: rule
                    .count()
                    .is_none()
                    .then(|| days.0.saturating_sub(366).saturating_mul(DAY)),
                last: days
                    .1
                    .saturating_add(1)
                    .saturating_mul(DAY)
                    .saturating_sub(1),
                past_until: &past_until,
            };
            let walked = walk(&rule, begins, &ends, budget);
            cut_short |= walked.cut_short;
            transitions.extend(walked.times.into_iter().map(onset));
        }
    }
    if transitions.is_empty() {
        // A zone with no observance says nothing of its offsets.
        return Err(Error::at(Kind::Value, component.place()));
    }
    transitions.sort_unstable();
    transitions.dedup_by_key(|transition| transition.at);
    Ok((transitions, cut_short))
}

#[cfg(test)]
mod tests;
