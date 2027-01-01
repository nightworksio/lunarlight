//! A five-field cron expression, or one of the shortcuts that stand for one,
//! and the wall-clock minutes it names.
//!
//! The dialect is the one every cron reads alike: numbers, `*`, ranges
//! `a-b`, steps `/n` after `*` or a range, and lists joined by `,`. Sunday
//! is both `0` and `7`. Anything a dialect adds on top (names of months and
//! days, `L`, `W`, `#`, `?`, a field for seconds or years, a shortcut that
//! names no time such as `@reboot`) is refused with its reason rather than
//! read one way here and another way elsewhere, because two readers of one
//! text that disagree fire a job on different days. So is a step after a
//! single number, such as `5/15`: Vixie cron refuses it, and the crons that
//! read it read it as the one number or as up to the field's end. A step of
//! a whole hour or day, `*/60` or `*/24`, names the first value alone.

use std::str::FromStr;

use jiff::civil::{Date, DateTime};
use lunarlight_bytes::{decimal, digits};

use crate::error::{Error, Field};

/// The most bytes an expression may have. The longest one that means
/// something lists every minute, which is about 170 bytes; past this, a text
/// is no schedule anyone wrote.
pub const MOST_BYTES: usize = 1024;

/// The shortcuts an expression may be, each with the expression it stands
/// for: the ones every cron that reads shortcuts reads alike. `@reboot` is
/// not among them, because it names no time.
pub const SHORTCUTS: [(&str, &str); 7] = [
    ("@hourly", "0 * * * *"),
    ("@daily", "0 0 * * *"),
    ("@midnight", "0 0 * * *"),
    ("@weekly", "0 0 * * 0"),
    ("@monthly", "0 0 1 * *"),
    ("@yearly", "0 0 1 1 *"),
    ("@annually", "0 0 1 1 *"),
];

/// How many years ahead a next minute is looked for. The Gregorian calendar
/// repeats every 400 years, weekdays included, so an expression that names
/// no minute in 400 years names none ever.
const HORIZON_YEARS: i16 = 400;

/// The last year a wall clock is read in, as `jiff` holds it.
const LAST_YEAR: i16 = 9999;

/// A schedule, as the minutes, hours, days of the month, months and days of
/// the week it fires in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cron {
    /// Each field's values, one bit per value, in the order of
    /// [`Field::ALL`]. Sunday is bit 0 alone, whether it was written `0` or
    /// `7`.
    fields: [u64; 5],
    /// Whether a day of the month or of the week is enough, rather than both.
    either_day: bool,
}

