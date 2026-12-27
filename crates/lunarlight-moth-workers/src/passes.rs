//! The passes of a run over what its version of the Worker cannot read, as the
//! platform keeps each: the instant it was made at and how many went before.
//!
//! The platform tells no run that another version went on with the instance.
//! But a run that comes back long after its last wait was over was not the one
//! that ran it since, so its waits start from the first again.

use std::time::Duration;

use lunarlight_workflow::Backoff;

/// How long after a wait is over a run is taken to have come from it: an hour,
/// beyond what the platform is late by where it runs many instances.
const LATE: Duration = Duration::from_hours(1);

/// The instant a clock tells as `millis` milliseconds since the Unix epoch,
/// and the epoch itself where it tells one before.
pub(crate) fn since_epoch(millis: i64) -> Duration {
    Duration::from_millis(u64::try_from(millis).unwrap_or_default())
}

/// One pass over what cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pass {
    /// The instant it was made at, since the Unix epoch.
    at: Duration,
    /// How many passes in a row went before it.
    before: u32,
    /// How long it waits after, whatever a version that reads it back would
    /// choose.
    wait: Duration,
}

impl Pass {
    /// The pass at `now` after `last`, which waits as `waits` says.
    pub(crate) fn after(last: Option<Self>, now: Duration, waits: &Backoff) -> Self {
        let in_a_row = last.filter(|last| {
            let until = last.at.saturating_add(last.wait);
            now <= until.saturating_add(LATE)
        });
        let before = in_a_row.map_or(0, |last| last.before.saturating_add(1));
        Self {
            at: now,
            before,
            wait: waits.wait(before, None),
        }
    }

    /// The wait after it.
    pub(crate) const fn wait(&self) -> Duration {
        self.wait
    }

    /// Its number, the first being 1.
    pub(crate) const fn number(&self) -> u32 {
        self.before.saturating_add(1)
    }

    /// The text a step of the platform's keeps it as.
    pub(crate) fn written(&self) -> String {
        format!(
            "{} {} {}",
            self.at.as_millis(),
            self.before,
            self.wait.as_millis()
        )
    }

    /// The pass `text` keeps: one long ago that waits an hour where it keeps
    /// none, so that the instance waits on whatever is found there.
    pub(crate) fn read(text: &str) -> Self {
        let read = || {
            let (at, rest) = text.split_once(' ')?;
            let (before, wait) = rest.split_once(' ')?;
            Some(Self {
                at: Duration::from_millis(at.parse().ok()?),
                before: before.parse().ok()?,
                wait: Duration::from_millis(wait.parse().ok()?),
            })
        };
        read().unwrap_or(Self {
            at: Duration::ZERO,
            before: 0,
            wait: LATE,
        })
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_workflow::Workflows;

    use super::*;

    const WAITS: Backoff = Workflows::UNREAD;

    #[test]
    fn an_instant_is_told_in_milliseconds_and_none_is_before_the_epoch() {
        assert_eq!(since_epoch(1_500), Duration::from_millis(1_500));
        assert_eq!(since_epoch(-1), Duration::ZERO);
    }

    #[test]
    fn passes_in_a_row_wait_longer_each_time_and_have_no_last() {
        let mut now = Duration::from_mins(5);
        let mut pass = Pass::after(None, now, &WAITS);
        for number in 1..=40 {
            assert_eq!(pass.number(), number);
            assert_eq!(pass.wait(), WAITS.wait(number - 1, None));
            now += pass.wait();
            pass = Pass::after(Some(pass), now, &WAITS);
        }
        assert_eq!(pass.wait(), Duration::from_hours(6));
    }

    #[test]
    fn a_pass_long_after_the_last_wait_is_the_first_again() {
        let third = Pass {
            at: Duration::from_mins(10),
            before: 2,
            wait: Duration::from_mins(4),
        };
        // Its wait of four minutes was over at the fourteenth.
        let late = Duration::from_mins(74);
        let later = late + Duration::from_millis(1);
        assert_eq!(Pass::after(Some(third), late, &WAITS).number(), 4);
        let first = Pass::after(Some(third), later, &WAITS);
        assert_eq!((first.number(), first.at), (1, later));
        assert_eq!(first.wait(), Duration::from_mins(1));
    }

    #[test]
    fn a_pass_is_read_back_as_it_was_written_and_anything_else_as_one_long_ago() {
        let pass = Pass {
            at: Duration::from_millis(17),
            before: 3,
            wait: Duration::from_millis(500),
        };
        assert_eq!(pass.written(), "17 3 500");
        assert_eq!(Pass::read("17 3 500"), pass);
        for other in ["", "17", "17 3", "x 3 500", "17 x 500", "17 3 x"] {
            let read = Pass::read(other);
            assert_eq!((read.at, read.number()), (Duration::ZERO, 1), "{other}");
            assert_eq!(read.wait(), Duration::from_hours(1));
        }
    }
}
