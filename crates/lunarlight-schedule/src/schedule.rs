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
        let began = self.zone.to_datetime(after);
        let mut from = began;
        loop {
            let wall = self.cron.next_wall(from)?;
            // The minute the first instant there is falls in begins before it,
            // at no instant, and is passed over as one that is past.
            let at = match instant(&self.zone, wall, Gap::Jump) {
                None if wall > began => return None,
                at => at,
            };
            // A minute reached no later than `after` is passed over: the one
            // `after` falls in, and a minute the clocks repeat, which is
            // reached first before `after` where `after` is in its second
            // pass, and does not fire again.
            if at.is_some_and(|at| at > after) {
                return at;
            }
            from = wall.checked_add(1.minute()).ok()?;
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
