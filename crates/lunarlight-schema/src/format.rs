//! `format` as an assertion: whether a string is of the format a schema
//! names, for a caller that asks for the format-assertion vocabulary.
//!
//! JSON Schema 2020-12 reads `format` as a word about a value by default,
//! and so does a [`Schema`](crate::Schema) until a caller turns assertion
//! on. Then a string of one of the [`FORMATS`] that is not of it is off
//! its schema, and a format of any other name stays a word. Each is read as
//! the RFC that section 7.3 of the validation specification names defines
//! it, and the TypeScript package reads each the same way, so a string is
//! of a format in both or in neither. A date, a time and a moment are
//! read by `calendar`'s grammar of RFC 3339, and a reference and a
//! template by `http`'s, as every reader of a stranger's text reads them.

mod email;
mod idna;

use lunarlight_calendar::{is_date, is_date_time, is_time};
use lunarlight_http::idempotency::is_uuid;
use lunarlight_http::reference::{
    is_iri, is_iri_reference, is_uri, is_uri_reference, is_uri_template,
};
use lunarlight_json::Pointer;
use lunarlight_units::time::iso8601;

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
        "date-time" => is_date_time(text),
        "date" => is_date(text),
        "time" => is_time(text),
        "duration" => duration(text),
        "email" => email::email(text, false),
        "idn-email" => email::email(text, true),
        "hostname" => idna::hostname(text),
        "idn-hostname" => idna::idn_hostname(text),
        "ipv4" => matches!(lunarlight_ip::read(text), Ok(std::net::IpAddr::V4(_))),
        "ipv6" => matches!(lunarlight_ip::read(text), Ok(std::net::IpAddr::V6(_))),
        "uri" => is_uri(text),
        "uri-reference" => is_uri_reference(text),
        "iri" => is_iri(text),
        "iri-reference" => is_iri_reference(text),
        "uuid" => is_uuid(text),
        "uri-template" => is_uri_template(text),
        "json-pointer" => json_pointer(text),
        "relative-json-pointer" => relative_json_pointer(text),
        "regex" => Regex::new(text, pattern).is_ok(),
        _ => return None,
    })
}

/// `duration`, by the grammar of RFC 3339's appendix A: `P`, then weeks
/// alone, or years, months and days in that order, each after the one
/// before it, and a `T` with hours, minutes and seconds in the same way.
/// Its letters are in either case, as ABNF reads a quoted letter. `units`
/// walks the parts; a number here is digits alone, with no fraction.
fn duration(text: &str) -> bool {
    let Some(parts) = iso8601::parts(text) else {
        return false;
    };
    if parts.iter().any(|part| part.fraction().is_some()) {
        return false;
    }
    let letters = |timed: bool| -> String {
        parts
            .iter()
            .filter(|part| part.timed() == timed)
            .map(iso8601::Part::letter)
            .collect()
    };
    let (date, time) = (letters(false), letters(true));
    let timed = !time.is_empty();
    if timed && !"HMS".contains(time.as_str()) {
        return false;
    }
    match date.as_str() {
        "W" => !timed,
        "" => timed,
        date => "YMD".contains(date),
    }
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
    let Some(rest) = past_number(text) else {
        return false;
    };
    let rest = match rest.strip_prefix(['+', '-']) {
        Some(moved) => match past_number(moved) {
            Some(after) if !moved.starts_with('0') => after,
            _ => return false,
        },
        None => rest,
    };
    rest == "#" || json_pointer(rest)
}

/// What follows the decimal number `text` starts with, where it is written
/// with no zero before its first digit.
fn past_number(text: &str) -> Option<&str> {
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