impl Cron {
    /// The schedule `text` names: five fields, or one of [`SHORTCUTS`], with
    /// spaces and tabs around and between them.
    ///
    /// # Errors
    ///
    /// The [`Error`] that says why it is no schedule.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MOST_BYTES {
            return Err(Error::TooLong { limit: MOST_BYTES });
        }
        let text = text.trim_matches(blank);
        let text = if text.starts_with('@') {
            SHORTCUTS
                .iter()
                .find(|(shortcut, _)| *shortcut == text)
                .map(|(_, expression)| *expression)
                .ok_or(Error::Shortcut)?
        } else {
            text
        };
        let words: Vec<&str> = text.split(blank).filter(|word| !word.is_empty()).collect();
        let [minute, hour, day, month, weekday] = words.as_slice() else {
            return Err(Error::Fields { found: words.len() });
        };
        let mut fields = [0; 5];
        for ((held, word), field) in fields
            .iter_mut()
            .zip([minute, hour, day, month, weekday])
            .zip(Field::ALL)
        {
            *held = values(word, field)?;
        }
        if let Some(weekdays) = fields.get_mut(4)
            && has(*weekdays, 7)
        {
            *weekdays = (*weekdays & !(1 << 7)) | 1;
        }
        // A field that starts with `*` is not narrowed, steps included, as
        // Vixie cron reads it: only where both days are narrowed is either
        // one enough.
        let cron = Self {
            fields,
            either_day: !day.starts_with('*') && !weekday.starts_with('*'),
        };
        if cron.never() {
            return Err(Error::Never);
        }
        Ok(cron)
    }

    /// The values `field` holds, from the least, Sunday as 0.
    #[must_use]
    pub fn values(&self, field: Field) -> Vec<u8> {
        let held = self.field(field);
        (0..64).filter(|value| has(held, *value)).collect()
    }

    /// Whether a day the day of the month names or a day the day of the week
    /// names is enough, which is so where both are narrowed. Otherwise a day
    /// has to be named by both, which is a day the narrowed one names.
    #[must_use]
    pub const fn either_day(&self) -> bool {
        self.either_day
    }

    /// Whether it fires in the minute `wall` falls in.
    #[must_use]
    pub fn names(&self, wall: DateTime) -> bool {
        has(self.field(Field::Minute), unsigned(wall.minute()))
            && has(self.field(Field::Hour), unsigned(wall.hour()))
            && self.dated(wall.date())
    }

    /// The first minute it fires in, on a wall clock, from the minute
    /// `wall` falls in on, or nothing where there is none before the end of
    /// the year 9999.
    #[must_use]
    pub fn next_wall(&self, wall: DateTime) -> Option<DateTime> {
        let last = wall.year().saturating_add(HORIZON_YEARS).min(LAST_YEAR);
        // Each day or month on stops the search past the horizon, as the
        // end of the calendar stops it.
        let within = |date: Date| (date.year() <= last).then_some(date);
        let mut date = wall.date();
        let mut from = (unsigned(wall.hour()), unsigned(wall.minute()));
        loop {
            if !has(self.field(Field::Month), unsigned(date.month())) {
                date = next_month(date).and_then(within)?;
                from = (0, 0);
                continue;
            }
            if self.dated(date)
                && let Some((hour, minute)) = self.time_from(from)
            {
                return DateTime::new(
                    date.year(),
                    date.month(),
                    date.day(),
                    signed(hour),
                    signed(minute),
                    0,
                    0,
                )
                .ok();
            }
            date = date.tomorrow().ok().and_then(within)?;
            from = (0, 0);
        }
    }

    /// The bits of `field`.
    fn field(&self, field: Field) -> u64 {
        let index = match field {
            Field::Minute => 0,
            Field::Hour => 1,
            Field::Day => 2,
            Field::Month => 3,
            Field::Weekday => 4,
        };
        self.fields.get(index).copied().unwrap_or(0)
    }

    /// Whether it fires on `date`, by its month and its two days.
    fn dated(&self, date: Date) -> bool {
        let day = has(self.field(Field::Day), unsigned(date.day()));
        let weekday = has(
            self.field(Field::Weekday),
            unsigned(date.weekday().to_sunday_zero_offset()),
        );
        let days = if self.either_day {
            day || weekday
        } else {
            day && weekday
        };
        days && has(self.field(Field::Month), unsigned(date.month()))
    }

    /// The first hour and minute it fires in, of a day it fires on, from
    /// `hour`:`minute` on.
    fn time_from(&self, (hour, minute): (u8, u8)) -> Option<(u8, u8)> {
        let hours = self.field(Field::Hour);
        let minutes = self.field(Field::Minute);
        let first_hour = first(hours, hour)?;
        if first_hour == hour
            && let Some(minute) = first(minutes, minute)
        {
            return Some((hour, minute));
        }
        let later = if first_hour == hour {
            first(hours, hour.checked_add(1)?)?
        } else {
            first_hour
        };
        Some((later, first(minutes, 0)?))
    }

    /// Whether it names only days its months never have. Where either day
    /// is enough, a day of the week falls in every month; otherwise the day
    /// of the month has to exist in one of its months, the 29th of February
    /// among them, and every such day falls on every day of the week in
    /// some year.
    fn never(&self) -> bool {
        if self.either_day {
            return false;
        }
        let days = self.field(Field::Day);
        let months = self.field(Field::Month);
        !(1..=12).any(|month| has(months, month) && (1..=longest(month)).any(|day| has(days, day)))
    }
}

impl FromStr for Cron {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        Self::parse(text)
    }
}

