//! `Lunarlight\Schedule\Days`, `Part` and `Weekly`: quiet hours on chosen
//! days of the week.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ClassRef;
use ext_php_rs::types::{ZendHashTable, Zval};
use jiff::civil::Weekday;

use super::{ScheduleError, Stretch, never_made, zoned};
use crate::thrown::made_by_factories;
use crate::{failure, time};

/// The day of the week `day` names, from Sunday as 0, as PHP's `w` counts
/// them.
///
/// # Errors
///
/// A `ValueError` where it is not from 0 to 6.
fn weekday(day: i64) -> Result<Weekday, PhpException> {
    i8::try_from(day)
        .ok()
        .and_then(|day| Weekday::from_sunday_zero_offset(day).ok())
        .ok_or(day)
        .map_err(no_weekday)
}

/// The `ValueError` of `day`, which names no day of the week. It is cold
/// and passed by its name, so a day that is one makes nothing of it.
#[cold]
pub(crate) fn no_weekday(day: i64) -> PhpException {
    failure::value_error(format!("{day} is no day of the week"))
}

/// A set of the days of the week, as the crate's `Days`: written as
/// English's three-letter names, `Mon` to `Sun`, in any case, each alone or
/// as a range from one to another, joined by `,`. A range may run past
/// Sunday, as a week does: `Fri-Mon` is Friday to Monday.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Days")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone)]
pub struct Days(lunarlight_schedule::Days);

/// Sunday alone, which PHP never makes of a final class of an extension
/// with no constructor. It is neither no day nor every day, so that
/// `Days::none()` or `Days::every()` answering this in its place would be
/// told apart.
impl Default for Days {
    fn default() -> Self {
        Self(lunarlight_schedule::Days::of([Weekday::Sunday]))
    }
}

#[php_impl]
impl Days {
    /// Every day of the week.
    pub fn every() -> Self {
        Self(lunarlight_schedule::Days::EVERY)
    }

    /// No day.
    pub fn none() -> Self {
        Self(lunarlight_schedule::Days::NONE)
    }

    /// The days `text` names.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` of `Reason::Days` where it is not names of days,
    /// alone or as ranges, joined by `,`.
    #[php(sensitive(text))]
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        let days = lunarlight_schedule::Days::parse(text);
        days.map(Self).map_err(ScheduleError::thrown)
    }

    /// The set of `days`, each a day of the week from Sunday as 0, as
    /// PHP's `w` counts them.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a number that is no day of the week.
    pub fn of(days: Vec<i64>) -> Result<Self, PhpException> {
        let days = days.into_iter().map(weekday);
        Ok(Self(lunarlight_schedule::Days::of(
            days.collect::<Result<Vec<_>, PhpException>>()?,
        )))
    }

    /// Whether `day`, from Sunday as 0, is among them.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a number that is no day of the week.
    pub fn holds(&self, day: i64) -> Result<bool, PhpException> {
        Ok(self.0.holds(weekday(day)?))
    }

    /// Whether there is no day among them.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The days from Monday, each run of two or more as a range: `Mon-Fri`,
    /// `Mon,Wed-Thu`.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// One part of a `Weekly` window: the hours of a day, or the whole of it,
/// on each of a set of days. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Part")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Part(lunarlight_schedule::Part);

#[php_impl]
impl Part {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always an `Error`.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The part `text` describes: days, as `Days::parse()` reads them, and
    /// after spaces or tabs a window as `Quiet::parse()` reads one, or no
    /// window for the whole of each day.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` that says why it is no part.
    #[php(sensitive(text))]
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        let part = lunarlight_schedule::Part::parse(text);
        part.map(Self).map_err(ScheduleError::thrown)
    }

    /// The whole of each of `days`, from its midnight to the next.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` of `Reason::Days` where there are none.
    pub fn whole(days: &Days) -> Result<Self, PhpException> {
        let part = lunarlight_schedule::Part::whole(days.0);
        part.map(Self).map_err(ScheduleError::thrown)
    }

    /// From `from` to `to`, in minutes from midnight, on each of `days`,
    /// into the next day where `to` is before `from`.
    ///
    /// # Errors
    ///
    /// A `ScheduleError`: `Reason::Days` where there are no days,
    /// `Reason::Time` where a time is no minute of a day, and
    /// `Reason::NoWidth` where the two are the same.
    pub fn between(days: &Days, from: i64, to: i64) -> Result<Self, PhpException> {
        // A number past every minute of a day is refused as one past 23:59.
        let minute = |time: i64| u16::try_from(time).unwrap_or(u16::MAX);
        let part = lunarlight_schedule::Part::between(days.0, minute(from), minute(to));
        part.map(Self).map_err(ScheduleError::thrown)
    }

    /// The days it is kept on.
    #[php(getter)]
    pub fn get_days(&self) -> Days {
        Days(self.0.days())
    }

    /// When it starts and ends, in minutes from midnight, or nothing for
    /// the whole of each day.
    #[php(getter)]
    pub fn get_hours(&self) -> Option<Vec<i64>> {
        let hours = self.0.hours();
        hours.map(|(from, to)| vec![i64::from(from), i64::from(to)])
    }

    /// The part as it is read: its days, and its window where it has one.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// Quiet hours on chosen days of the week, read in a zone, as the crate's
