//! The values an event is placed by: `When`, a day or a time in one of its
//! four `Form`s, a `Duration`, and a `Period`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::Offset;

use super::never_made;
use crate::number::count;
use crate::{failure, time};

/// The form a time is written in, which says what clock it is read by.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Form")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A whole day, the same day in every zone.
    #[php(value = "date")]
    Date,
    /// A wall-clock time in whatever zone it is read.
    #[php(value = "floating")]
    Floating,
    /// A moment, written in UTC.
    #[php(value = "utc")]
    Utc,
    /// A wall-clock time in the zone it names.
    #[php(value = "zoned")]
    Zoned,
}

/// When something starts or ends, in one of the four forms RFC 5545 writes.
///
/// A meeting at nine in Amsterdam is `When::zoned()`, and stays at nine when
/// the clocks change; a moment that happened once everywhere is
/// `When::utc()`; a reminder at eight wherever one is is
/// `When::floating()`; and a whole day is `When::date()`.
#[php_class]
#[php(name = "Lunarlight\\Ical\\When")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct When(pub(super) lunarlight_ical::When);

#[php_impl]
impl When {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The whole day `day` of `month` of `year`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there is no such day.
    pub fn date(year: i64, month: i64, day: i64) -> Result<Self, PhpException> {
        civil(year, month, day).map(|date| Self(lunarlight_ical::When::Date(date)))
    }

    /// A time on the wall clock of whatever zone it is read in.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there is no such day or time.
    #[php(defaults(second = 0))]
    pub fn floating(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
    ) -> Result<Self, PhpException> {
        let wall = civil(year, month, day)?.to_datetime(clock(hour, minute, second)?);
        Ok(Self(lunarlight_ical::When::Floating(wall)))
    }

    /// The moment `at`, written in UTC to the second.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date, or is outside the years the
    /// engine reads.
    pub fn utc(at: &Zval) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_ical::When::Utc(time::given(at)?)))
    }

    /// A time on the wall clock of `zone`, the name as a calendar writes it,
    /// such as `Europe/Amsterdam`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there is no such day or time.
    pub fn zoned(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        zone: &str,
    ) -> Result<Self, PhpException> {
        let wall = civil(year, month, day)?.to_datetime(clock(hour, minute, second)?);
        let zone = zone.to_owned();
        Ok(Self(lunarlight_ical::When::Zoned { wall, zone }))
    }

    /// The form it is written in.
    #[php(getter)]
    pub fn get_form(&self) -> Form {
        match self.0 {
            lunarlight_ical::When::Date(_) => Form::Date,
            lunarlight_ical::When::Floating(_) => Form::Floating,
            lunarlight_ical::When::Utc(_) => Form::Utc,
            lunarlight_ical::When::Zoned { .. } => Form::Zoned,
        }
    }

    /// Its year, on the clock it is read by: UTC's for a moment.
    #[php(getter)]
    pub fn get_year(&self) -> i64 {
        i64::from(self.wall().year())
    }

    /// Its month, from 1.
    #[php(getter)]
    pub fn get_month(&self) -> i64 {
        i64::from(self.wall().month())
    }

    /// Its day of the month, from 1.
    #[php(getter)]
    pub fn get_day(&self) -> i64 {
        i64::from(self.wall().day())
    }

    /// Its hour, and 0 for a whole day.
    #[php(getter)]
    pub fn get_hour(&self) -> i64 {
        i64::from(self.wall().hour())
    }

    /// Its minute, and 0 for a whole day.
    #[php(getter)]
    pub fn get_minute(&self) -> i64 {
        i64::from(self.wall().minute())
    }

    /// Its second, and 0 for a whole day.
    #[php(getter)]
    pub fn get_second(&self) -> i64 {
        i64::from(self.wall().second())
    }

    /// The name of its zone as the calendar writes it, or nothing in any
    /// other form.
    pub fn zone(&self) -> Option<String> {
        match &self.0 {
            lunarlight_ical::When::Zoned { zone, .. } => Some(zone.clone()),
            _ => None,
        }
    }
}

