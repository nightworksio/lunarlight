//! A recurrence rule, `RRULE`, read strictly and written in one spelling.

use std::fmt;

use jiff::civil::Weekday;

use crate::error::{Error, Kind};
use crate::value::{When, number, written_bare};

/// How often a rule's periods come: each is a second, a minute, an hour, a
/// day, a week, a month or a year long, and a rule picks its times out of
/// every `INTERVAL`-th one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Frequency {
    /// `SECONDLY`.
    Secondly,
    /// `MINUTELY`.
    Minutely,
    /// `HOURLY`.
    Hourly,
    /// `DAILY`.
    Daily,
    /// `WEEKLY`.
    Weekly,
    /// `MONTHLY`.
    Monthly,
    /// `YEARLY`.
    Yearly,
}

impl Frequency {
    /// Every frequency, from the shortest period.
    pub const ALL: [Self; 7] = [
        Self::Secondly,
        Self::Minutely,
        Self::Hourly,
        Self::Daily,
        Self::Weekly,
        Self::Monthly,
        Self::Yearly,
    ];

    /// The word RFC 5545 writes it as, in upper case.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Secondly => "SECONDLY",
            Self::Minutely => "MINUTELY",
            Self::Hourly => "HOURLY",
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
            Self::Monthly => "MONTHLY",
            Self::Yearly => "YEARLY",
        }
    }

    /// Whether its period is shorter than a day.
    pub(crate) const fn within_a_day(self) -> bool {
        matches!(self, Self::Secondly | Self::Minutely | Self::Hourly)
    }
}

/// The two letters RFC 5545 writes each day of the week as, from Monday.
const WEEKDAYS: [(&str, Weekday); 7] = [
    ("MO", Weekday::Monday),
    ("TU", Weekday::Tuesday),
    ("WE", Weekday::Wednesday),
    ("TH", Weekday::Thursday),
    ("FR", Weekday::Friday),
    ("SA", Weekday::Saturday),
    ("SU", Weekday::Sunday),
];

/// The two letters of `weekday`.
fn weekday_word(weekday: Weekday) -> &'static str {
    WEEKDAYS
        .iter()
        .find(|(_, day)| *day == weekday)
        .map_or("MO", |(word, _)| *word)
}

/// The weekday two letters write, in any case.
fn weekday_of(word: &str) -> Option<Weekday> {
    WEEKDAYS
        .iter()
        .find(|(each, _)| each.eq_ignore_ascii_case(word))
        .map(|(_, day)| *day)
}

/// A day of the week a rule names in `BYDAY`, every one of them in a period
/// or, with an ordinal, the first, second or last of them in a month or a
/// year: `MO`, `1MO`, `-1FR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ByDay {
    ordinal: Option<i8>,
    weekday: Weekday,
}

impl ByDay {
    /// Every `weekday` of a period.
    #[must_use]
    pub const fn every(weekday: Weekday) -> Self {
        Self {
            ordinal: None,
            weekday,
        }
    }

    /// The `ordinal`-th `weekday` of a month or a year, from its end where
    /// `ordinal` is negative; nothing where it is 0 or past 53 either way.
    #[must_use]
    pub const fn nth(ordinal: i8, weekday: Weekday) -> Option<Self> {
        if ordinal == 0 || ordinal > 53 || ordinal < -53 {
            return None;
        }
        Some(Self {
            ordinal: Some(ordinal),
            weekday,
        })
    }

    /// Which of its weekdays, where it names one rather than every one.
    #[must_use]
    pub const fn ordinal(self) -> Option<i8> {
        self.ordinal
    }

    /// Its day of the week.
    #[must_use]
    pub const fn weekday(self) -> Weekday {
        self.weekday
    }

    /// The order a rule is written in: by weekday from Monday, every one of
    /// a weekday before the nth ones, those from the first.
    fn order(self) -> (i8, i8, i8) {
        let ordinal = self.ordinal.unwrap_or(0);
        (
            self.weekday.to_monday_zero_offset(),
            i8::from(self.ordinal.is_some()),
            ordinal,
        )
    }
}

/// `-1FR`, `MO`.
impl fmt::Display for ByDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ordinal) = self.ordinal {
            write!(f, "{ordinal}")?;
        }
        f.write_str(weekday_word(self.weekday))
    }
}

