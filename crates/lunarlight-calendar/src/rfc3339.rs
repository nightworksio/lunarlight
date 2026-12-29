//! A date, a time and a moment as RFC 3339 writes each, told apart from a
//! text that is none.
//!
//! A reader that takes a moment from a stranger's document, as an event's
//! `time` or a schema's `date-time` format is, asks here, so that every
//! component takes the same texts. A date is held to the days of its month
//! by [`days_in`], and a second of 60 to the minute UTC adds one in.

use crate::days_in;

/// Whether `text` is a `full-date` of RFC 3339: a year, a month and a day
/// of that month, each in ASCII's digits, which February of a leap year
/// counts 29 of.
///
/// ```rust
/// use lunarlight_calendar::is_date;
///
/// assert!(is_date("2000-02-29"));
/// assert!(!is_date("2100-02-29"));
/// ```
#[must_use]
pub fn is_date(text: &str) -> bool {
    Cursor::new(text).whole(Cursor::date)
}

/// Whether `text` is a `full-time` of RFC 3339: an hour, a minute and a
/// second, its fraction, and its offset from UTC, a leap second taken where
/// UTC adds one.
///
/// ```rust
/// use lunarlight_calendar::is_time;
///
/// assert!(is_time("09:30:00.5+01:00"));
/// assert!(!is_time("09:30:00"));
/// ```
#[must_use]
pub fn is_time(text: &str) -> bool {
    Cursor::new(text).whole(Cursor::time)
}

/// Whether `text` is a `date-time` of RFC 3339: a full date, `T` in either
/// case, and a full time with its offset, a leap second taken where UTC
/// adds one.
///
/// ```rust
/// use lunarlight_calendar::is_date_time;
///
/// assert!(is_date_time("2026-12-15T09:30:00Z"));
/// assert!(!is_date_time("2026-12-15"));
/// ```
#[must_use]
pub fn is_date_time(text: &str) -> bool {
    Cursor::new(text).whole(|cursor| {
        cursor.date()?;
        cursor.eat(b'T')?;
        cursor.time()
    })
}

/// A text read a byte at a time, by the grammar of RFC 3339's dates and
/// times, whose every part is ASCII.
struct Cursor<'t> {
    bytes: &'t [u8],
    at: usize,
}

impl<'t> Cursor<'t> {
    const fn new(text: &'t str) -> Self {
        Self {
            bytes: text.as_bytes(),
            at: 0,
        }
    }

    /// Whether `read` reads the whole text.
    fn whole(mut self, read: impl FnOnce(&mut Self) -> Option<()>) -> bool {
        read(&mut self).is_some() && self.at == self.bytes.len()
    }

    /// The next byte, read.
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at = self.at.saturating_add(1);
        Some(byte)
    }

    /// The next byte, read where it is `byte` in either case.
    fn eat(&mut self, byte: u8) -> Option<()> {
        let next = self.bytes.get(self.at)?;
        next.eq_ignore_ascii_case(&byte).then(|| {
            self.at = self.at.saturating_add(1);
        })
    }

    /// The number the next `count` digits write. RFC 3339 counts the
    /// digits of each part, and a digit is ASCII's alone.
    fn number(&mut self, count: usize) -> Option<u32> {
        let mut number: u32 = 0;
        for _ in 0..count {
            let byte = self.byte()?;
            let digit = char::from(byte).to_digit(10)?;
            number = number.checked_mul(10)?.checked_add(digit)?;
        }
        Some(number)
    }

    /// `full-date`: a year, a month and a day of that month, which
    /// February of a leap year counts 29 of.
    fn date(&mut self) -> Option<()> {
        let year = self.number(4)?;
        self.eat(b'-')?;
        let month = self.number(2)?;
        self.eat(b'-')?;
        let day = self.number(2)?;
        let last = days_in(i64::from(year), i64::from(month));
        (day >= 1 && i64::from(day) <= last).then_some(())
    }

    /// `full-time`: an hour, a minute and a second, its fraction, and its
    /// offset from UTC, `Z` or a sign, hours and minutes. A second of 60 is
    /// a leap second, which UTC adds after 23:59:59 alone, so it is taken
    /// where the time less its offset is 23:59.
    fn time(&mut self) -> Option<()> {
        let hour = self.number(2)?;
        self.eat(b':')?;
        let minute = self.number(2)?;
        self.eat(b':')?;
        let second = self.number(2)?;
        if hour > 23 || minute > 59 || second > 60 {
            return None;
        }
        if self.eat(b'.').is_some() {
            self.number(1)?;
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at = self.at.saturating_add(1);
            }
        }
        let offset = match self.byte()? {
            b'Z' | b'z' => 0,
            sign @ (b'+' | b'-') => {
                let hours = self.number(2)?;
                self.eat(b':')?;
                let minutes = self.number(2)?;
                if hours > 23 || minutes > 59 {
                    return None;
                }
                let offset = i64::from(hours.checked_mul(60)?.checked_add(minutes)?);
                if sign == b'+' {
                    offset
                } else {
                    offset.checked_neg()?
                }
            }
            _ => return None,
        };
        if second == 60 {
            let local = i64::from(hour.checked_mul(60)?.checked_add(minute)?);
            let utc = local.checked_sub(offset)?.rem_euclid(24 * 60);
            return (utc == 23 * 60 + 59).then_some(());
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
