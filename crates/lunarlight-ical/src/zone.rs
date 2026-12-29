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

use std::collections::BTreeMap;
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
    /// One a `VTIMEZONE` defines: each instant its offset changes at, with
    /// the offsets before and after.
    Defined(Arc<[Transition]>),
}

/// An instant a defined zone's offset changes at, in seconds from 1970,
/// with the offsets before and after, in seconds east of UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Transition {
    at: i64,
    from: i64,
    to: i64,
}

impl Zone {
    /// The offset at the instant `at`, in seconds from 1970.
    fn offset(transitions: &[Transition], at: i64) -> i64 {
        let after = transitions.partition_point(|transition| transition.at <= at);
        match after.checked_sub(1).and_then(|last| transitions.get(last)) {
            Some(transition) => transition.to,
            None => transitions.first().map_or(0, |first| first.from),
        }
    }

    /// The instant the wall clock `wall` stands for: the first where the
    /// clocks repeat it, and read with the offset from before the gap where
    /// they skip it, as RFC 5545 asks.
    pub(crate) fn instant(&self, wall: DateTime) -> Option<Timestamp> {
        let transitions = match self {
            Self::Database(zone) => return instant(zone, wall, Gap::Shift),
            Self::Defined(transitions) => transitions,
        };
        // Each change's offset is in force from it to the next change, and
        // the first one's offset before it until it. The clock is read with
        // each offset, and holds for an instant in the time that offset is
        // in force; one that holds for none is in a gap, where one change's
        // clocks before and after it both pass it by. Each change is looked
        // at once.
        let local = of_wall(wall);
        let first = transitions.first().map_or(0, |first| first.from);
        let before = Transition {
            at: i64::MIN,
            from: first,
            to: first,
        };
        let ends = transitions
            .iter()
            .map(|next| Some(next.at))
            .chain(std::iter::once(None));
        let mut found: Option<i64> = None;
        let mut gap: Option<&Transition> = None;
        for (change, end) in std::iter::once(&before).chain(transitions.iter()).zip(ends) {
            let at = local.saturating_sub(change.to);
            let after = at >= change.at;
            if after && end.is_none_or(|end| at < end) {
                found = Some(found.map_or(at, |found| found.min(at)));
            }
            if !after && local.saturating_sub(change.from) >= change.at {
                gap = gap.or(Some(change));
            }
        }
        let found = found.or_else(|| gap.map(|gap| local.saturating_sub(gap.from)))?;
        Timestamp::from_second(found).ok()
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
            Self::Defined(transitions) => {
                let first = transitions.partition_point(|transition| transition.at <= early);
                let last = transitions.partition_point(|transition| transition.at <= late);
                let near = transitions.get(first..last).unwrap_or_default();
                std::iter::once(Self::offset(transitions, early))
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
            Self::Defined(transitions) => {
                let seconds = at.as_second();
                to_wall(seconds.saturating_add(Self::offset(transitions, seconds)))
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

    /// The zone `name` names, or nothing where neither the file nor the
    /// caller knows it, the walks of a defined zone's rules taken from
    /// `budget`, which the expansion's own walks share.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where the file defines it and a part of the
    /// definition cannot be read, on the line of that part.
    pub(crate) fn get(&mut self, name: &str, budget: &mut Budget) -> Result<Option<&Zone>, Error> {
        if !self.read.contains_key(name) {
            let zone = match self.defined.get(name) {
                Some(component) => {
                    let (transitions, cut_short) = defined(component, self.days, budget)?;
                    self.cut_short |= cut_short;
                    Zone::Defined(transitions.into())
                }
                None => match (self.lookup)(name) {
                    Some(zone) => Zone::Database(zone),
                    None => return Ok(None),
                },
            };
            self.read.insert(name.to_owned(), zone);
        }
        Ok(self.read.get(name))
    }
}

/// The changes of offset a `VTIMEZONE` defines: each `STANDARD` and
/// `DAYLIGHT` observance's onsets, its `DTSTART`, its `RDATE`s and the
/// times its rules name from the day `days.0` to the day `days.1`, as
/// instants, sorted, its rules walked within `budget`. An onset is a wall
/// clock read with the offset before it, `TZOFFSETFROM`.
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
        let refused = |property: &Property| Error::at(Kind::Value, property.line());
        let needed = |name: &str| {
            observance
                .find(name)
                .ok_or_else(|| Error::at(Kind::Value, observance.line()))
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
        for property in observance.find_all("RDATE") {
            for value in property.value().split(',') {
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
        return Err(Error::at(Kind::Value, component.line()));
    }
    transitions.sort_unstable();
    transitions.dedup_by_key(|transition| transition.at);
    Ok((transitions, cut_short))
}

#[cfg(test)]
mod tests;
