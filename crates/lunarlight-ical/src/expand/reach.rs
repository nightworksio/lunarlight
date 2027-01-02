//! How far past its window an expansion reads the zones a file defines.
//!
//! A zone's changes are found before any time is placed by it, and no
//! further than asked for, while a time within the window may end long after
//! it, and one long after it may be moved into it. Each is placed by the
//! offset in force at its own instant, so the zone is read that far.

use std::sync::Arc;

use super::{DAY, nominal};
use crate::days::of_wall;
use crate::event::{Event, Range, Rdate};
use crate::value::{Duration, When};

/// The furthest past its window a zone is read, in seconds: a hundred years.
///
/// Programs write an event without an end as one that ends in the year 9999,
/// and a walk of a zone's rules that far is cut short, which would say that
/// the whole answer is. The end of such an event is read with the last offset
/// found.
const MOST_REACH: i64 = DAY.saturating_mul(36_525);

/// The seconds past a window that the times of `events` within it may reach:
/// the longest any of them lasts, or the furthest an override moves a time
/// and every later one earlier, as the wall clocks they are written in say.
pub(super) fn past_window<'a>(events: impl Iterator<Item = &'a Arc<Event>>) -> i64 {
    events
        .map(|event| lasts(event).max(moved_earlier(event)))
        .fold(0, i64::max)
        .min(MOST_REACH)
}

/// The longest a time of `event` lasts: as long as the event, or as the
/// longest stretch an `RDATE` of it gives.
fn lasts(event: &Event) -> i64 {
    let own = length(event.start(), event.end(), event.duration());
    event
        .rdates()
        .iter()
        .map(|rdate| match rdate {
            Rdate::At(_) => 0,
            Rdate::During(period) => length(Some(period.start()), period.end(), period.duration()),
        })
        .fold(own, i64::max)
}

/// The seconds from `start` to `end` on their wall clocks, or those of
/// `duration` where there is no end.
fn length(start: Option<&When>, end: Option<&When>, duration: Option<Duration>) -> i64 {
    match (start, end) {
        (Some(start), Some(end)) => apart(start, end),
        _ => duration.map_or(0, |duration| nominal(duration).longest()),
    }
}

/// How much earlier `event` moves a time and every later one, where it is an
/// override that does.
fn moved_earlier(event: &Event) -> i64 {
    match (event.start(), event.recurrence_id()) {
        (Some(start), Some((id, Range::ThisAndFuture))) => apart(start, id),
        _ => 0,
    }
}

/// The seconds from `earlier` to `later` on their wall clocks.
fn apart(earlier: &When, later: &When) -> i64 {
    of_wall(later.wall()).saturating_sub(of_wall(earlier.wall()))
}

#[cfg(test)]
mod tests;
