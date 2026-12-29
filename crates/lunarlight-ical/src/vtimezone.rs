//! A `VTIMEZONE` written from the zone database, so that a reader that
//! does not have the zone, or has older rules for it, reads the file's
//! times as its writer meant them.
//!
//! A zone's rules change, and a rule written as an `RRULE` says what the
//! clocks will do for ever, which the database only says until the next
//! change of law. So each change of offset in the years asked for is
//! written as the instant it happened at: one observance for each offset
//! the clocks go to from each one, its first onset its `DTSTART` and the
//! rest its `RDATE`s, and before them all an observance of the offset in
//! force when the years begin. A time past the years is read with the last
//! offset written.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::{Offset, TimeZone};

use crate::error::{Error, Kind};
use crate::tree::{Component, Property};
use crate::value::When;
use crate::write::listed;
use crate::zone::TIME_ZONE;

/// The `VTIMEZONE` of `zone`, named `name`, for the years `years`: every
/// change of its offset from the start of the first to the end of the last.
///
/// # Errors
///
/// [`Kind::Year`] where a year is outside 0 to 9999.
pub fn time_zone(
    name: &str,
    zone: &TimeZone,
    years: RangeInclusive<i16>,
) -> Result<Component, Error> {
    let refused = || Error::whole(Kind::Year);
    let (first, last) = (*years.start(), *years.end());
    if !(0..=9999).contains(&first) || !(0..=9999).contains(&last) {
        return Err(refused());
    }
    let (first, last) = (first.min(last), first.max(last));
    let begins = Date::new(first, 1, 1)
        .map_err(|_| refused())?
        .to_datetime(jiff::civil::Time::midnight());
    let from = Offset::UTC.to_timestamp(begins).map_err(|_| refused())?;
    let until = match last
        .checked_add(1)
        .and_then(|next| Date::new(next, 1, 1).ok())
    {
        Some(next) => Offset::UTC
            .to_timestamp(next.to_datetime(jiff::civil::Time::midnight()))
            .unwrap_or(Timestamp::MAX),
        None => Timestamp::MAX,
    };
    let initial = zone.to_offset(from);
    let mut offset = initial;
    // Each kind of change, from one offset to another, in the order of the
    // first of each: the wall it first happened at, and those it happened
    // at again. A wall is read with the offset the change is from, which
    // jiff holds every instant in range of a wall with.
    let mut changes: Vec<((i64, i64), DateTime, Vec<DateTime>)> = Vec::new();
    for transition in zone.following(from) {
        if transition.timestamp() >= until {
            break;
        }
        let to = transition.offset();
        // A change of name alone, or of daylight saving time alone, is no
        // change of the clocks.
        if to == offset {
            continue;
        }
        let wall = offset.to_datetime(transition.timestamp());
        let kind = (i64::from(offset.seconds()), i64::from(to.seconds()));
        match changes.iter_mut().find(|(each, ..)| *each == kind) {
            Some((_, _, again)) => again.push(wall),
            None => changes.push((kind, wall, Vec::new())),
        }
        offset = to;
    }
    let initial = i64::from(initial.seconds());
    let mut component = Component::new(TIME_ZONE).with_property(Property::text("TZID", name));
    component = component.with_component(observance(begins, initial, initial, &[])?);
    for ((from, to), onset, again) in changes {
        component = component.with_component(observance(onset, from, to, &again)?);
    }
    Ok(component)
}

/// An observance: from the offset `from` to `to`, first at `onset` and
/// again at each of `again`, each a wall clock read with `from`. A change
/// that puts the clocks forward is `DAYLIGHT`, and any other `STANDARD`,
/// as the offsets alone say it the same in every database. The times again
/// are written at most [`MOST_VALUES_OF_A_PROPERTY`](crate::MOST_VALUES_OF_A_PROPERTY)
/// to an `RDATE`, so that no line passes the one a reader reads.
fn observance(onset: DateTime, from: i64, to: i64, again: &[DateTime]) -> Result<Component, Error> {
    let refused = || Error::whole(Kind::Year);
    let name = if to > from { "DAYLIGHT" } else { "STANDARD" };
    let written = |wall: DateTime| {
        When::Floating(wall)
            .property("DTSTART")
            .map(|property| property.value().to_owned())
            .ok_or_else(refused)
    };
    let mut component = Component::new(name)
        .with_property(Property::raw("DTSTART", &written(onset)?))
        .with_property(Property::raw("TZOFFSETFROM", &offset_written(from)))
        .with_property(Property::raw("TZOFFSETTO", &offset_written(to)));
    let walls = again
        .iter()
        .map(|wall| written(*wall))
        .collect::<Result<Vec<_>, _>>()?;
    for list in listed(&walls) {
        component = component.with_property(Property::raw("RDATE", &list));
    }
    Ok(component)
}

/// An offset as a `VTIMEZONE` writes it: `+0100`, `-0330`, or `+002032`
/// where it has seconds.
pub(crate) fn offset_written(offset: i64) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let total = offset.unsigned_abs();
    let (hours, minutes, seconds) = (total / 3600, total % 3600 / 60, total % 60);
    if seconds == 0 {
        format!("{sign}{hours:02}{minutes:02}")
    } else {
        format!("{sign}{hours:02}{minutes:02}{seconds:02}")
    }
}

/// The years each zone `TZID`s name in `calendar`'s events, by name: from
/// the earliest year a time in it is written in to the latest, the `UNTIL`
/// of a rule whose start is in it among them.
pub(crate) fn years_named(calendar: &Component) -> BTreeMap<String, (i16, i16)> {
    let mut years: BTreeMap<String, (i16, i16)> = BTreeMap::new();
    let mut add = |zone: &str, year: i16| {
        let span = years.entry(zone.to_owned()).or_insert((year, year));
        *span = (span.0.min(year), span.1.max(year));
    };
    for component in calendar.components() {
        if component.name() != crate::event::EVENT {
            continue;
        }
        let start_zone = component
            .find("DTSTART")
            .and_then(|start| start.find_param("TZID"))
            .map(|zone| zone.value().to_owned());
        for property in component.properties() {
            if property.name() == "RRULE"
                && let Some(zone) = &start_zone
                && let Some(until) = crate::rule::Rule::parse(property.value())
                    .ok()
                    .and_then(|rule| rule.until().map(When::wall))
            {
                add(zone, until.year());
            }
            let Some(zone) = property.find_param("TZID") else {
                continue;
            };
            for value in property.value().split(['/', ',']) {
                if let Some(when) = When::read_value(value, Some("DATE-TIME"), None) {
                    add(zone.value(), when.wall().year());
                }
            }
        }
    }
    years
}

#[cfg(test)]
mod tests;
