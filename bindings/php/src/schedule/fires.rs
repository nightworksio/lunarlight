//! `Lunarlight\Schedule\Schedule` and `Fires`: a `Cron` read in a zone, and the
//! instants it or an `Interval` fires at, one after another.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ce;
use jiff::Timestamp;

use super::{Cron, Gap, Wall, never_made, zoned};
use crate::time;

/// A `Cron` read in a zone, by its name in the time zone database: the
/// instants it fires at.
///
/// The zone is carried with the expression, so nothing can ask when a job
/// runs without saying whose clock it runs by. A minute the clocks skip
/// fires at the instant they jump, once however many such minutes the
/// expression names, and a minute they repeat fires the first time it is
/// reached.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Schedule")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Schedule {
    schedule: lunarlight_schedule::Schedule,
    zone: String,
}

#[php_impl]
impl Schedule {
    /// `cron` read on `zone`'s wall clock.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the time zone database names no such zone.
    pub fn __construct(cron: &Cron, zone: &str) -> Result<Self, PhpException> {
        Ok(Self {
            schedule: lunarlight_schedule::Schedule::new(cron.0, zoned(zone)?),
            zone: zone.to_owned(),
        })
    }

    /// When it fires, on a wall clock.
    #[php(getter)]
    pub fn get_cron(&self) -> Cron {
        Cron(*self.schedule.cron())
    }

    /// The zone it is read in, as it was named.
    #[php(getter)]
    pub fn get_zone(&self) -> String {
        self.zone.clone()
    }

    /// The first instant it fires at after `after`, or none before the end
    /// of the year 9999.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `after` is no date, or is outside the years the
    /// engine reads.
    pub fn next_after(&self, after: &Zval) -> Result<Option<Zval>, PhpException> {
        let next = self.schedule.next_after(time::given(after)?);
        next.map(time::date).transpose()
    }

    /// The first instant it fires at after `clock`'s now, a
    /// `Lunarlight\Clock\Clock` or a PSR-20 clock, or PHP's own where none
    /// is given.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither or its `now()` answers no
    /// date, and what its `now()` throws, as it is.
    pub fn next(&self, clock: Option<&Zval>) -> Result<Option<Zval>, PhpException> {
        let next = self.schedule.next_after(time::told(clock)?);
        next.map(time::date).transpose()
    }

    /// Every instant it fires at after `after`, in order, each as it is
    /// reached. It ends only at the end of the year 9999, so a caller
    /// bounds it.
    ///
    /// # Errors
    ///
    /// As `nextAfter()`.
    pub fn fires(&self, after: &Zval) -> Result<Fires, PhpException> {
        let firing = Firing::Schedule(self.schedule.clone());
        Ok(Fires::of(firing, time::given(after)?))
    }

    /// The instant `wall` stands for in `zone`, a time the clocks skip read
    /// as `gap` says, and one they repeat the first time it is reached; or
    /// none where it is past the instants the engine holds.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the time zone database names no such zone, and
    /// whatever PHP throws while it makes the date.
    pub fn instant(zone: &str, wall: &Wall, gap: Gap) -> Result<Option<Zval>, PhpException> {
        let at = lunarlight_schedule::instant(&zoned(zone)?, wall.0, gap.read());
        at.map(time::date).transpose()
    }

    /// The second `at` falls in on `zone`'s wall clock.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the time zone database names no such zone, and
    /// a `TypeError` where `at` is no date, or is outside the years the
    /// engine reads.
    pub fn wall_of(zone: &str, at: &Zval) -> Result<Wall, PhpException> {
        let wall = zoned(zone)?.to_datetime(time::given(at)?);
        // The second it falls in: a wall clock counts no part of one.
        Ok(Wall(
            wall.with().subsec_nanosecond(0).build().unwrap_or(wall),
        ))
    }
}

/// What names the instants a walk goes over.
pub(super) enum Firing {
    Schedule(lunarlight_schedule::Schedule),
    Interval(lunarlight_schedule::Interval),
}

impl Firing {
    fn next_after(&self, after: Timestamp) -> Option<Timestamp> {
        match self {
            Self::Schedule(schedule) => schedule.next_after(after),
            Self::Interval(interval) => interval.next_after(after),
        }
    }
}

/// The instants a `Schedule` or an `Interval` fires at after one, in order,
/// each found as `foreach` reaches it, and found again from the first where it
/// starts over. It ends only at the end of the year 9999. Only their `fires()`
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Fires")]
#[php(implements(ce = ce::iterator, stub = "\\Iterator"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Fires {
    firing: Firing,
    first: Option<Timestamp>,
    at: Option<Timestamp>,
    count: i64,
}

impl Fires {
    /// The walk over what `firing` names after `after`.
    pub(super) fn of(firing: Firing, after: Timestamp) -> Self {
        let first = firing.next_after(after);
        Self {
            firing,
            first,
            at: first,
            count: 0,
        }
    }
}

#[php_impl]
impl Fires {
    /// Refuses to make one: only what fires does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always an `Error`.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The instant it is at, or `null` past the last.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    pub fn current(&self) -> Result<Option<Zval>, PhpException> {
        self.at.map(time::date).transpose()
    }

    /// How many instants came before the one it is at, from 0.
    pub fn key(&self) -> i64 {
        self.count
    }

    /// On to the next instant.
    pub fn next(&mut self) {
        self.at = self.at.and_then(|at| self.firing.next_after(at));
        self.count = self.count.saturating_add(1);
    }

    /// Back to the first instant.
    pub fn rewind(&mut self) {
        self.at = self.first;
        self.count = 0;
    }

    /// Whether it is at an instant, and not past the last.
    pub fn valid(&self) -> bool {
        self.at.is_some()
    }
}
