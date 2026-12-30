//! The values an event is placed by: a day or a time, and a length.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::Offset;
use lunarlight_units::time::iso8601;

use crate::tree::{Param, Property};

/// The most bytes of the zone a `TZID` names that a time is read with.
///
/// Each occurrence of an event holds its start, its end and which time of
/// its recurrence it is, each with the name of its zone, and each alarm
/// that fires holds one of them; so a name as long as a line, which may be
/// 256 KiB, would be held thousands of times over. The longest name of the
/// IANA database is 32 bytes, and the names Windows and other programs
/// write, such as `(UTC+01:00) Amsterdam, Berlin, Bern, Rome, Stockholm,
/// Vienna`, are under a hundred, so a longer one is a value that cannot be
/// read.
pub const MOST_ZONE_NAME_BYTES: usize = 256;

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
    /// not exist, a second past 59, or a `TZID` with no name or a name of
    /// more than [`MOST_ZONE_NAME_BYTES`].
    ///
    /// Two things writers do that RFC 5545 does not ask are read as they
    /// mean: a day written without `VALUE=DATE` is a day, and a `TZID` on a
    /// time in UTC is passed over, as the `Z` already says which moment it
    /// is.
    pub(crate) fn read(property: &Property) -> Option<Self> {
        Self::read_value(
            property.value(),
            property.find_param("VALUE").map(Param::value),
            property.find_param("TZID").map(Param::value),
        )
    }

    /// The time `value` writes, with the `VALUE` and `TZID` its property
    /// has, as [`read`](Self::read) says.
    pub(crate) fn read_value(value: &str, kind: Option<&str>, zone: Option<&str>) -> Option<Self> {
        let date_only = match kind {
            None => value.len() == 8,
            Some(kind) if kind.eq_ignore_ascii_case("DATE") => true,
            Some(kind) if kind.eq_ignore_ascii_case("DATE-TIME") => false,
            Some(_) => return None,
        };
        if date_only {
            return date(value).map(Self::Date);
        }
        match (Self::bare(value)?, zone) {
            (Self::Floating(wall), None) => Some(Self::Floating(wall)),
            (Self::Floating(wall), Some(zone))
                if !zone.is_empty() && zone.len() <= MOST_ZONE_NAME_BYTES =>
            {
                Some(Self::Zoned {
                    wall,
                    zone: zone.to_owned(),
                })
            }
            (Self::Utc(moment), _) => Some(Self::Utc(moment)),
            _ => None,
        }
    }

    /// Whether it is a whole day.
    #[must_use]
    pub const fn is_date(&self) -> bool {
        matches!(self, Self::Date(_))
    }

    /// The time `value` writes with no parameter to say its form, as an
    /// `UNTIL` does: a day where it is eight digits, else a date-time, in
    /// UTC where it ends in `Z`.
    pub(crate) fn bare(value: &str) -> Option<Self> {
        if value.len() == 8 {
            return date(value).map(Self::Date);
        }
        let (wall, utc) = date_time(value)?;
        if utc {
            return Offset::UTC.to_timestamp(wall).ok().map(Self::Utc);
        }
        Some(Self::Floating(wall))
    }

    /// The time it is on the clock it is read by, with no zone: the day at
    /// midnight, the wall clock, or the moment on UTC's wall clock.
    pub(crate) fn wall(&self) -> DateTime {
        match self {
            Self::Date(day) => day.to_datetime(jiff::civil::Time::midnight()),
            Self::Floating(wall) | Self::Zoned { wall, .. } => *wall,
            Self::Utc(moment) => Offset::UTC.to_datetime(*moment),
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

/// A stretch of time, as `RDATE` and `FREEBUSY` write one: a start and an
/// end, or a start and a length.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Period {
    start: When,
    end: Option<When>,
    duration: Option<Duration>,
}

impl Period {
    /// From `start` to `end`, before which it lasts.
    #[must_use]
    pub const fn ending(start: When, end: When) -> Self {
        Self {
            start,
            end: Some(end),
            duration: None,
        }
    }

    /// From `start`, for `duration`.
    #[must_use]
    pub const fn lasting(start: When, duration: Duration) -> Self {
        Self {
            start,
            end: None,
            duration: Some(duration),
        }
    }

    /// The period `value` writes, `start/end` or `start/duration`, each
    /// time a date-time, in the zone `zone` names where it has one; nothing
    /// where it is not one, or where its length is negative.
    pub(crate) fn read(value: &str, zone: Option<&str>) -> Option<Self> {
        let (start, rest) = value.split_once('/')?;
        let start = When::read_value(start, Some("DATE-TIME"), zone)?;
        if rest.starts_with(['P', 'p', '+']) {
            let duration = Duration::parse(rest).filter(|duration| !duration.negative())?;
            return Some(Self::lasting(start, duration));
        }
        let end = When::read_value(rest, Some("DATE-TIME"), zone)?;
        Some(Self::ending(start, end))
    }

    /// When it starts.
    #[must_use]
    pub const fn start(&self) -> &When {
        &self.start
    }

    /// When it ends, where it is written with its end.
    #[must_use]
    pub const fn end(&self) -> Option<&When> {
        self.end.as_ref()
    }

    /// How long it lasts, where it is written with its length.
    #[must_use]
    pub const fn duration(&self) -> Option<Duration> {
        self.duration
    }

    /// `start/end` or `start/duration`, each time with no parameter, or
    /// nothing where a time is outside the years 0 to 9999.
    pub(crate) fn written(&self) -> Option<String> {
        let start = written_bare(&self.start)?;
        match &self.end {
            Some(end) => Some(format!("{start}/{}", written_bare(end)?)),
            None => self.duration.map(|duration| format!("{start}/{duration}")),
        }
    }
}

/// `when` written with no parameter, as an `UNTIL` is: `20261224`,
/// `20261224T090000` or `20261224T080000Z`, a zoned time as its wall clock.
pub(crate) fn written_bare(when: &When) -> Option<String> {
    match when {
        When::Date(day) => written_date(*day),
        When::Floating(wall) | When::Zoned { wall, .. } => written_date_time(*wall),
        When::Utc(moment) => written_utc(*moment),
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
pub(crate) fn number(digits: &str) -> Option<u32> {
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
    /// counts of days or seconds. `units` walks the parts after the sign;
    /// which letters are taken, and no fraction, is RFC 5545's rule here.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (negative, text) = match text.as_bytes().first() {
            Some(b'-') => (true, text.get(1..)?),
            Some(b'+') => (false, text.get(1..)?),
            _ => (false, text),
        };
        let parts = iso8601::parts(text)?;
        if parts.iter().any(|part| part.fraction().is_some()) {
            return None;
        }
        if let [weeks] = parts.as_slice()
            && weeks.letter() == 'W'
            && !weeks.timed()
        {
            return Some(Self::new(
                negative,
                number(weeks.whole())?.checked_mul(7)?,
                0,
            ));
        }
        let (days, time) = parts.split_at(parts.iter().take_while(|part| !part.timed()).count());
        let days = match days {
            [] => 0,
            [days] if days.letter() == 'D' => number(days.whole())?,
            _ => return None,
        };
        Some(Self::new(negative, days, clock(time)?))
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

/// The seconds of the parts of a length after its `T`: hours, minutes and
/// seconds, each optional, in that order. Nothing where a letter is another
/// or out of its order, or where they are past what a `u32` counts.
fn clock(time: &[iso8601::Part<'_>]) -> Option<u32> {
    let mut units: &[(char, u32)] = &[('H', 3600), ('M', 60), ('S', 1)];
    let mut seconds = 0_u32;
    for part in time {
        let found = units
            .iter()
            .position(|&(letter, _)| letter == part.letter())?;
        let &(_, size) = units.get(found)?;
        units = units.get(found.checked_add(1)?..)?;
        seconds = seconds.checked_add(number(part.whole())?.checked_mul(size)?)?;
    }
    Some(seconds)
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
