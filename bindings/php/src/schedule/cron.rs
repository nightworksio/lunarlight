//! `Lunarlight\Schedule\Cron` and `Wall`: an expression, and a time on a
//! wall clock it names or does not.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use jiff::civil::DateTime;

use super::{Field, ScheduleError, never_made};
use crate::failure;

/// A schedule, as the minutes, hours, days of the month, months and days
/// of the week it fires in, read as the crate reads it.
///
/// Each field takes numbers, `*`, ranges `a-b`, steps `/n` after `*` or a
/// range, and lists joined by `,`; Sunday is both `0` and `7`.
/// Where both the day of the month and the day of the week are narrowed,
/// either is enough, and a field that starts with `*` is not narrowed, as
/// Vixie cron reads it. Anything a dialect adds on top is refused with its
/// reason, and so is a step after a single number. Only `parse()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Cron")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Cron(pub(super) lunarlight_schedule::Cron);

#[php_impl]
impl Cron {
    /// The most bytes an expression may have, as UTF-8.
    const MOST_BYTES: i64 = 1024;

    /// Refuses to make one: only `parse()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always an `Error`.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The schedule `text` names: five fields, or one of the shortcuts,
    /// with spaces and tabs around and between them.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` that says why it is no schedule.
    #[php(sensitive(text))]
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        lunarlight_schedule::Cron::parse(text)
            .map(Self)
            .map_err(ScheduleError::thrown)
    }

    /// The shortcuts an expression may be, each with the expression it
    /// stands for.
    pub fn shortcuts() -> Vec<(String, String)> {
        lunarlight_schedule::SHORTCUTS
            .iter()
            .map(|(shortcut, expression)| ((*shortcut).to_owned(), (*expression).to_owned()))
            .collect()
    }

    /// The values `field` holds, from the least, Sunday as 0.
    pub fn values(&self, field: Field) -> Vec<i64> {
        let values = self.0.values(field.read());
        values.into_iter().map(i64::from).collect()
    }

    /// Whether a day either day field names is enough, which is so where
    /// both are narrowed.
    pub fn either_day(&self) -> bool {
        self.0.either_day()
    }

    /// Whether it fires in the minute `wall` falls in.
    pub fn names(&self, wall: &Wall) -> bool {
        self.0.names(wall.0)
    }
}

/// A time on a wall clock, to the second, with no zone: a date and a time
/// of day as a clock on a wall shows them, which a zone places at an
/// instant, or at none, or at two.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Wall")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Wall(pub(super) DateTime);

#[php_impl]
impl Wall {
    /// The time `year`-`month`-`day` `hour`:`minute`:`second`, the
    /// second 0 where it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is no time the calendar has from the year
    /// -9999 to 9999: a 30th of February, an hour past 23.
    #[php(defaults(second = 0))]
    pub fn __construct(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
    ) -> Result<Self, PhpException> {
        let given = [year, month, day, hour, minute, second];
        let parts = (
            i16::try_from(year),
            i8::try_from(month),
            i8::try_from(day),
            i8::try_from(hour),
            i8::try_from(minute),
            i8::try_from(second),
        );
        let (Ok(year), Ok(month), Ok(day), Ok(hour), Ok(minute), Ok(second)) = parts else {
            return Err(no_time(given));
        };
        let time = DateTime::new(year, month, day, hour, minute, second, 0).ok();
        time.map(Self).ok_or(given).map_err(no_time)
    }

    /// The year, from -9999 to 9999.
    #[php(getter)]
    pub fn get_year(&self) -> i64 {
        i64::from(self.0.year())
    }

    /// The month, from 1.
    #[php(getter)]
    pub fn get_month(&self) -> i64 {
        i64::from(self.0.month())
    }

    /// The day of the month, from 1.
    #[php(getter)]
    pub fn get_day(&self) -> i64 {
        i64::from(self.0.day())
    }

    /// The hour, from 0 to 23.
    #[php(getter)]
    pub fn get_hour(&self) -> i64 {
        i64::from(self.0.hour())
    }

    /// The minute, from 0 to 59.
    #[php(getter)]
    pub fn get_minute(&self) -> i64 {
        i64::from(self.0.minute())
    }

    /// The second, from 0 to 59.
    #[php(getter)]
    pub fn get_second(&self) -> i64 {
        i64::from(self.0.second())
    }
}

/// The `ValueError` of `given`, a year, a month, a day, an hour, a minute
/// and a second that are no time on a wall clock. It is cold and passed by
/// its name, so a time that is one makes nothing of it.
#[cold]
pub(crate) fn no_time(given: [i64; 6]) -> PhpException {
    let [year, month, day, hour, minute, second] = given;
    failure::value_error(format!(
        "{year} {month} {day} {hour} {minute} {second} is no time on a wall clock"
    ))
}
