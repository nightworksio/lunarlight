//! `Lunarlight\Schedule\Interval`: a number of minutes, and the instants that
//! many apart.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::ScheduleError;
use super::fires::{Fires, Firing};
use crate::time;

/// An instant every so many minutes: each that is a whole number of them after
/// 1 January 1970 at midnight in UTC, so that every process names the same
/// ones.
///
/// It is for what a cron expression cannot say, whose steps start over each
/// hour, and it reads no wall clock: a time of day is a `Schedule`'s.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Interval")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Interval(lunarlight_schedule::Interval);

#[php_impl]
impl Interval {
    /// The most minutes between two instants: those of 365 days.
    const MOST_MINUTES: i64 = 525_600;

    /// An instant every `minutes` minutes.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` where that is less than one, or more than
    /// `MOST_MINUTES`.
    pub fn __construct(minutes: i64) -> Result<Self, PhpException> {
        // What a `u32` does not hold is past the bounds on the side of none.
        lunarlight_schedule::Interval::minutes(u32::try_from(minutes).unwrap_or(0))
            .map(Self)
            .map_err(ScheduleError::thrown)
    }

    /// How many minutes are between two instants.
    #[php(getter)]
    pub fn get_minutes(&self) -> i64 {
        i64::from(self.0.in_minutes())
    }

    /// The first instant after `after`, or none past the last the engine
    /// holds, in the year 9999.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `after` is no date, or is outside the years the
    /// engine reads.
    pub fn next_after(&self, after: &Zval) -> Result<Option<Zval>, PhpException> {
        let next = self.0.next_after(time::given(after)?);
        next.map(time::date).transpose()
    }

    /// The first instant after `clock`'s now, a `Lunarlight\Clock\Clock` or a
    /// PSR-20 clock, or PHP's own where none is given.
    ///
    /// # Errors
    ///
    /// As `Schedule::next()`.
    pub fn next(&self, clock: Option<&Zval>) -> Result<Option<Zval>, PhpException> {
        let next = self.0.next_after(time::told(clock)?);
        next.map(time::date).transpose()
    }

    /// Every instant after `after`, in order, each as it is reached. It ends
    /// only in the year 9999, so a caller bounds it.
    ///
    /// # Errors
    ///
    /// As `nextAfter()`.
    pub fn fires(&self, after: &Zval) -> Result<Fires, PhpException> {
        Ok(Fires::of(Firing::Interval(self.0), time::given(after)?))
    }
}
