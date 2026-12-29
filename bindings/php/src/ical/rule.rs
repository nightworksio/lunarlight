//! `Lunarlight\Ical\Rule`, a recurrence rule, with its `Frequency` and the
//! `ByDay`s it names.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{IcalError, When, never_made};

/// How often a rule's periods come, by the word RFC 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Frequency")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frequency {
    /// Every second.
    #[php(value = "SECONDLY")]
    Secondly,
    /// Every minute.
    #[php(value = "MINUTELY")]
    Minutely,
    /// Every hour.
    #[php(value = "HOURLY")]
    Hourly,
    /// Every day.
    #[php(value = "DAILY")]
    Daily,
    /// Every week.
    #[php(value = "WEEKLY")]
    Weekly,
    /// Every month.
    #[php(value = "MONTHLY")]
    Monthly,
    /// Every year.
    #[php(value = "YEARLY")]
    Yearly,
}

impl Frequency {
    /// The case the crate's value is.
    pub(super) const fn of(value: lunarlight_ical::Frequency) -> Self {
        match value {
            lunarlight_ical::Frequency::Secondly => Self::Secondly,
            lunarlight_ical::Frequency::Minutely => Self::Minutely,
            lunarlight_ical::Frequency::Hourly => Self::Hourly,
            lunarlight_ical::Frequency::Daily => Self::Daily,
            lunarlight_ical::Frequency::Weekly => Self::Weekly,
            lunarlight_ical::Frequency::Monthly => Self::Monthly,
            lunarlight_ical::Frequency::Yearly => Self::Yearly,
        }
    }
}

/// A day of the week, by the two letters RFC 5545 writes.
#[php_enum]
#[php(name = "Lunarlight\\Ical\\Weekday")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    /// Monday.
    #[php(value = "MO")]
    Monday,
    /// Tuesday.
    #[php(value = "TU")]
    Tuesday,
    /// Wednesday.
    #[php(value = "WE")]
    Wednesday,
    /// Thursday.
    #[php(value = "TH")]
    Thursday,
    /// Friday.
    #[php(value = "FR")]
    Friday,
    /// Saturday.
    #[php(value = "SA")]
    Saturday,
    /// Sunday.
    #[php(value = "SU")]
    Sunday,
}

impl Weekday {
    /// The case the crate's day is.
    const fn of(day: jiff::civil::Weekday) -> Self {
        match day {
            jiff::civil::Weekday::Monday => Self::Monday,
            jiff::civil::Weekday::Tuesday => Self::Tuesday,
            jiff::civil::Weekday::Wednesday => Self::Wednesday,
            jiff::civil::Weekday::Thursday => Self::Thursday,
            jiff::civil::Weekday::Friday => Self::Friday,
            jiff::civil::Weekday::Saturday => Self::Saturday,
            jiff::civil::Weekday::Sunday => Self::Sunday,
        }
    }
}

/// A day of the week a rule names: every one of them in a period or, with an
/// ordinal, the first, second or last of them in a month or a year. It is
/// read as a text as the rule writes it: `MO`, `-1FR`.
#[php_class]
#[php(name = "Lunarlight\\Ical\\ByDay")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ByDay(lunarlight_ical::ByDay);

#[php_impl]
impl ByDay {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its day of the week.
    #[php(getter)]
    pub fn get_weekday(&self) -> Weekday {
        Weekday::of(self.0.weekday())
    }

    /// Which of its weekdays, from the end where it is negative, where it
    /// names one rather than every one.
    #[php(getter)]
    pub fn get_ordinal(&self) -> Option<i64> {
        self.0.ordinal().map(i64::from)
    }

    /// As the rule writes it.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

/// A recurrence rule, RFC 5545's `RRULE`, every part of it, read strictly: a
/// rule read wrongly places an event on days it is not on. It is read as a
/// text as its one spelling.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Rule")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rule(pub(super) lunarlight_ical::Rule);

#[php_impl]
impl Rule {
    /// The rule `text` writes: `FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10`.
    ///
    /// # Errors
    ///
    /// An `IcalError` of `Reason::Value` where it is no rule.
    pub fn __construct(text: &str) -> Result<Self, PhpException> {
        let rule = lunarlight_ical::Rule::parse(text);
        rule.map(Self).map_err(IcalError::thrown)
    }

    /// How often its periods come.
    #[php(getter)]
    pub fn get_frequency(&self) -> Frequency {
        Frequency::of(self.0.frequency())
    }

    /// Which of its periods it picks times out of: every one where it is 1.
    #[php(getter)]
    pub fn get_interval(&self) -> i64 {
        i64::from(self.0.interval())
    }

    /// How many times it gives, where it counts them.
    #[php(getter)]
    pub fn get_count(&self) -> Option<i64> {
        self.0.count().map(i64::from)
    }

    /// The last time it may give, where it has one.
    #[php(getter)]
    pub fn get_until(&self) -> Option<When> {
        self.0.until().cloned().map(When)
    }

    /// The day its weeks start on.
    #[php(getter)]
    pub fn get_week_start(&self) -> Weekday {
        Weekday::of(self.0.week_start())
    }

    /// The days of the week it names, `BYDAY`.
    pub fn days(&self) -> Vec<ByDay> {
        self.0.days().iter().copied().map(ByDay).collect()
    }

    /// The seconds, `BYSECOND`.
    pub fn seconds(&self) -> Vec<i64> {
        self.0.seconds().iter().copied().map(i64::from).collect()
    }

    /// The minutes, `BYMINUTE`.
    pub fn minutes(&self) -> Vec<i64> {
        self.0.minutes().iter().copied().map(i64::from).collect()
    }

    /// The hours, `BYHOUR`.
    pub fn hours(&self) -> Vec<i64> {
        self.0.hours().iter().copied().map(i64::from).collect()
    }

    /// The days of the month, from its end where they are negative,
    /// `BYMONTHDAY`.
    pub fn month_days(&self) -> Vec<i64> {
        self.0.month_days().iter().copied().map(i64::from).collect()
    }

    /// The days of the year, from its end where they are negative,
    /// `BYYEARDAY`.
    pub fn year_days(&self) -> Vec<i64> {
        self.0.year_days().iter().copied().map(i64::from).collect()
    }

    /// The weeks of the year, from its end where they are negative,
    /// `BYWEEKNO`.
    pub fn weeks(&self) -> Vec<i64> {
        self.0.weeks().iter().copied().map(i64::from).collect()
    }

    /// The months, `BYMONTH`.
    pub fn months(&self) -> Vec<i64> {
        self.0.months().iter().copied().map(i64::from).collect()
    }

    /// The places among a period's times, from their end where they are
    /// negative, `BYSETPOS`.
    pub fn positions(&self) -> Vec<i64> {
        self.0.positions().iter().copied().map(i64::from).collect()
    }

    /// Its one spelling: its parts in the order RFC 5545 lists them, what it
    /// means anyway left out.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}
