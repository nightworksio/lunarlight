//! An instant every so many minutes, whatever a wall clock says.

use std::iter::successors;

use jiff::Timestamp;
use lunarlight_clock::Clock;

use crate::Error;

/// The seconds of a minute.
const MINUTE: i64 = 60;

/// An instant every so many minutes: each that is a whole number of them
/// after the Unix epoch, 1 January 1970 at midnight in UTC.
///
/// The instants are counted from the epoch and not from when a program
/// started, so two processes, and one before and after a restart, name the
/// same ones. Every quarter of an hour is on the hour, and at 15, 30 and 45
/// past it.
///
/// It is for what a cron expression cannot say. `*/7` in a minute field starts
/// over each hour, so its last wait is four minutes; every seven minutes here
/// is seven, always. It counts minutes that pass and reads no wall clock, so
/// one of a day is at another hour once the clocks change: a time of day is a
/// [`Schedule`](crate::Schedule)'s.
///
/// ```
/// use jiff::Timestamp;
/// use lunarlight_schedule::Interval;
///
/// let every = Interval::minutes(90)?;
/// let after: Timestamp = "2026-01-01T00:10:00Z".parse()?;
/// let times: Vec<Timestamp> = every.fires(after).take(2).collect();
/// let expected: [Timestamp; 2] =
///     ["2026-01-01T01:30:00Z".parse()?, "2026-01-01T03:00:00Z".parse()?];
/// assert_eq!(times, expected);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval(u32);

impl Interval {
    /// The most minutes between two instants: those of 365 days. What comes
    /// round less often than that is a date, which a calendar names.
    pub const MOST_MINUTES: u32 = 525_600;

    /// An instant every `minutes` minutes. A minute is the least, the finest
    /// any host's trigger fires.
    ///
    /// # Errors
    ///
    /// [`Error::Interval`] where that is none, or more than
    /// [`MOST_MINUTES`](Self::MOST_MINUTES).
    pub const fn minutes(minutes: u32) -> Result<Self, Error> {
        if minutes == 0 || minutes > Self::MOST_MINUTES {
            return Err(Error::Interval);
        }
        Ok(Self(minutes))
    }

    /// How many minutes are between two instants.
    #[must_use]
    pub const fn in_minutes(self) -> u32 {
        self.0
    }

    /// The first instant after `after`, or nothing where there is none before
    /// the last `jiff` holds, on 30 December 9999.
    #[must_use]
    pub fn next_after(self, after: Timestamp) -> Option<Timestamp> {
        let every = i64::from(self.0).checked_mul(MINUTE)?;
        // Before the epoch, the part of a second counts back from the next.
        let second = after
            .as_second()
            .checked_sub(i64::from(after.subsec_nanosecond() < 0))?;
        let passed = second.checked_div_euclid(every)?;
        let next = passed.checked_add(1)?.checked_mul(every)?;
        Timestamp::from_second(next).ok()
    }

    /// The first instant after `clock`'s now.
    #[must_use]
    pub fn next(self, clock: &impl Clock) -> Option<Timestamp> {
        self.next_after(clock.now())
    }

    /// Every instant after `after`, in order. It ends only at the last instant
    /// `jiff` holds, so a caller bounds it, with `take` or `take_while`.
    pub fn fires(self, after: Timestamp) -> impl Iterator<Item = Timestamp> + use<> {
        successors(self.next_after(after), move |at| self.next_after(*at))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::StoppedClock;

    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn every(minutes: u32) -> Interval {
        Interval::minutes(minutes).unwrap()
    }

    #[test]
    fn an_interval_is_a_minute_to_a_year() {
        for refused in [0, 525_601, u32::MAX] {
            assert_eq!(Interval::minutes(refused), Err(Error::Interval));
        }
        assert_eq!(every(1).in_minutes(), 1);
        assert_eq!(every(525_600).in_minutes(), Interval::MOST_MINUTES);
    }

    #[test]
    fn the_next_is_after_the_instant_and_never_it() {
        let quarter = every(15);
        let half = at("2026-01-01T00:30:00Z");
        assert_eq!(
            quarter.next_after(at("2026-01-01T00:29:59.999Z")),
            Some(half)
        );
        assert_eq!(quarter.next_after(half), Some(at("2026-01-01T00:45:00Z")));
        let clock = StoppedClock::at(half);
        assert_eq!(quarter.next(&clock), Some(at("2026-01-01T00:45:00Z")));
    }

    #[test]
    fn before_the_epoch_the_instants_are_counted_from_it_too() {
        let every = every(7);
        let epoch = Timestamp::UNIX_EPOCH;
        assert_eq!(every.next_after(at("1969-12-31T23:59:59.5Z")), Some(epoch));
        let before = at("1969-12-31T23:53:00Z");
        assert_eq!(every.next_after(at("1969-12-31T23:52:59.5Z")), Some(before));
        assert_eq!(every.next_after(before), Some(epoch));
    }

    #[test]
    fn there_is_none_past_the_last_instant() {
        let last = at("9999-12-30T22:00:00Z");
        assert_eq!(every(1).next_after(last), None);
        assert_eq!(every(1).next_after(at("9999-12-30T21:59:00Z")), Some(last));
        assert_eq!(every(1).fires(last).count(), 0);
        assert_eq!(every(1).fires(at("9999-12-30T21:58:30Z")).count(), 2);
    }
}
