//! What a service's rate-limit fields say: how many requests are left, and
//! when there will be more.
//!
//! No standard holds these yet, so each service writes them its own way.
//! The reset is the field that differs most: one writes how long until it
//! comes, another the moment it comes as seconds since 1970, a third that
//! moment as an RFC 3339 timestamp, all under the one name. A count of
//! seconds tells its two meanings apart by its size, as `MOMENT_FROM` says.
//!
//! A number of seconds is read exactly as it is written, as `units` reads
//! a number of a unit in decimal, and not through a double: `.001` after a
//! billion seconds is a thousandth of a second, where a double holds a
//! little less, and every language reads the same wait.

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_units::time::{self, Unit};

use crate::date::http_date;

/// The longest value read. A count, a number of seconds or a timestamp is
/// a few dozen bytes: anything longer is none of them.
const MOST_VALUE_BYTES: usize = 64;

/// The fewest seconds that are read as a moment, the seconds since 1970,
/// rather than as a wait: 10⁹, in September 2001.
///
/// A wait this long, 31 years, is no wait a service asks for, and a moment
/// before it is one a reset has long passed, so no value is read wrongly
/// either way.
const MOMENT_FROM: Duration = Duration::from_secs(1_000_000_000);

/// When a rate limit lets requests through again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reset {
    /// After this long, from when the response was sent.
    After(Duration),
    /// At this moment, by the server's clock.
    At(Timestamp),
}

/// The wait `text` names in seconds, whole or with a fraction: `30`, `1.5`,
/// a part of a nanosecond a whole one.
pub(crate) fn seconds(text: &str) -> Option<Duration> {
    time::decimal(decimal(text)?, Unit::Second)
}

/// The reset `text` names: a wait in seconds, the seconds since 1970, or a
/// moment written as an RFC 3339 timestamp or an HTTP date.
pub(crate) fn reset(text: &str) -> Option<Reset> {
    let text = text.trim_matches([' ', '\t']);
    if text.len() > MOST_VALUE_BYTES {
        return None;
    }
    let Some(number) = decimal(text) else {
        let at = text.parse::<Timestamp>().ok().or_else(|| http_date(text))?;
        return Some(Reset::At(at));
    };
    let length = time::decimal(number, Unit::Second)?;
    if length < MOMENT_FROM {
        return Some(Reset::After(length));
    }
    let since = SignedDuration::try_from(length).ok()?;
    Timestamp::from_duration(since).ok().map(Reset::At)
}

/// The count `text` names: `0`, `4999`. Decimal digits alone, between
/// spaces and tabs, as HTTP writes a count of requests or a length.
pub(crate) fn count(text: &str) -> Option<u64> {
    let text = text.trim_matches([' ', '\t']);
    // Digits alone: the parser would also take a sign.
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The number `text` writes in decimal digits, with a fraction where it has
/// one, and nothing else: no sign, no exponent, and none of the words a
/// float may be spelled with, such as `inf`. It is the text of the number,
/// without the spaces and tabs around it.
pub(crate) fn decimal(text: &str) -> Option<&str> {
    let text = text.trim_matches([' ', '\t']);
    if text.len() > MOST_VALUE_BYTES {
        return None;
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (digits(whole) && digits(fraction)).then_some(text)
}

#[cfg(test)]
mod tests;