/// Whether `character` separates fields: a space or a tab.
const fn blank(character: char) -> bool {
    matches!(character, ' ' | '\t')
}

/// Whether bit `value` of `bits` is set.
fn has(bits: u64, value: u8) -> bool {
    bits.checked_shr(u32::from(value))
        .is_some_and(|shifted| shifted & 1 == 1)
}

/// The least value of `bits` from `from` on.
fn first(bits: u64, from: u8) -> Option<u8> {
    let held = bits & u64::MAX.checked_shl(u32::from(from))?;
    (held != 0)
        .then(|| u8::try_from(held.trailing_zeros()).ok())
        .flatten()
}

/// The most days `month` ever has.
const fn longest(month: u8) -> u8 {
    match month {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The first day of the month after `date`'s.
fn next_month(date: Date) -> Option<Date> {
    if date.month() == 12 {
        Date::new(date.year().checked_add(1)?, 1, 1).ok()
    } else {
        Date::new(date.year(), date.month().checked_add(1)?, 1).ok()
    }
}

/// A part of a wall clock, which `jiff` holds signed and never negative.
fn unsigned(value: i8) -> u8 {
    u8::try_from(value).unwrap_or(0)
}

/// An hour or a minute as `jiff` takes it; neither passes 59.
fn signed(value: u8) -> i8 {
    i8::try_from(value).unwrap_or(0)
}

/// The values one comma-separated field names, one bit each.
fn values(word: &str, field: Field) -> Result<u64, Error> {
    let mut held = 0;
    for part in word.split(',') {
        held |= part_values(part, field)?;
    }
    Ok(held)
}

/// The values one part of a field names: a number, or a range or `*`, each
/// with a step or without. A step after a single number is refused, as
/// crons read it three ways.
fn part_values(part: &str, field: Field) -> Result<u64, Error> {
    refuse_words(part, field)?;
    let (low, high) = field.bounds();
    let (range, step) = match part.split_once('/') {
        Some((range, step)) => {
            let step = number(step, field)?;
            if step == 0 || step > u32::from(field.most_step()) {
                return Err(Error::Step { field });
            }
            (range, Some(step))
        }
        None => (part, None),
    };
    let (first, last) = if range == "*" {
        (u32::from(low), u32::from(high))
    } else if let Some((first, last)) = range.split_once('-') {
        (number(first, field)?, number(last, field)?)
    } else {
        let one = number(range, field)?;
        if step.is_some() {
            return Err(Error::Step { field });
        }
        (one, one)
    };
    let within = u32::from(low)..=u32::from(high);
    if !within.contains(&first) || !within.contains(&last) {
        return Err(Error::OutOfBounds { field });
    }
    if first > last {
        return Err(Error::Backwards { field });
    }
    let step = usize::try_from(step.unwrap_or(1)).map_err(|_| Error::Step { field })?;
    let mut held = 0_u64;
    for value in (first..=last).step_by(step) {
        held |= 1_u64
            .checked_shl(value)
            .ok_or(Error::OutOfBounds { field })?;
    }
    Ok(held)
}

/// Refuses a part that holds a word: `L`, `W` and `LW` and the characters
/// `#` and `?` as what another dialect reads, any other word as a name.
fn refuse_words(part: &str, field: Field) -> Result<(), Error> {
    if part.contains(['#', '?']) {
        return Err(Error::Special { field });
    }
    let word = part
        .split(|character: char| !character.is_ascii_alphabetic())
        .find(|word| !word.is_empty());
    match word {
        None => Ok(()),
        Some(word) if ["l", "w", "lw"].contains(&word.to_ascii_lowercase().as_str()) => {
            Err(Error::Special { field })
        }
        Some(_) => Err(Error::Name { field }),
    }
}

/// The number `written` writes: ASCII digits alone, at least one. A number
/// too large for any field is read as the most a `u32` holds, which is
/// outside every field's bounds.
fn number(written: &str, field: Field) -> Result<u32, Error> {
    if !digits(written) {
        return Err(Error::Value { field });
    }
    Ok(decimal(written, u32::MAX.into())
        .and_then(|number| u32::try_from(number).ok())
        .unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests;
