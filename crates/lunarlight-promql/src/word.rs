//! A number and a length of time, as a query and a request write them.

use lunarlight_exposition::number;
use lunarlight_number::double;

/// The units a length of time is written in, the longest first, each with
/// its milliseconds. A year is 365 days and a day 24 hours, always.
const UNITS: [(&str, i64); 7] = [
    ("y", 365 * 24 * 60 * 60 * 1000),
    ("w", 7 * 24 * 60 * 60 * 1000),
    ("d", 24 * 60 * 60 * 1000),
    ("h", 60 * 60 * 1000),
    ("m", 60 * 1000),
    ("s", 1000),
    ("ms", 1),
];

/// The longest length of time, in milliseconds: some 292 years, which is
/// what Prometheus counts in nanoseconds.
const MOST_MILLISECONDS: i64 = 9_223_372_036_854;

/// The length of time `text` is, in milliseconds, such as `5m` or `1h30m`:
/// whole numbers, each with its unit, the longest unit first and each once.
/// None where it is none, or longer than some 292 years.
///
/// ```
/// use lunarlight_promql::duration;
///
/// assert_eq!(duration("1h30m"), Some(5_400_000));
/// assert_eq!(duration("30m1h"), None);
/// assert_eq!(duration("1.5h"), None);
/// ```
#[must_use]
pub fn duration(text: &str) -> Option<i64> {
    if text == "0" {
        return Some(0);
    }
    let mut rest = text;
    let mut units = UNITS.iter();
    let mut total = 0_i64;
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (count, after) = rest.split_at_checked(digits)?;
        let letters = after.bytes().take_while(u8::is_ascii_lowercase).count();
        let (unit, left) = after.split_at_checked(letters)?;
        // The units are gone through once, so one out of order is none.
        let (_, size) = units.find(|(name, _)| *name == unit)?;
        let count: i64 = count.parse().ok()?;
        total = total.checked_add(count.checked_mul(*size)?)?;
        rest = left;
    }
    (total <= MOST_MILLISECONDS).then_some(total)
}

/// Whether `seconds` is a number, and no longer than some 292 years either
/// way.
pub(crate) fn within_longest(seconds: f64) -> bool {
    seconds.abs() <= double(MOST_MILLISECONDS) / 1000.0
}

/// The number `text` is in a query, as Go reads one written in digits: `1`,
/// `1.5e3`, `0x1f`, and `017` which is octal, with a `_` between two digits
/// of a whole one.
pub(crate) fn number(text: &str) -> Option<f64> {
    let lower = text.to_ascii_lowercase();
    if let Some(digits) = lower.strip_prefix("0x") {
        return whole(digits.strip_prefix('_').unwrap_or(digits), 16).map(double);
    }
    if !lower
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'_')
    {
        return number::read(&lower);
    }
    let octal = lower
        .strip_prefix('0')
        .and_then(|rest| whole(rest.strip_prefix('_').unwrap_or(rest), 8));
    if let Some(octal) = octal {
        return Some(double(octal));
    }
    if lower.starts_with('0') {
        // What starts like an octal number and is none has a digit past 7,
        // and is a decimal one, which no `_` may stand in.
        return number::read(&lower);
    }
    // One past an `i64` is the nearest double to its digits.
    whole(&lower, 10)
        .map(double)
        .or_else(|| number::read(&lower))
}

/// The whole number `digits` write in `radix`, a `_` between two of them
/// passed over; none where they are none, or are past an `i64`.
fn whole(digits: &str, radix: u32) -> Option<i64> {
    if digits.starts_with(['_', '+', '-']) || digits.ends_with('_') || digits.contains("__") {
        return None;
    }
    i64::from_str_radix(&digits.replace('_', ""), radix).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_of_time_is_its_units_from_the_longest_on() {
        for (text, milliseconds) in [
            ("0", 0),
            ("0s", 0),
            ("5m", 300_000),
            ("1ms", 1),
            ("1s1ms", 1_001),
            ("1y2w3d4h5m6s7ms", 33_019_506_007),
            ("9223372036s", 9_223_372_036_000),
        ] {
            assert_eq!(duration(text), Some(milliseconds), "{text}");
        }
        for text in [
            "",
            "5",
            "m",
            "5x",
            "5M",
            "1m1h",
            "1m1m",
            "1ms1s",
            "-5m",
            "1.5m",
            "5m ",
            "293y",
            "9223372036855ms",
            "99999999999999999999s",
        ] {
            assert_eq!(duration(text), None, "{text}");
        }
        assert_eq!(duration("9223372036854ms"), Some(MOST_MILLISECONDS));
    }

    #[test]
    fn a_number_is_read_as_go_reads_one() {
        for (text, value) in [
            ("0", 0.0),
            ("1", 1.0),
            ("1.5", 1.5),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e3", 1000.0),
            ("1E-3", 0.001),
            ("1_000", 1000.0),
            ("0x1f", 31.0),
            ("0X_1F", 31.0),
            ("0x1_f", 31.0),
            ("017", 15.0),
            ("0_7", 7.0),
            ("00", 0.0),
            ("08", 8.0),
            ("019", 19.0),
            ("9223372036854775807", 9_223_372_036_854_775_808.0),
            ("9223372036854775808", 9_223_372_036_854_775_808.0),
            ("Inf", f64::INFINITY),
        ] {
            assert_eq!(number(text), Some(value), "{text}");
        }
        assert!(number("NaN").is_some_and(f64::is_nan));
        for text in [
            "1__0",
            "1_",
            "0x",
            "0xg",
            "0x1.5",
            "0x_",
            "0xffffffffffffffff",
            "1_0.5",
            "0_8",
            "9_223_372_036_854_775_808",
            "1e999",
            "1.2.3",
        ] {
            assert_eq!(number(text), None, "{text}");
        }
    }
}
