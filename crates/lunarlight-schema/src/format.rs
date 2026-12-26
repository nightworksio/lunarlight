//! `format` as an assertion: whether a string is of the format a schema
//! names, for a caller that asks for the format-assertion vocabulary.
//!
//! JSON Schema 2020-12 reads `format` as a word about a value by default,
//! and so does a [`Schema`](crate::Schema) until a caller turns assertion
//! on. Then a string of one of the [`FORMATS`] that is not of it is off
//! its schema, and a format of any other name stays a word. Each is read as
//! the RFC that section 7.3 of the validation specification names defines
//! it, and the TypeScript package reads each the same way, so a string is
//! of a format in both or in neither.

mod email;
mod idna;
mod uri;

use lunarlight_calendar::days_in;
use lunarlight_http::idempotency::is_uuid;
use lunarlight_json::Pointer;

use crate::regex::Regex;

/// Every format asserted, in the order section 7.3 of JSON Schema's
/// validation specification lists them. A format of another name asserts
/// nothing, asserted or not.
pub const FORMATS: [&str; 19] = [
    "date-time",
    "date",
    "time",
    "duration",
    "email",
    "idn-email",
    "hostname",
    "idn-hostname",
    "ipv4",
    "ipv6",
    "uri",
    "uri-reference",
    "iri",
    "iri-reference",
    "uuid",
    "uri-template",
    "json-pointer",
    "relative-json-pointer",
    "regex",
];

/// Whether `text` is of `format`, or `None` where `format` is none of
/// [`FORMATS`]. A `regex` compiles to at most `pattern` instructions, as a
/// `pattern` does.
pub(crate) fn holds(format: &str, text: &str, pattern: usize) -> Option<bool> {
    Some(match format {
        "date-time" => date_time(text),
        "date" => Cursor::new(text).whole(Cursor::date),
        "time" => Cursor::new(text).whole(Cursor::time),
        "duration" => duration(text),
        "email" => email::email(text, false),
        "idn-email" => email::email(text, true),
        "hostname" => idna::hostname(text),
        "idn-hostname" => idna::idn_hostname(text),
        "ipv4" => matches!(lunarlight_ip::read(text), Ok(std::net::IpAddr::V4(_))),
        "ipv6" => matches!(lunarlight_ip::read(text), Ok(std::net::IpAddr::V6(_))),
        "uri" => uri::reference(text, uri::Form::Uri),
        "uri-reference" => uri::reference(text, uri::Form::UriReference),
        "iri" => uri::reference(text, uri::Form::Iri),
        "iri-reference" => uri::reference(text, uri::Form::IriReference),
        "uuid" => is_uuid(text),
        "uri-template" => uri::template(text),
        "json-pointer" => json_pointer(text),
        "relative-json-pointer" => relative_json_pointer(text),
        "regex" => Regex::new(text, pattern).is_ok(),
        _ => return None,
    })
}

/// Whether `text` is a `date-time`: a moment as RFC 3339 writes one, a full
/// date, `T` in either case, and a full time with its offset, a leap second
/// taken where UTC adds one. It is the format of that name, for a reader of
/// a value that has no schema.
#[must_use]
pub fn is_date_time(text: &str) -> bool {
    date_time(text)
}

/// Whether `text` is a `uri`: a reference with a scheme, each part of it in
/// the grammar of RFC 3986. It is the format of that name, for a reader of
/// a value that has no schema.
#[must_use]
pub fn is_uri(text: &str) -> bool {
    uri::reference(text, uri::Form::Uri)
}

/// Whether `text` is a `uri-reference`: a URI, or a reference relative to
/// one, the empty text among them, by the grammar of RFC 3986. It is the
/// format of that name, for a reader of a value that has no schema.
#[must_use]
pub fn is_uri_reference(text: &str) -> bool {
    uri::reference(text, uri::Form::UriReference)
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

/// `date-time`: a full date, `T` in either case, and a full time.
fn date_time(text: &str) -> bool {
    Cursor::new(text).whole(|cursor| {
        cursor.date()?;
        cursor.eat(b'T')?;
        cursor.time()
    })
}

/// `duration`, by the grammar of RFC 3339's appendix A: `P`, then weeks
/// alone, or years, months and days in that order, each after the one
/// before it, and a `T` with hours, minutes and seconds in the same way.
/// Its letters are in either case, as ABNF reads a quoted letter.
fn duration(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    let Some(rest) = upper.strip_prefix('P') else {
        return false;
    };
    let (date, time) = match rest.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (rest, None),
    };
    let Some(date) = units(date) else {
        return false;
    };
    let timed = match time.map(units) {
        None => false,
        Some(Some(time)) if !time.is_empty() && "HMS".contains(time.as_str()) => true,
        Some(_) => return false,
    };
    match date.as_str() {
        "W" => !timed,
        "" => timed,
        date => "YMD".contains(date),
    }
}

/// The letters of `part`, a run of numbers each with a letter after it,
/// or `None` where it is not one.
fn units(part: &str) -> Option<String> {
    let mut letters = String::new();
    let mut digits = 0_usize;
    for character in part.chars() {
        if character.is_ascii_digit() {
            digits = digits.saturating_add(1);
        } else if character.is_ascii_uppercase() && digits > 0 {
            letters.push(character);
            digits = 0;
        } else {
            return None;
        }
    }
    (digits == 0).then_some(letters)
}

/// `json-pointer`: empty, or each token after a `/`, every `~` followed by
/// `0` or `1` (RFC 6901), as `json` reads one, however long or deep.
fn json_pointer(text: &str) -> bool {
    let unbounded = lunarlight_json::Limits::new()
        .bytes(usize::MAX)
        .depth(usize::MAX);
    Pointer::parse_within(text, &unbounded).is_ok()
}

/// `relative-json-pointer`: a number of levels up, in decimal without a
/// leading zero, an index moved by `+` or `-` and a number where one is
/// written, and then `#` or a JSON Pointer (the Relative JSON Pointer
/// draft that 2020-12 names).
fn relative_json_pointer(text: &str) -> bool {
    let Some(rest) = decimal(text) else {
        return false;
    };
    let rest = match rest.strip_prefix(['+', '-']) {
        Some(moved) => match decimal(moved) {
            Some(after) if !moved.starts_with('0') => after,
            _ => return false,
        },
        None => rest,
    };
    rest == "#" || json_pointer(rest)
}

/// What follows the decimal number `text` starts with, where it is written
/// with no zero before its first digit.
fn decimal(text: &str) -> Option<&str> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let rest = text.get(digits..)?;
    match digits {
        0 => None,
        1 => Some(rest),
        _ => (!text.starts_with('0')).then_some(rest),
    }
}

#[cfg(test)]
mod tests;
