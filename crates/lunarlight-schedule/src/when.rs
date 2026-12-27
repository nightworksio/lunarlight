//! When a job runs, whichever way its instants are named.

use std::iter::successors;

use jiff::Timestamp;

use crate::{Interval, Schedule};

/// When a job runs: at the instants a cron expression names on a zone's wall
/// clock, or every so many minutes whatever a clock on the wall says.
///
/// Either names the same instants in every process, so a host reads one as it
/// reads the other.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum When {
    /// A cron expression read in a zone.
    Cron(Schedule),
    /// Every so many minutes, counted from the Unix epoch.
    Every(Interval),
}

impl From<Schedule> for When {
    fn from(schedule: Schedule) -> Self {
        Self::Cron(schedule)
    }
}

impl From<Interval> for When {
    fn from(interval: Interval) -> Self {
        Self::Every(interval)
    }
}

impl When {
    /// The first instant after `after`, or nothing where there is none a
    /// schedule reads.
    #[must_use]
    pub fn next_after(&self, after: Timestamp) -> Option<Timestamp> {
        match self {
            Self::Cron(schedule) => schedule.next_after(after),
            Self::Every(interval) => interval.next_after(after),
        }
    }

    /// Every instant after `after`, in order, which a caller bounds.
    pub fn fires(&self, after: Timestamp) -> impl Iterator<Item = Timestamp> + '_ {
        successors(self.next_after(after), |at| self.next_after(*at))
    }
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;

    use super::*;
    use crate::Cron;

    #[test]
    fn a_schedule_and_an_interval_are_read_alike() {
        let after: Timestamp = "2026-01-01T00:50:00Z".parse().unwrap();
        let read = |when: &When| {
            let times: Vec<String> = when.fires(after).take(2).map(|at| at.to_string()).collect();
            let next = when.next_after(after).map(|at| at.to_string());
            assert_eq!(next.as_ref(), times.first());
            times
        };
        let seventh = Schedule::new(Cron::parse("*/7 * * * *").unwrap(), TimeZone::UTC);
        assert_eq!(
            read(&seventh.into()),
            ["2026-01-01T00:56:00Z", "2026-01-01T01:00:00Z"]
        );
        let seven = Interval::minutes(7).unwrap();
        let read = read(&seven.into());
        assert_eq!(read.len(), 2);
        assert_eq!(
            read.first(),
            seven.next_after(after).map(|at| at.to_string()).as_ref()
        );
    }
}
