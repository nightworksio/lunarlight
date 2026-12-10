//! The values an event is placed by: a day or a time, and a length.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::Offset;

use crate::tree::Property;

/// When something starts or ends, in one of the four forms RFC 5545 writes.
///
/// A moment that happened once everywhere is [`When::Utc`]. A wall-clock
/// time is [`When::Zoned`] where its zone is named, as a meeting at nine in
/// Amsterdam stays at nine when the clocks change, and [`When::Floating`]
/// where it is in whatever zone it is read, as a reminder to take a pill at
/// eight is. A day is [`When::Date`], and is the same day in every zone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum When {
    /// A whole day: `DTSTART;VALUE=DATE:20261224`.
    Date(Date),
    /// A wall-clock time in whatever zone it is read: `DTSTART:20261224T090000`.
    Floating(DateTime),
    /// A moment: `DTSTART:20261224T080000Z`, written to the second.
    Utc(Timestamp),
    /// A wall-clock time in the zone `TZID` names, the name as it is
    /// written: `DTSTART;TZID=Europe/Amsterdam:20261224T090000`.
    Zoned {
        /// The time on the zone's wall clock.
        wall: DateTime,
        /// The zone's name, as the `TZID` parameter writes it.
        zone: String,
    },
}

impl When {
    /// The time `property` holds, or nothing where it is not one of the four
    /// forms: a `VALUE` other than `DATE` or `DATE-TIME`, a day that does
    /// not exist, a second past 59, or a `TZID` with no name.
    ///
    /// Two things writers do that RFC 5545 does not ask are read as they
    /// mean: a day written without `VALUE=DATE` is a day, and a `TZID` on a
    /// time in UTC is passed over, as the `Z` already says which moment it
    /// is.
    pub(crate) fn read(property: &Property) -> Option<Self> {
        let kind = property.find_param("VALUE").map(crate::tree::Param::value);
        let value = property.value();
        let date_only = match kind {
            None => value.len() == 8,
            Some(kind) if kind.eq_ignore_ascii_case("DATE") => true,
            Some(kind) if kind.eq_ignore_ascii_case("DATE-TIME") => false,
            Some(_) => return None,
        };
        if date_only {
            return date(value).map(Self::Date);
        }
        let (wall, utc) = date_time(value)?;
        if utc {
            return Offset::UTC.to_timestamp(wall).ok().map(Self::Utc);
        }
        match property.find_param("TZID") {
            Some(zone) if zone.value().is_empty() => None,
            Some(zone) => Some(Self::Zoned {
                wall,
                zone: zone.value().to_owned(),
            }),
            None => Some(Self::Floating(wall)),
        }
    }

    /// The property `name` that holds this time, or nothing where it is
    /// outside the years 0 to 9999, which four digits write.
    pub(crate) fn property(&self, name: &str) -> Option<Property> {
        Some(match self {
            Self::Date(day) => {
                Property::raw(name, &written_date(*day)?).with_param("VALUE", ["DATE"])
            }
            Self::Floating(wall) => Property::raw(name, &written_date_time(*wall)?),
            Self::Utc(moment) => Property::raw(name, &written_utc(*moment)?),
            Self::Zoned { wall, zone } => {
                Property::raw(name, &written_date_time(*wall)?).with_param("TZID", [zone.as_str()])
            }
        })
    }
}

/// `moment` written in UTC to the second it is in: `20261224T080000Z`.
pub(crate) fn written_utc(moment: Timestamp) -> Option<String> {
    let wall = Offset::UTC.to_datetime(moment);
    Some(format!("{}Z", written_date_time(wall)?))
}

/// `wall` written to the second: `20261224T090000`.
fn written_date_time(wall: DateTime) -> Option<String> {
    Some(format!(
        "{}T{:02}{:02}{:02}",
        written_date(wall.date())?,
        wall.hour(),
        wall.minute(),
        wall.second()
    ))
}

/// `day` written as eight digits: `20261224`.
fn written_date(day: Date) -> Option<String> {
    (0..=9999)
        .contains(&day.year())
        .then(|| format!("{:04}{:02}{:02}", day.year(), day.month(), day.day()))
}

/// The number `digits` writes, ASCII digits alone, at least one.
fn number(digits: &str) -> Option<u32> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.bytes().try_fold(0_u32, |sum, digit| {
        sum.checked_mul(10)?
            .checked_add(u32::from(digit.saturating_sub(b'0')))
    })
}

/// The day eight digits write: `20261224`.
fn date(value: &str) -> Option<Date> {
    if value.len() != 8 {
        return None;
    }
    let part = |range: std::ops::Range<usize>| value.get(range).and_then(number);
    Date::new(
        i16::try_from(part(0..4)?).ok()?,
        i8::try_from(part(4..6)?).ok()?,
        i8::try_from(part(6..8)?).ok()?,
    )
    .ok()
}

