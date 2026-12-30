//! The instants a request names, read as RFC 3339 writes them.
//!
//! The bridge reads the text itself rather than with jiff's parser, which
//! reads every format of RFC 9557 and the time zones it names, and carries
//! an error for each way one can be wrong: in a WebAssembly module that is
//! most of the size the time takes, and a host writes an instant in one
//! format only. jiff keeps the calendar: it says which days there are and
//! where on the time line each falls.
//!
//! A webhook's delivery and an ID token are each checked at the instant
//! their request names, which is [`At`]: a host hands over the time it read
//! from its own clock.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::Offset;
use lunarlight_clock::Clock;
use serde::Deserialize;

/// What a request is refused with where a time it names is not an instant.
pub(crate) const UNWRITTEN: &str = "the time is not written in RFC 3339";

/// The instant a request names, as a check reads the time: a host hands
/// over the time it read from its own clock.
pub(crate) struct At(pub(crate) Timestamp);

/// An instant is read from its text as [`read`] reads it.
impl<'de> Deserialize<'de> for At {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        read(&text)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom(UNWRITTEN))
    }
}

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// The instant `text` writes in RFC 3339: a date, `T`, a time to the
/// second with a fraction of up to nine digits, and `Z` or an offset of
/// hours and minutes, each letter in either case. A year before 0 or past
/// 9999 is written with a sign and six digits, as JavaScript and jiff
/// write one, and as RFC 9557 lets a date be written. A leap second reads as
/// the second before it, as a timestamp holds none. Anything else is none,
/// and so is a day the calendar does not have or an instant past those a
/// timestamp holds.
pub(crate) fn read(text: &str) -> Option<Timestamp> {
    let (year, rest) = match text.as_bytes() {
        [sign @ (b'+' | b'-'), y1, y2, y3, y4, y5, y6, rest @ ..] => {
            let year = i16::try_from(number([y1, y2, y3, y4, y5, y6])?).ok()?;
            match sign {
                b'-' if year == 0 => return None,
                b'-' => (year.checked_neg()?, rest),
                _ => (year, rest),
            }
        }
        [y1, y2, y3, y4, rest @ ..] => (i16::try_from(number([y1, y2, y3, y4])?).ok()?, rest),
        _ => return None,
    };
    let [
        b'-',
        m1,
        m2,
        b'-',
        d1,
        d2,
        b'T' | b't',
        h1,
        h2,
        b':',
        i1,
        i2,
        b':',
        s1,
        s2,
        rest @ ..,
    ] = rest
    else {
        return None;
    };
    let (nanos, rest) = match rest {
        [b'.', fraction @ ..] => {
            let digits = fraction
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            if !(1..=9).contains(&digits) {
                return None;
            }
            // The digits a fraction leaves out are zeros, to nine of them.
            let nanos = number(fraction.iter().take(digits).chain([&b'0'; 9]).take(9))?;
            (nanos, fraction.get(digits..)?)
        }
        rest => (0, rest),
    };
    let offset = match rest {
        [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2] => {
            let (hours, minutes) = (number([h1, h2])?, number([m1, m2])?);
            if hours > 23 || minutes > 59 {
                return None;
            }
            let seconds = hours
                .checked_mul(3600)?
                .checked_add(minutes.checked_mul(60)?)?;
            let seconds = i32::try_from(seconds).ok()?;
            if *sign == b'-' {
                seconds.checked_neg()?
            } else {
                seconds
            }
        }
        _ => return None,
    };
    let date = Date::new(year, small([m1, m2])?, small([d1, d2])?).ok()?;
    let second = small([s1, s2])?;
    // A leap second is the second before it, as a timestamp holds none.
    let second = if second == 60 { 59 } else { second };
    let time = Time::new(
        small([h1, h2])?,
        small([i1, i2])?,
        second,
        i32::try_from(nanos).ok()?,
    );
    let offset = Offset::from_seconds(offset).ok()?;
    offset.to_timestamp(date.to_datetime(time.ok()?)).ok()
}

/// The number the decimal digits `digits` write, where each is one and
/// there are no more than nine of them.
fn number<'a>(digits: impl IntoIterator<Item = &'a u8>) -> Option<u32> {
    digits.into_iter().try_fold(0, |number: u32, digit| {
        number
            .checked_mul(10)?
            .checked_add(char::from(*digit).to_digit(10)?)
    })
}

/// The number two decimal digits write, as jiff takes a part of a date or
/// a time.
fn small(digits: [&u8; 2]) -> Option<i8> {
    i8::try_from(number(digits)?).ok()
}

#[cfg(test)]
mod tests;