/// A recurrence rule: RFC 5545's `RRULE`, every part of it.
///
/// It is read strictly, as a rule read wrongly places an event on days it
/// is not on: each part once, `FREQ` among them, each number in its range,
/// no part RFC 5545 does not name, and none of the combinations it forbids
/// (a `COUNT` and an `UNTIL`, `BYWEEKNO` but in a yearly rule, `BYYEARDAY`
/// in a daily, weekly or monthly one, `BYMONTHDAY` in a weekly one, an nth
/// weekday but in a monthly or yearly one or beside `BYWEEKNO`, and
/// `BYSETPOS` with no other `BY` part). Names and words are read in any
/// case. A second of 60, which RFC 5545 allows for a leap second, is read
/// and matches no time, as no zone's clock shows one.
///
/// Its `Display` is its one spelling: the parts in the order RFC 5545 lists
/// them, an `INTERVAL` of 1 and a `WKST` of Monday left out, each list
/// sorted with each value once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rule {
    frequency: Frequency,
    interval: u32,
    count: Option<u32>,
    until: Option<When>,
    seconds: Vec<u8>,
    minutes: Vec<u8>,
    hours: Vec<u8>,
    days: Vec<ByDay>,
    month_days: Vec<i8>,
    year_days: Vec<i16>,
    weeks: Vec<i8>,
    months: Vec<u8>,
    positions: Vec<i16>,
    week_start: Weekday,
}

/// The parts a rule is written with, in the order it writes them.
const PARTS: [&str; 14] = [
    "FREQ",
    "INTERVAL",
    "COUNT",
    "UNTIL",
    "BYSECOND",
    "BYMINUTE",
    "BYHOUR",
    "BYDAY",
    "BYMONTHDAY",
    "BYYEARDAY",
    "BYWEEKNO",
    "BYMONTH",
    "BYSETPOS",
    "WKST",
];

impl Rule {
    /// A rule that repeats every period of `frequency`, from its start, for
    /// ever, which `parse` sets the parts of.
    const fn new(frequency: Frequency) -> Self {
        Self {
            frequency,
            interval: 1,
            count: None,
            until: None,
            seconds: Vec::new(),
            minutes: Vec::new(),
            hours: Vec::new(),
            days: Vec::new(),
            month_days: Vec::new(),
            year_days: Vec::new(),
            weeks: Vec::new(),
            months: Vec::new(),
            positions: Vec::new(),
            week_start: Weekday::Monday,
        }
    }

    /// The rule `text` writes: `FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10`.
    ///
    /// # Errors
    ///
    /// [`Kind::Value`] where it is not a rule, as the type says.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let refused = || Error::whole(Kind::Value);
        let mut seen = [false; PARTS.len()];
        let mut rule = Self::new(Frequency::Daily);
        let mut frequency = None;
        for part in text.split(';') {
            let (name, value) = part.split_once('=').ok_or_else(refused)?;
            let index = PARTS
                .iter()
                .position(|each| each.eq_ignore_ascii_case(name))
                .ok_or_else(refused)?;
            let slot = seen.get_mut(index).ok_or_else(refused)?;
            if *slot {
                return Err(refused());
            }
            *slot = true;
            rule.part(index, value, &mut frequency)
                .ok_or_else(refused)?;
        }
        rule.frequency = frequency.ok_or_else(refused)?;
        rule.allowed().then_some(rule).ok_or_else(refused)
    }

    /// Reads `value` into the part `PARTS[index]` names.
    fn part(&mut self, index: usize, value: &str, frequency: &mut Option<Frequency>) -> Option<()> {
        match index {
            0 => {
                *frequency = Some(
                    Frequency::ALL
                        .into_iter()
                        .find(|each| each.word().eq_ignore_ascii_case(value))?,
                );
            }
            1 => self.interval = number(value).filter(|interval| *interval > 0)?,
            2 => self.count = Some(number(value).filter(|count| *count > 0)?),
            3 => self.until = Some(When::bare(value)?),
            4 => self.seconds = list(value, |each| small(each, 0, 60))?,
            5 => self.minutes = list(value, |each| small(each, 0, 59))?,
            6 => self.hours = list(value, |each| small(each, 0, 23))?,
            7 => self.days = list(value, by_day)?,
            8 => self.month_days = list(value, |each| signed(each, 31))?,
            9 => self.year_days = list(value, |each| signed(each, 366))?,
            10 => self.weeks = list(value, |each| signed(each, 53))?,
            11 => self.months = list(value, |each| small(each, 1, 12))?,
            12 => self.positions = list(value, |each| signed(each, 366))?,
            _ => self.week_start = weekday_of(value)?,
        }
        Some(())
    }

    /// Whether RFC 5545 allows its parts together.
    fn allowed(&self) -> bool {
        let frequency = self.frequency;
        let yearly = frequency == Frequency::Yearly;
        let nth = self.days.iter().any(|day| day.ordinal.is_some());
        let any_by = !(self.seconds.is_empty()
            && self.minutes.is_empty()
            && self.hours.is_empty()
            && self.days.is_empty()
            && self.month_days.is_empty()
            && self.year_days.is_empty()
            && self.weeks.is_empty()
            && self.months.is_empty());
        !(self.count.is_some() && self.until.is_some()
            || !self.weeks.is_empty() && !yearly
            || !self.year_days.is_empty()
                && matches!(
                    frequency,
                    Frequency::Daily | Frequency::Weekly | Frequency::Monthly
                )
            || !self.month_days.is_empty() && frequency == Frequency::Weekly
            || nth && !(yearly || frequency == Frequency::Monthly)
            || nth && !self.weeks.is_empty()
            || !self.positions.is_empty() && !any_by)
    }

    /// How often its periods come.
    #[must_use]
    pub const fn frequency(&self) -> Frequency {
        self.frequency
    }

    /// Every how many periods it picks its times from, 1 for every one.
    #[must_use]
    pub const fn interval(&self) -> u32 {
        self.interval
    }

    /// How many times it happens, its start the first of them.
    #[must_use]
    pub const fn count(&self) -> Option<u32> {
        self.count
    }

    /// The last time it may happen at, `UNTIL`.
    #[must_use]
    pub const fn until(&self) -> Option<&When> {
        self.until.as_ref()
    }

    /// `BYSECOND`.
    #[must_use]
    pub fn seconds(&self) -> &[u8] {
        &self.seconds
    }

    /// `BYMINUTE`.
    #[must_use]
    pub fn minutes(&self) -> &[u8] {
        &self.minutes
    }

    /// `BYHOUR`.
    #[must_use]
    pub fn hours(&self) -> &[u8] {
        &self.hours
    }

    /// `BYDAY`.
    #[must_use]
    pub fn days(&self) -> &[ByDay] {
        &self.days
    }

    /// `BYMONTHDAY`, from the month's end where negative.
    #[must_use]
    pub fn month_days(&self) -> &[i8] {
        &self.month_days
    }

    /// `BYYEARDAY`, from the year's end where negative.
    #[must_use]
    pub fn year_days(&self) -> &[i16] {
        &self.year_days
    }

    /// `BYWEEKNO`, from the year's last week where negative.
    #[must_use]
    pub fn weeks(&self) -> &[i8] {
        &self.weeks
    }

    /// `BYMONTH`.
    #[must_use]
    pub fn months(&self) -> &[u8] {
        &self.months
    }

    /// `BYSETPOS`, from a period's last time where negative.
    #[must_use]
    pub fn positions(&self) -> &[i16] {
        &self.positions
    }

    /// The day a week starts on, `WKST`: Monday unless it says.
    #[must_use]
    pub const fn week_start(&self) -> Weekday {
        self.week_start
    }
}