impl When {
    /// The time on the clock it is read by.
    fn wall(&self) -> DateTime {
        match &self.0 {
            lunarlight_ical::When::Date(day) => day.to_datetime(Time::midnight()),
            lunarlight_ical::When::Floating(wall) | lunarlight_ical::When::Zoned { wall, .. } => {
                *wall
            }
            lunarlight_ical::When::Utc(at) => Offset::UTC.to_datetime(*at),
        }
    }
}

/// The day `day` of `month` of `year`.
///
/// # Errors
///
/// A `ValueError` where there is none.
fn civil(year: i64, month: i64, day: i64) -> Result<Date, PhpException> {
    let none = failure::value_error("there is no such day");
    let year = i16::try_from(year).ok();
    let day = year
        .zip(i8::try_from(month).ok())
        .zip(i8::try_from(day).ok());
    day.and_then(|((year, month), day)| Date::new(year, month, day).ok())
        .ok_or(none)
}

/// The time of day `hour`, `minute` and `second` write.
///
/// # Errors
///
/// A `ValueError` where there is none.
fn clock(hour: i64, minute: i64, second: i64) -> Result<Time, PhpException> {
    let none = failure::value_error("there is no such time of day");
    let hour = i8::try_from(hour).ok();
    let at = hour
        .zip(i8::try_from(minute).ok())
        .zip(i8::try_from(second).ok());
    at.and_then(|((hour, minute), second)| Time::new(hour, minute, second, 0).ok())
        .ok_or(none)
}

/// How long something lasts, as RFC 5545 writes it: days on a wall clock,
/// which may be 23 or 25 hours long across a change of the clocks, and
/// seconds, which are exact. One length has one spelling, which it is read
/// as a text as: `PT1H30M`, `-P1W`.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Duration")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Duration(pub(super) lunarlight_ical::Duration);

#[php_impl]
impl Duration {
    /// A length of `days` days and `seconds` seconds, before what it is
    /// measured from where `negative`, as an alarm before an event is.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `days` or `seconds` is below 0, or past what 32
    /// bits hold.
    pub fn __construct(negative: bool, days: i64, seconds: i64) -> Result<Self, PhpException> {
        let days = count(days, "the days of a length")?;
        let seconds = count(seconds, "the seconds of a length")?;
        Ok(Self(lunarlight_ical::Duration::new(
            negative, days, seconds,
        )))
    }

    /// The length `text` writes, such as `-PT15M`, or nothing where it is
    /// none.
    pub fn parse(text: &str) -> Option<Self> {
        lunarlight_ical::Duration::parse(text).map(Self)
    }

    /// Its days, each a day on a wall clock.
    #[php(getter)]
    pub fn get_days(&self) -> i64 {
        i64::from(self.0.days())
    }

    /// Its seconds beside its days, which may be more than a day's.
    #[php(getter)]
    pub fn get_seconds(&self) -> i64 {
        i64::from(self.0.seconds())
    }

    /// Whether it runs back from what it is measured from.
    #[php(getter)]
    pub fn get_negative(&self) -> bool {
        self.0.negative()
    }

    /// Its one spelling.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// A stretch of time: a start and an end, or a start and a length.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Period")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Period(pub(super) lunarlight_ical::Period);

#[php_impl]
impl Period {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// From `start` to `end`, before which it lasts.
    pub fn ending(start: &When, end: &When) -> Self {
        Self(lunarlight_ical::Period::ending(
            start.0.clone(),
            end.0.clone(),
        ))
    }

    /// From `start`, for `duration`.
    pub fn lasting(start: &When, duration: &Duration) -> Self {
        Self(lunarlight_ical::Period::lasting(
            start.0.clone(),
            duration.0,
        ))
    }

    /// When it starts.
    #[php(getter)]
    pub fn get_start(&self) -> When {
        When(self.0.start().clone())
    }

    /// When it ends, where it is written with its end.
    #[php(getter)]
    pub fn get_end(&self) -> Option<When> {
        self.0.end().cloned().map(When)
    }

    /// How long it lasts, where it is written with its length.
    #[php(getter)]
    pub fn get_duration(&self) -> Option<Duration> {
        self.0.duration().map(Duration)
    }
}
