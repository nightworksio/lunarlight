//! What answering a query has cost, held to what it may.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_clock::{Clock, Timestamp, later};

use crate::answer::Cost;
use crate::error::Kind;
use crate::limits::Limits;

/// How much work of expressions is left, which everything that asks one for a
/// query shares: the store asks them of its series, and the engine of what
/// it relabels.
#[derive(Debug, Clone)]
pub(crate) struct Work(Arc<AtomicUsize>);

impl Work {
    /// As much as `most`.
    pub(crate) fn new(most: usize) -> Self {
        Self(Arc::new(AtomicUsize::new(most)))
    }

    /// Takes `count` from what is left, before it is done. Whether there was
    /// as much.
    pub(crate) fn takes(&self, count: usize) -> bool {
        let order = Ordering::Relaxed;
        self.0
            .try_update(order, order, |left| left.checked_sub(count))
            .is_ok()
    }

    /// How much is left.
    fn left(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// How much of a query's limits is left.
pub(crate) struct Meter<'c> {
    clock: &'c dyn Clock,
    /// When the query has taken too long.
    until: Timestamp,
    limits: Limits,
    samples: usize,
    reads: usize,
    work: Work,
}

impl<'c> Meter<'c> {
    /// A query that starts at this moment of `clock`.
    pub(crate) fn new(clock: &'c dyn Clock, limits: Limits) -> Self {
        Self {
            clock,
            until: later(clock.now(), limits.most_time()),
            limits,
            samples: limits.most_samples(),
            reads: limits.most_reads(),
            work: Work::new(limits.most_work()),
        }
    }

    /// How many samples are left.
    pub(crate) const fn left(&self) -> usize {
        self.samples
    }

    /// Takes `count` samples from what is left, before there is room made
    /// for them.
    pub(crate) fn samples(&mut self, count: usize) -> Result<(), Kind> {
        let most = self.limits.most_samples();
        self.samples = self
            .samples
            .checked_sub(count)
            .ok_or(Kind::TooManySamples { most })?;
        Ok(())
    }

    /// Takes a sample for each of `steps` of each of `series`.
    pub(crate) fn grid(&mut self, series: usize, steps: usize) -> Result<(), Kind> {
        self.samples(series.saturating_mul(steps))
    }

    /// Takes what a text of `bytes` bytes is worth in samples, before it is
    /// put together.
    pub(crate) fn text(&mut self, bytes: usize) -> Result<(), Kind> {
        /// How many bytes a sample is: its moment and its value.
        const SAMPLE: usize = 16;
        self.samples(bytes.div_ceil(SAMPLE))
    }

    /// Takes `count` samples looked at from what is left, before they are.
    pub(crate) fn reads(&mut self, count: usize) -> Result<(), Kind> {
        let most = self.limits.most_reads();
        self.reads = self
            .reads
            .checked_sub(count)
            .ok_or(Kind::TooManyReads { most })?;
        Ok(())
    }

    /// The work that is left, for a store to take from.
    pub(crate) fn shared(&self) -> Work {
        self.work.clone()
    }

    /// Takes `count` of work from what is left, before it is done.
    pub(crate) fn work(&self, count: usize) -> Result<(), Kind> {
        let most = self.limits.most_work();
        if self.work.takes(count) {
            Ok(())
        } else {
            Err(Kind::TooMuchWork { most })
        }
    }

    /// What was taken so far.
    pub(crate) fn cost(&self) -> Cost {
        let limits = self.limits;
        Cost {
            samples: limits.most_samples().saturating_sub(self.samples),
            reads: limits.most_reads().saturating_sub(self.reads),
            work: limits.most_work().saturating_sub(self.work.left()),
        }
    }

    /// That there is time left.
    pub(crate) fn time(&self) -> Result<(), Kind> {
        if self.clock.now() > self.until {
            return Err(Kind::TimedOut);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_testkit::StoppedClock;

    use super::*;

    #[test]
    fn a_meter_gives_no_more_than_there_is() {
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
        let limits = Limits::new().samples(10).reads(3);
        let mut meter = Meter::new(&clock, limits);
        assert_eq!(meter.grid(2, 3), Ok(()));
        assert_eq!(meter.left(), 4);
        assert_eq!(meter.samples(5), Err(Kind::TooManySamples { most: 10 }));
        assert_eq!(meter.samples(2), Ok(()));
        assert_eq!(meter.text(17), Ok(()));
        assert_eq!(meter.left(), 0);
        assert_eq!(meter.reads(3), Ok(()));
        assert_eq!(meter.reads(1), Err(Kind::TooManyReads { most: 3 }));
        let cost = Cost {
            samples: 10,
            reads: 3,
            work: 0,
        };
        assert_eq!(meter.cost(), cost);
        assert_eq!(
            meter.grid(usize::MAX, 2),
            Err(Kind::TooManySamples { most: 10 })
        );
    }

    #[test]
    fn work_is_taken_from_what_everybody_shares() {
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
        let meter = Meter::new(&clock, Limits::new().work(5));
        let store = meter.shared();
        assert!(store.takes(3));
        assert_eq!(meter.work(3), Err(Kind::TooMuchWork { most: 5 }));
        assert_eq!(meter.work(2), Ok(()));
        assert!(!store.clone().takes(1));
        assert_eq!(meter.cost().work, 5);
        assert!(store.takes(0));
    }

    #[test]
    fn a_meter_runs_until_its_time_is_over() {
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
        let meter = Meter::new(&clock, Limits::new().time(Duration::from_secs(2)));
        clock.advance(Duration::from_secs(2));
        assert_eq!(meter.time(), Ok(()));
        clock.advance(Duration::from_millis(1));
        assert_eq!(meter.time(), Err(Kind::TimedOut));
    }
}