/// `Weekly`: the union of its parts. `Mon-Fri 22:00-07:00; Sat-Sun` is one
/// stretch from Friday at 22:00 to Monday's midnight. A part that crosses
/// midnight belongs to the day it starts on. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Schedule\\Weekly")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Weekly {
    weekly: lunarlight_schedule::Weekly,
    zone: String,
}

#[php_impl]
impl Weekly {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always an `Error`.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The window of `parts`, joined, read in `zone`, a name of the time
    /// zone database. No part is no window: it holds no instant.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` of `Reason::Always` where the parts hold every
    /// minute of the week, a `TypeError` where a part is no `Part`, and a
    /// `ValueError` where the time zone database names no such zone.
    pub fn of(parts: &ZendHashTable, zone: &str) -> Result<Self, PhpException> {
        let parts = parts
            .values()
            .map(|part| {
                let part = part.extract::<ClassRef<Part>>();
                part.map(|part| part.0)
                    .ok_or_else(|| failure::type_error("a part is a Lunarlight\\Schedule\\Part"))
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let weekly = lunarlight_schedule::Weekly::new(parts, zoned(zone)?);
        Ok(Self {
            weekly: weekly.map_err(ScheduleError::thrown)?,
            zone: zone.to_owned(),
        })
    }

    /// The window `text` describes: parts, as `Part::parse()` reads each,
    /// joined by `;`, read in `zone`.
    ///
    /// # Errors
    ///
    /// A `ScheduleError` that says why the first part that is none is
    /// none, `Reason::Always` as `of()` says, and `Reason::TooLong` past
    /// `Cron::MOST_BYTES`; a `ValueError` where the time zone database
    /// names no such zone.
    #[php(sensitive(text))]
    pub fn parse(text: &str, zone: &str) -> Result<Self, PhpException> {
        let weekly = lunarlight_schedule::Weekly::parse(text, zoned(zone)?);
        Ok(Self {
            weekly: weekly.map_err(ScheduleError::thrown)?,
            zone: zone.to_owned(),
        })
    }

    /// The parts, as they were given.
    #[php(getter)]
    pub fn get_parts(&self) -> Vec<Part> {
        self.weekly.parts().iter().copied().map(Part).collect()
    }

    /// The zone the days and times of day are read in, as it was named.
    #[php(getter)]
    pub fn get_zone(&self) -> String {
        self.zone.clone()
    }

    /// The first stretch of the window that ends after `after`: the one
    /// `after` is inside, or else the next; none before the end of the
    /// year 9999, or where the window has no part. A stretch runs over as
    /// many parts as touch or overlap, and over a gap the clocks skip
    /// between two of them.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `after` is no date, or is outside the years the
    /// engine reads.
    pub fn stretch(&self, after: &Zval) -> Result<Option<Stretch>, PhpException> {
        let after = time::given(after)?;
        Ok(self.weekly.stretch(after).map(Stretch::of))
    }

    /// Whether `moment` is inside the window.
    ///
    /// # Errors
    ///
    /// As `stretch()`.
    pub fn holds(&self, moment: &Zval) -> Result<bool, PhpException> {
        Ok(self.weekly.holds(time::given(moment)?))
    }

    /// Whether `clock`'s now is inside the window, a `Lunarlight\Clock\Clock`
    /// or a PSR-20 clock, or PHP's own where none is given.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `clock` is neither or its `now()` answers no
    /// date, and what its `now()` throws, as it is.
    pub fn holds_now(&self, clock: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.weekly.holds(time::told(clock)?))
    }

    /// Where `moment` is inside the window, when that stretch of it ends.
    ///
    /// # Errors
    ///
    /// As `stretch()`.
    pub fn ends(&self, moment: &Zval) -> Result<Option<Zval>, PhpException> {
        let ends = self.weekly.ends(time::given(moment)?);
        ends.map(time::date).transpose()
    }

    /// The window as it is read: its parts, joined by `; `.
    pub fn __to_string(&self) -> String {
        self.weekly.to_string()
    }
}
