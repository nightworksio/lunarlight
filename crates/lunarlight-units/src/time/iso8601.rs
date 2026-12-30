//! A duration as ISO 8601 writes one, `P1DT2H30M`: its parts walked, and
//! a length of time written.
//!
//! A JSON Schema's `duration` format, schema.org's `Duration` and an
//! iCalendar `DURATION` each write a length this way, and each takes a
//! different set of it: RFC 3339 takes weeks only alone and no fraction,
//! schema.org a fraction on the last part, RFC 5545 a sign and days and
//! seconds alone. What they share is the walk, `P`, the parts of the date,
//! `T` and the parts of the time, which [`parts`] does once; which letters
//! a reader takes, in which order, and what a fraction or a sign means stay
//! its own.

use core::time::Duration;

/// A part of a duration: a number and the letter after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part<'a> {
    whole: &'a str,
    fraction: Option<&'a str>,
    letter: char,
    timed: bool,
}

impl<'a> Part<'a> {
    /// The digits of its number before any fraction, one at least.
    #[must_use]
    pub const fn whole(&self) -> &'a str {
        self.whole
    }

    /// The digits of its number after a `.` or a `,`, as ISO 8601 allows
    /// either, one at least; `None` where it has no fraction.
    #[must_use]
    pub const fn fraction(&self) -> Option<&'a str> {
        self.fraction
    }

    /// Its letter, in capitals, whichever case it is written in.
    #[must_use]
    pub const fn letter(&self) -> char {
        self.letter
    }

    /// Whether it is written after the `T`, a part of the time, as a
    /// minute's `M` is and a month's is not.
    #[must_use]
    pub const fn timed(&self) -> bool {
        self.timed
    }
}

/// The parts of the duration `text`, in the order they are written.
///
/// `P` in either case, then parts, then where the time has any a `T` in
/// either case and the parts of the time. A part is decimal digits, a
/// fraction of digits after a `.` or a `,` where it has one, and an ASCII
/// letter. At least one part is given, and a `T` is followed by one.
/// Nothing where `text` is not written so: a sign, a space, an empty number
/// or a fraction with no digits among it.
///
/// Which letters are taken, in which order, how often, and where a
/// fraction may be, is the reader's: `P1Y1Y` is two parts here.
///
/// ```
/// use lunarlight_units::time::iso8601::parts;
///
/// let written = parts("P1dT2,5h").unwrap();
/// let read: Vec<_> = written
///     .iter()
///     .map(|part| (part.whole(), part.fraction(), part.letter(), part.timed()))
///     .collect();
/// assert_eq!(read, [("1", None, 'D', false), ("2", Some("5"), 'H', true)]);
/// assert_eq!(parts("PT"), None);
/// ```
#[must_use]
pub fn parts(text: &str) -> Option<Vec<Part<'_>>> {
    let rest = text.strip_prefix(['P', 'p'])?;
    let (date, time) = match rest.split_once(['T', 't']) {
        Some((date, time)) => (date, Some(time)),
        None => (rest, None),
    };
    let mut parts = Vec::new();
    walk(date, false, &mut parts)?;
    if let Some(time) = time {
        let before = parts.len();
        walk(time, true, &mut parts)?;
        if parts.len() == before {
            return None;
        }
    }
    (!parts.is_empty()).then_some(parts)
}

/// The parts `written` holds, each a number and a letter, added to `parts`.
fn walk<'a>(written: &'a str, timed: bool, parts: &mut Vec<Part<'a>>) -> Option<()> {
    let mut rest = written;
    while !rest.is_empty() {
        let at = rest.find(|character: char| character.is_ascii_alphabetic())?;
        let (number, after) = rest.split_at(at);
        let mut after = after.chars();
        let letter = after.next()?.to_ascii_uppercase();
        let (whole, fraction) = match number.split_once(['.', ',']) {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (number, None),
        };
        if !digits(whole) || !fraction.is_none_or(digits) {
            return None;
        }
        parts.push(Part {
            whole,
            fraction,
            letter,
            timed,
        });
        rest = after.as_str();
    }
    Some(())
}

/// Whether `text` is decimal digits, one at least.
fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `duration` as ISO 8601 writes it: `PT`, then its hours, minutes and
/// seconds, each left out where it is none, and `PT0S` for no time at all.
/// Seconds have their fraction after a `.`, to the nanosecond and without
/// zeros after its last digit: `PT1H2M3S`, `PT1H30M`, `PT0.25S`. A length
/// of a day or more is written in hours, `PT36H`, since what reads it as
/// days on a calendar may count a day as other than 24 hours.
///
/// ```
/// use core::time::Duration;
///
/// use lunarlight_units::time::iso8601::write;
///
/// assert_eq!(write(Duration::from_secs(5_400)), "PT1H30M");
/// assert_eq!(write(Duration::from_millis(250)), "PT0.25S");
/// assert_eq!(write(Duration::ZERO), "PT0S");
/// ```
#[must_use]
pub fn write(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let nanoseconds = duration.subsec_nanos();
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    let mut written = String::from("PT");
    if hours != 0 {
        written.push_str(&hours.to_string());
        written.push('H');
    }
    if minutes != 0 {
        written.push_str(&minutes.to_string());
        written.push('M');
    }
    if seconds != 0 || nanoseconds != 0 || (hours == 0 && minutes == 0) {
        written.push_str(&seconds.to_string());
        if nanoseconds != 0 {
            let fraction = format!("{nanoseconds:09}");
            written.push('.');
            written.push_str(fraction.trim_end_matches('0'));
        }
        written.push('S');
    }
    written
}

#[cfg(test)]
mod tests;
