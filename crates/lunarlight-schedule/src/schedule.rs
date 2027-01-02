//! When a schedule fires, read on the wall clock of a zone.

use std::iter::FusedIterator;

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use lunarlight_clock::Clock;

use crate::cron::Cron;
use crate::zone::{Gap, instant};

/// A [`Cron`] read in a zone: the instants it fires at.
///
/// The zone is carried with the expression rather than beside it, so nothing
/// can ask when a job runs without saying whose clock it runs by. A minute
/// the clocks skip fires at the instant they jump, once however many such
/// minutes the expression names, and a minute they repeat fires the first
/// time it is reached (see the crate's documentation).
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    /// When it fires, on a wall clock.
    cron: Cron,
    /// Whose wall clock.
    zone: TimeZone,
}

impl Schedule {
    /// `cron` read on `zone`'s wall clock.
    #[must_use]
    pub const fn new(cron: Cron, zone: TimeZone) -> Self {
        Self { cron, zone }
    }

    /// When it fires, on a wall clock.
    #[must_use]
    pub const fn cron(&self) -> &Cron {
        &self.cron
    }

    /// The zone it is read in.
    #[must_use]
    pub const fn zone(&self) -> &TimeZone {
        &self.zone
    }

    /// The first instant it fires at after `after`, or nothing where there is
    /// none before the end of the year 9999.
    ///
    /// The work is bounded whatever the expression: a minute is found field
    /// by field rather than tried one at a time.
    #[must_use]
    pub fn next_after(&self, after: Timestamp) -> Option<Timestamp> {
        let mut wall = self.zone.to_datetime(after);
        loop {
            // The minute `after` falls in has begun, or begins at no instant
            // where the first one there is falls in it, so the search is from
            // the minute after it.
            wall = self.cron.next_wall(wall.checked_add(1.minute()).ok()?)?;
            let at = instant(&self.zone, wall, Gap::Jump)?;
            // A minute the clocks repeat is reached first before `after`
            // where `after` is in its second pass, and does not fire again.
            if at.duration_since(after).is_positive() {
                return Some(at);
            }
        }
    }

    /// The first instant it fires at after `clock`'s now.
    #[must_use]
    pub fn next(&self, clock: &impl Clock) -> Option<Timestamp> {
        self.next_after(clock.now())
    }

    /// Every instant it fires at after `after`, in order. It ends only at the
    /// end of the year 9999, so a caller bounds it, with `take` or
    /// `take_while`.
    #[must_use]
    pub const fn fires(&self, after: Timestamp) -> Fires<'_> {
        Fires {
            schedule: self,
            after: Some(after),
        }
    }
}

/// The instants a [`Schedule`] fires at, after one, in order.
#[derive(Debug, Clone)]
pub struct Fires<'a> {
    /// What fires.
    schedule: &'a Schedule,
    /// The instant the next is after, or nothing once there is no next.
    after: Option<Timestamp>,
}

impl Iterator for Fires<'_> {
    type Item = Timestamp;

    fn next(&mut self) -> Option<Timestamp> {
        let next = self.schedule.next_after(self.after?);
        self.after = next;
        next
    }
}

impl FusedIterator for Fires<'_> {}

#[cfg(test)]
mod tests;