/// The wall-clock time a DATE-TIME writes, and whether it ends in `Z`:
/// `20261224T090000` or `20261224T080000Z`, the `T` and `Z` in either case.
fn date_time(value: &str) -> Option<(DateTime, bool)> {
    let (value, utc) = match value.strip_suffix(['Z', 'z']) {
        Some(local) => (local, true),
        None => (value, false),
    };
    if value.len() != 15 || !matches!(value.as_bytes().get(8), Some(b'T' | b't')) {
        return None;
    }
    let day = date(value.get(..8)?)?;
    let part = |range: std::ops::Range<usize>| {
        value
            .get(range)
            .and_then(number)
            .and_then(|part| i8::try_from(part).ok())
    };
    let wall = DateTime::new(
        day.year(),
        day.month(),
        day.day(),
        part(9..11)?,
        part(11..13)?,
        part(13..15)?,
        0,
    )
    .ok()?;
    Some((wall, utc))
}

/// How long something lasts, as RFC 5545 writes it: a number of days, which
/// are days on a wall clock and so may be 23 or 25 hours long across a
/// change of the clocks, and a number of seconds, which are exact.
///
/// One length has one spelling, which [`Duration`]'s `Display` writes:
/// weeks where it is whole weeks and nothing else, then days, then hours,
/// minutes and seconds, and `PT0S` for none. Hours are never made days, as
/// a day is not always 24 hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Duration {
    negative: bool,
    days: u32,
    seconds: u32,
}

impl Duration {
    /// A length of `days` days and `seconds` seconds, before the start
    /// where `negative`, as an alarm before an event is.
    #[must_use]
    pub const fn new(negative: bool, days: u32, seconds: u32) -> Self {
        Self {
            negative: negative && (days != 0 || seconds != 0),
            days,
            seconds,
        }
    }

    /// The length `text` writes, RFC 5545's `dur-value`: `[+|-]P`, then
    /// weeks alone, or days, a `T` and hours, minutes and seconds, each of
    /// those after the `T` optional but one, in that order. Letters are read
    /// in either case. Nothing where it is not one, or past what a `u32`
    /// counts of days or seconds.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (negative, text) = match text.as_bytes().first() {
            Some(b'-') => (true, text.get(1..)?),
            Some(b'+') => (false, text.get(1..)?),
            _ => (false, text),
        };
        let text = text.strip_prefix(['P', 'p'])?.to_ascii_uppercase();
        if let Some(weeks) = text.strip_suffix('W') {
            return Some(Self::new(negative, number(weeks)?.checked_mul(7)?, 0));
        }
        let (days, time) = match text.split_once('T') {
            Some((days, time)) => (days, Some(time)),
            None => (text.as_str(), None),
        };
        let days = match days {
            "" if time.is_some() => 0,
            days => number(days.strip_suffix('D')?)?,
        };
        let seconds = match time {
            Some(time) => clock(time)?,
            None => 0,
        };
        Some(Self::new(negative, days, seconds))
    }

    /// Whether it runs back from where it is measured from.
    #[must_use]
    pub const fn negative(self) -> bool {
        self.negative
    }

    /// Its days, each a day on a wall clock.
    #[must_use]
    pub const fn days(self) -> u32 {
        self.days
    }

    /// Its seconds beside its days, which may be more than a day's.
    #[must_use]
    pub const fn seconds(self) -> u32 {
        self.seconds
    }
}

/// The seconds of the part of a length after its `T`: hours, minutes and
/// seconds, each optional but one, in that order.
fn clock(time: &str) -> Option<u32> {
    let mut rest = time;
    let mut seconds = 0_u32;
    let mut any = false;
    for (unit, size) in [('H', 3600_u32), ('M', 60), ('S', 1)] {
        if let Some((count, after)) = rest.split_once(unit)
            && !count.is_empty()
            && count.bytes().all(|byte| byte.is_ascii_digit())
        {
            seconds = seconds.checked_add(number(count)?.checked_mul(size)?)?;
            rest = after;
            any = true;
        }
    }
    (any && rest.is_empty()).then_some(seconds)
}

/// `-P1DT2H30M`, `P2W`, `PT0S`: the one spelling of the length.
impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        f.write_str("P")?;
        if self.seconds == 0 && self.days != 0 && self.days.is_multiple_of(7) {
            return write!(f, "{}W", self.days / 7);
        }
        if self.days != 0 {
            write!(f, "{}D", self.days)?;
        }
        if self.seconds == 0 && self.days != 0 {
            return Ok(());
        }
        f.write_str("T")?;
        let (hours, minutes, seconds) = (
            self.seconds / 3600,
            self.seconds % 3600 / 60,
            self.seconds % 60,
        );
        if hours != 0 {
            write!(f, "{hours}H")?;
        }
        if minutes != 0 {
            write!(f, "{minutes}M")?;
        }
        if seconds != 0 || self.seconds == 0 {
            write!(f, "{seconds}S")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
