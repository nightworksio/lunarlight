//! The functions for dates and times.

use icu_calendar::{Date, Iso};
use icu_datetime::DateTimeFormatter;
use icu_datetime::fieldsets::builder::{DateFields, FieldSetBuilder};
use icu_datetime::input::{DateTime, Time};
use icu_datetime::options::{Length, TimePrecision};
use icu_locale_core::extensions::unicode::{Value as Keyword, key, value};

use crate::function::{Asked, Call, Resolved};
use crate::{FunctionErrorKind, Value, localize};

/// The options that go with a date to the next function for dates. The others
/// say how one function writes it.
const KEPT: [&str; 3] = ["calendar", "hour12", "timeZone"];

/// `:date`, `:time` and `:datetime`
///
/// The time is written as it is in the value. No clock and no time zone of the
/// machine has a say in it, so a message is the same wherever it is written.
pub(crate) fn format(name: &str, call: &Call) -> Result<Resolved, FunctionErrorKind> {
    let operand = call.operand.ok_or(FunctionErrorKind::BadOperand)?;
    let Value::Text(text) = &operand.value else {
        return Err(FunctionErrorKind::BadOperand);
    };
    let (moment, offset) = read(text).ok_or(FunctionErrorKind::BadOperand)?;
    let mut asked = Asked {
        options: operand.options.clone(),
        errors: Vec::new(),
    };
    asked
        .options
        .retain(|name, _| KEPT.contains(&name.as_str()));
    for (name, value) in &call.options {
        let kept = KEPT.contains(&name.as_str());
        if kept || !call.variable.contains(name) {
            asked.options.insert(name.clone(), value.clone());
        } else {
            asked.errors.push(FunctionErrorKind::BadOption);
        }
    }
    let zone = asked.take("timeZone", |zone| Some(zone.to_owned()));
    match (zone.as_deref(), offset) {
        (Some("input"), None) => asked.errors.push(FunctionErrorKind::BadOperand),
        // Another zone means another time, and the rules of every time zone
        // are not here to say which.
        (Some(zone), Some(offset)) if zone != "input" && same(zone) != Some(offset) => {
            return Err(FunctionErrorKind::BadOption);
        }
        _ => {}
    }
    if asked.options.contains_key("timeZoneStyle") {
        asked.errors.push(FunctionErrorKind::UnsupportedOperation);
    }
    let mut fields = FieldSetBuilder::new();
    let (date, length, time) = match name {
        "date" => ("fields", "length", ""),
        "time" => ("", "", "precision"),
        _ => ("dateFields", "dateLength", "timePrecision"),
    };
    if !date.is_empty() {
        fields.date_fields = asked.take(date, date_fields).or(Some(DateFields::YMD));
        fields.length = asked.take(length, date_length);
    }
    if !time.is_empty() {
        let precision = asked.take(time, time_precision);
        fields.time_precision = precision.or(Some(TimePrecision::Minute));
    }
    let mut locale = localize::icu(call.locale);
    let keywords = &mut locale.extensions.unicode.keywords;
    let hours = asked.take("hour12", |hour12| match hour12 {
        "true" => Some(value!("h12")),
        "false" => Some(value!("h23")),
        _ => None,
    });
    if let Some(hours) = hours {
        keywords.set(key!("hc"), hours);
    }
    let calendar = asked.take("calendar", |name| Keyword::try_from_str(name).ok());
    if let Some(calendar) = calendar {
        keywords.set(key!("ca"), calendar);
    }
    let fields = fields.build_composite_datetime();
    let fields = fields.map_err(|_| FunctionErrorKind::UnsupportedOperation)?;
    let formatter = DateTimeFormatter::try_new(locale.into(), fields);
    let formatter = formatter.map_err(|_| FunctionErrorKind::UnsupportedOperation)?;
    Ok(Resolved {
        options: asked.options,
        direction: Some(call.locale.direction()),
        errors: asked.errors,
        ..Resolved::new(operand.value.clone(), formatter.format(&moment).to_string())
    })
}

fn date_fields(name: &str) -> Option<DateFields> {
    Some(match name {
        "weekday" => DateFields::E,
        "day-weekday" => DateFields::DE,
        "month-day" => DateFields::MD,
        "month-day-weekday" => DateFields::MDE,
        "year-month-day" => DateFields::YMD,
        "year-month-day-weekday" => DateFields::YMDE,
        _ => return None,
    })
}

fn date_length(name: &str) -> Option<Length> {
    Some(match name {
        "long" => Length::Long,
        "medium" => Length::Medium,
        "short" => Length::Short,
        _ => return None,
    })
}

fn time_precision(name: &str) -> Option<TimePrecision> {
    Some(match name {
        "hour" => TimePrecision::Hour,
        "minute" => TimePrecision::Minute,
        "second" => TimePrecision::Second,
        _ => return None,
    })
}

/// A date with or without a time, and its offset from UTC when it has
/// one: `2026-01-02T15:04:06+01:00`.
fn read(text: &str) -> Option<(DateTime<Iso>, Option<&str>)> {
    let (date, time) = text.split_once('T').unwrap_or((text, "00:00:00"));
    let (year, date) = date.split_once('-')?;
    let (month, day) = date.split_once('-')?;
    let year = digits(year, 4).filter(|year| *year > 0)?;
    let date = Date::try_new_iso(year, digits(month, 2)?, digits(day, 2)?).ok()?;
    let zone = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let (time, zone) = time.split_at(zone);
    let offset = match zone {
        "" => None,
        zone => Some(same(zone)?),
    };
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    // What is smaller than a second is never written.
    digits::<u16>(fraction, fraction.len().min(3))?;
    let (hour, time) = time.split_once(':')?;
    let (minute, second) = time.split_once(':')?;
    let time = Time::try_new(digits(hour, 2)?, digits(minute, 2)?, digits(second, 2)?, 0);
    let time = time.ok()?;
    Some((DateTime { date, time }, offset))
}

/// A time zone that is written as an offset from UTC, as one that is the same
/// always is.
fn same(zone: &str) -> Option<&str> {
    if ["Z", "UTC", "-00:00"].contains(&zone) {
        return Some("+00:00");
    }
    let (hours, minutes) = zone.strip_prefix(['+', '-'])?.split_once(':')?;
    digits::<u8>(hours, 2)?;
    digits::<u8>(minutes, 2)?;
    Some(zone)
}

fn digits<T: std::str::FromStr>(text: &str, length: usize) -> Option<T> {
    let digits = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}