/// The values of a list, each read by `read`, sorted and each once.
fn list<T: Ord>(value: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let mut values = value.split(',').map(read).collect::<Option<Vec<T>>>()?;
    values.sort_unstable();
    values.dedup();
    Some(values)
}

/// A number from `least` to `most`, written as digits alone.
fn small(text: &str, least: u8, most: u8) -> Option<u8> {
    u8::try_from(number(text)?)
        .ok()
        .filter(|value| (least..=most).contains(value))
}

/// A number from 1 to `most`, or from -1 to `-most`, with a sign or none.
fn signed<T: TryFrom<i64>>(text: &str, most: u32) -> Option<T> {
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, text.get(1..)?),
        Some(b'+') => (false, text.get(1..)?),
        _ => (false, text),
    };
    let value = number(digits).filter(|value| (1..=most).contains(value))?;
    let value = i64::from(value);
    T::try_from(if negative {
        value.checked_neg()?
    } else {
        value
    })
    .ok()
}

/// A `BYDAY` value: two letters, after an ordinal or none.
fn by_day(text: &str) -> Option<ByDay> {
    let split = text.len().checked_sub(2)?;
    let weekday = weekday_of(text.get(split..)?)?;
    match text.get(..split)? {
        "" => Some(ByDay::every(weekday)),
        ordinal => ByDay::nth(signed(ordinal, 53)?, weekday),
    }
}

impl Ord for ByDay {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

impl PartialOrd for ByDay {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// `FREQ=MONTHLY;COUNT=10;BYDAY=1FR`: the one spelling of the rule.
impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn joined<T: fmt::Display>(values: &[T]) -> String {
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        }
        write!(f, "FREQ={}", self.frequency.word())?;
        if self.interval != 1 {
            write!(f, ";INTERVAL={}", self.interval)?;
        }
        if let Some(count) = self.count {
            write!(f, ";COUNT={count}")?;
        }
        if let Some(until) = self.until.as_ref().and_then(written_bare) {
            write!(f, ";UNTIL={until}")?;
        }
        for (name, values) in [
            ("BYSECOND", joined(&self.seconds)),
            ("BYMINUTE", joined(&self.minutes)),
            ("BYHOUR", joined(&self.hours)),
            ("BYDAY", joined(&self.days)),
            ("BYMONTHDAY", joined(&self.month_days)),
            ("BYYEARDAY", joined(&self.year_days)),
            ("BYWEEKNO", joined(&self.weeks)),
            ("BYMONTH", joined(&self.months)),
            ("BYSETPOS", joined(&self.positions)),
        ] {
            if !values.is_empty() {
                write!(f, ";{name}={values}")?;
            }
        }
        if self.week_start != Weekday::Monday {
            write!(f, ";WKST={}", weekday_word(self.week_start))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
