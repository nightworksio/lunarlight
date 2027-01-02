//! The two ways a response names a moment: an HTTP date, and a structured
//! date.

use jiff::Timestamp;
use jiff::fmt::rfc2822::{DateTimeParser, DateTimePrinter};

/// The longest HTTP date read. The form a sender writes is 29 bytes, and what
/// is read beside it adds a few: anything longer is not a date.
const MOST_DATE_BYTES: usize = 64;

/// The names a date may open with, as HTTP spells them.
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// RFC 5322's reader, which reads a date whose day of the week is wrong by
/// its date: a writer gets the day wrong more often than the date, and the
/// date is what is meant.
static MAIL: DateTimeParser = DateTimeParser::new().relaxed_weekday(true);

/// What writes an HTTP date.
static PRINTER: DateTimePrinter = DateTimePrinter::new();

/// The moment an RFC 5322 date names, as mail and RSS write it:
/// `Sat, 31 Oct 2026 12:00:00 GMT`, read leniently. One reader of them for
/// every component that reads one, so that each reads the same moment.
///
/// The day of the week may be left out, and where it is written it has to
/// be one, in any case, but it is not held against the date. What RFC 5322
/// also allows is read: a zone written as `+0000` or as one of the obsolete
/// names, such as `GMT` and `EST`, seconds left out, a year of two digits,
/// space around the parts and a comment after the zone. Nothing where the
/// text is not a date.
///
/// ```
/// use lunarlight_http::mail_date;
///
/// let wrong_day = mail_date("Mon, 31 Oct 2026 07:00:00 EST");
/// assert_eq!(wrong_day.map(|at| at.to_string()).as_deref(), Some("2026-10-31T12:00:00Z"));
/// assert_eq!(mail_date("2026-10-31T12:00:00Z"), None);
/// ```
#[must_use]
pub fn mail_date(text: &str) -> Option<Timestamp> {
    MAIL.parse_timestamp(text).ok()
}

/// The moment an HTTP date names (RFC 9110, section 5.6.7), as `Date`,
/// `Sunset` and `Retry-After` write it: `Sun, 06 Nov 1994 08:49:37 GMT`.
///
/// That form, IMF-fixdate, is the one every sender must write, and it is read
/// with what RFC 5322 also allows of it, as [`mail_date`] reads it, such as a
/// zone written as `+0000`. The two obsolete forms are not read. No sender
/// may write them, and one of them gives its year in two digits, which can
/// only be placed against a clock, and nothing here reads one. Nothing where
/// the text is not a date.
///
/// The weekday has to be one, but it is not held against the date: it says
/// nothing the date does not, and RFC 8594's own example of a `Sunset`,
/// `Sat, 31 Dec 2018 23:59:59 GMT`, names the wrong one. Services copy
/// examples.
#[must_use]
pub fn http_date(text: &str) -> Option<Timestamp> {
    let text = text.trim_matches([' ', '\t']);
    if text.len() > MOST_DATE_BYTES {
        return None;
    }
    let date = match text.split_once(',') {
        Some((weekday, date)) if WEEKDAYS.contains(&weekday) && !date.contains(',') => date,
        Some(_) => return None,
        None => text,
    };
    mail_date(date)
}

/// `at` as an HTTP date (RFC 9110, section 5.6.7), to its second: in
/// IMF-fixdate, `Sun, 06 Nov 1994 08:49:37 GMT`, the one form a sender may
/// write. One writer of them for every field that carries one, `Sunset` and
/// `Last-Modified` among them.
///
/// `at` is a `jiff` timestamp or a `SystemTime`. Nothing where it is before
/// the year 0, or past the last moment a timestamp holds, at the end of the
/// year 9999: a year is written in four digits.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use lunarlight_http::write_http_date;
///
/// let at = SystemTime::UNIX_EPOCH + Duration::from_secs(784_111_777);
/// assert_eq!(write_http_date(at).as_deref(), Some("Sun, 06 Nov 1994 08:49:37 GMT"));
/// ```
#[must_use]
pub fn write_http_date(at: impl TryInto<Timestamp>) -> Option<String> {
    let at = at.try_into().ok()?;
    PRINTER.timestamp_to_rfc9110_string(&at).ok()
}

/// The moment a structured date names (RFC 9651, section 3.3.7): `@` and the
/// whole seconds since 1970 began, as `Deprecation` writes it.
///
/// An item with parameters is not read. The fields that carry a date define
/// none, so text after the date is more likely a mistake than a parameter,
/// and a structured field that cannot be read is ignored whole.
///
/// A structured integer has up to 15 digits, which reaches far past the last
/// moment a timestamp holds, so the timestamp's range is the bound.
pub(crate) fn structured_date(text: &str) -> Option<Timestamp> {
    let seconds = text.trim_matches([' ', '\t']).strip_prefix('@')?;
    let digits = seconds.strip_prefix('-').unwrap_or(seconds);
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Timestamp::from_second(seconds.parse().ok()?).ok()
}

#[cfg(test)]
mod tests;
