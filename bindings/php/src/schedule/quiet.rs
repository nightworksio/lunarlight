//! `Lunarlight\Schedule\Quiet` and `Stretch`: the hours someone does not
//! want to be woken in, every day, and one stretch of them.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::Timestamp;

use super::{ScheduleError, never_made, zoned};
use crate::time;

/// One stretch of a window, as instants: from its start, which it holds,
/// to its end, which it does not.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Stretch")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Stretch {
    start: Timestamp,
    end: Timestamp,
}

#[php_impl]
impl Stretch {
    /// The stretch from `start` to `end`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where either is no date, or is outside the years the
    /// engine reads.
    pub fn __construct(start: &Zval, end: &Zval) -> Result<Self, PhpException> {
        Ok(Self {
            start: time::given(start)?,
            end: time::given(end)?,
        })
    }

    /// The first instant inside it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_start(&self) -> Result<Zval, PhpException> {
        time::date(self.start)
    }

    /// The first instant after it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it makes the date.
    #[php(getter)]
    pub fn get_end(&self) -> Result<Zval, PhpException> {
        time::date(self.end)
    }

    /// Whether `moment` is inside it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `moment` is no date, or is outside the years the
    /// engine reads.
    pub fn holds(&self, moment: &Zval) -> Result<bool, PhpException> {
        let moment = time::given(moment)?;
        Ok(self.start <= moment && moment < self.end)
    }
}

impl Stretch {
    /// The crate's stretch, as PHP holds it.
    pub(super) const fn of(stretch: lunarlight_schedule::Stretch) -> Self {
        Self {
            start: stretch.start(),
            end: stretch.end(),
        }
    }
}

/// A window someone asked not to be disturbed in: from one time of day to
/// another, every day, read in their zone, as the crate reads it. A window
/// whose end is before its start crosses midnight: `22:00-07:00` is one
/// stretch, not two. Whether something is urgent enough to go anyway is the
/// caller's answer, so a quiet hour never swallows an emergency. Only
/// `parse()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Quiet")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Quiet {
    quiet: lunarlight_schedule::Quiet,
    zone: String,
}

#[php_impl]
impl Quiet {
    /// Refuses to make one: only `parse()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always an `Error`.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The window `text` describes, as `HH:MM-HH:MM`, read in `zone`, a
    /// name of the time zone database. An hour may be one digit; a minute
    /// is two.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` that says why it is no window, and a `ValueError`
    /// where the time zone database names no such zone.
    #[php(sensitive(text))]
    pub fn parse(text: &str, zone: &str) -> Result<Self, PhpException> {
        let read = lunarlight_schedule::Quiet::parse(text, zoned(zone)?);
        let quiet = read.map_err(ScheduleError::thrown)?;
        Ok(Self {
            quiet,
            zone: zone.to_owned(),
        })
    }

    /// When it starts, in minutes from midnight.
    #[php(getter)]
    pub fn get_from(&self) -> i64 {
        i64::from(self.quiet.from())
    }

    /// When it ends, in minutes from midnight.
    #[php(getter)]
    pub fn get_to(&self) -> i64 {
        i64::from(self.quiet.to())
    }

    /// The zone the two times of day are read in, as it was named.
    #[php(getter)]
    pub fn get_zone(&self) -> String {
        self.zone.clone()
    }

    /// The first stretch of the window that ends after `after`: the one
    /// `after` is inside, or else the next; none before the end of the
    /// year 9999. A time of day the clocks skip happens at the instant they
    /// jump, and one they repeat the first time it is reached.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `after` is no date, or is outside the years the
    /// engine reads.
    pub fn stretch(&self, after: &Zval) -> Result<Option<Stretch>, PhpException> {
        let after = time::given(after)?;
        Ok(self.quiet.stretch(after).map(Stretch::of))
    }

    /// Whether `moment` is inside the window.
    ///
    /// # Errors
    ///
    /// As `stretch()`.
    pub fn holds(&self, moment: &Zval) -> Result<bool, PhpException> {
        Ok(self.quiet.holds(time::given(moment)?))
    }

    /// Whether `clock`'s now is inside the window, a `Lunarlight\Clock\Clock`
    /// or a PSR-20 clock, or PHP's own where none is given.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither or its `now()` answers no
    /// date, and what its `now()` throws, as it is.
    pub fn holds_now(&self, clock: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.quiet.holds(time::told(clock)?))
    }

    /// Where `moment` is inside the window, when that stretch of it ends:
    /// the instant something held back for it may go.
    ///
    /// # Errors
    ///
    /// As `stretch()`.
    pub fn ends(&self, moment: &Zval) -> Result<Option<Zval>, PhpException> {
        let ends = self.quiet.ends(time::given(moment)?);
        ends.map(time::date).transpose()
    }

    /// The window as it is read, `HH:MM-HH:MM`.
    pub fn __to_string(&self) -> String {
        self.quiet.to_string()
    }
}
