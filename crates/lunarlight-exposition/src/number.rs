//! Numbers as Prometheus reads and writes them.

use std::fmt::Write as _;
use std::ops::Range;

/// The number `text` writes, as Prometheus reads one in a sample: digits
/// with a point and an exponent, or `Inf`, `Infinity` and `NaN` in any
/// case, the infinities with a sign. A number past the largest double is
/// none, and neither is one in hexadecimal.
///
/// ```
/// use lunarlight_exposition::number;
///
/// assert_eq!(number::read("+Inf"), Some(f64::INFINITY));
/// assert_eq!(number::read("1e400"), None);
/// assert_eq!(number::read("0x10"), None);
/// ```
#[must_use]
pub fn read(text: &str) -> Option<f64> {
    let value: f64 = text.parse().ok()?;
    let digits = text.contains(|character: char| character.is_ascii_digit());
    let signed = text.starts_with(['+', '-']);
    match (value.is_finite(), value.is_nan()) {
        (true, _) => Some(value),
        // A sign before `NaN` says nothing, and Prometheus reads none.
        (false, true) => (!signed).then_some(f64::NAN),
        (false, false) => (!digits).then_some(value),
    }
}

/// `value` as the bound of a bucket or as a quantile, in the one spelling
/// `OpenMetrics` gives it and Prometheus stores: always with a point or an
/// exponent, `1.0` and not `1`.
///
/// ```
/// use lunarlight_exposition::number;
///
/// assert_eq!(number::bound(10.0), "10.0");
/// assert_eq!(number::bound(0.005), "0.005");
/// assert_eq!(number::bound(1e6), "1e+06");
/// assert_eq!(number::bound(f64::INFINITY), "+Inf");
/// ```
#[must_use]
pub fn bound(value: f64) -> String {
    let mut out = general(value);
    if value.is_finite() && !out.contains(['.', 'e']) {
        out.push_str(".0");
    }
    out
}

/// `value` as Go's `%g` writes it: its shortest digits, in exponent form
/// from `1e+06` up and below `0.0001`.
#[must_use]
pub fn general(value: f64) -> String {
    written(value, -4..6)
}

/// `value` as its shortest digits that read back as it, with an exponent of
/// at least two digits where the power of ten of its first digit is not
/// among `plain`; `NaN`, `+Inf` and `-Inf` as Prometheus spells them.
#[must_use]
pub fn written(value: f64, plain: Range<i32>) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        let positive = value.is_sign_positive();
        return if positive { "+Inf" } else { "-Inf" }.to_owned();
    }
    let scientific = format!("{value:e}");
    let (digits, power) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let power: i32 = power.parse().unwrap_or_default();
    if value == 0.0 || plain.contains(&power) {
        return format!("{value}");
    }
    let sign = if power < 0 { '-' } else { '+' };
    let mut out = digits.to_owned();
    let _ = write!(out, "e{sign}{:02}", power.unsigned_abs());
    out
}

/// `milliseconds` since 1970 as seconds, with three decimals where they are
/// not whole, as Prometheus' API writes a moment.
///
/// ```
/// use lunarlight_exposition::number;
///
/// assert_eq!(number::seconds(1_500), "1.500");
/// assert_eq!(number::seconds(-2_000), "-2");
/// ```
#[must_use]
pub fn seconds(milliseconds: i64) -> String {
    let sign = if milliseconds < 0 { "-" } else { "" };
    let size = milliseconds.unsigned_abs();
    let (whole, part) = (size.div_euclid(1000), size.rem_euclid(1000));
    if part == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part:03}")
    }
}

/// The moment `seconds` since 1970 is, in milliseconds, what is less than
/// one left out; none where it is no number, or past what an `i64` holds.
///
/// A double of seconds may lie just below the decimal it was read from, as
/// the one nearest `1.001` does, and is then a millisecond early: a moment
/// that is still text is read exactly by [`moment`].
#[must_use]
pub fn milliseconds(seconds: f64) -> Option<i64> {
    whole(seconds * 1000.0)
}

/// The moment `text` writes in seconds since 1970, in milliseconds, read
/// from its digits: its whole seconds times a thousand and the first three
/// digits of its fraction, the rest cut, with its sign and its exponent.
/// None where it is no finite number [`read`] takes, or past what an `i64`
/// holds.
///
/// The digits are read and not a double, so that what [`seconds`] writes
/// reads back as itself: the double nearest `1.001` lies below it, and a
/// thousand times it is cut to `1000`.
///
/// ```
/// use lunarlight_exposition::number;
///
/// assert_eq!(number::moment("1.001"), Some(1_001));
/// assert_eq!(number::moment("-1.0019"), Some(-1_001));
/// assert_eq!(number::moment("1.5e3"), Some(1_500_000));
/// assert_eq!(number::moment("Inf"), None);
/// ```
#[must_use]
pub fn moment(text: &str) -> Option<i64> {
    let (negative, unsigned) = signed(text);
    let (digits, power) = match unsigned.split_once(['e', 'E']) {
        Some((digits, power)) => (digits, exponent(power)?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let decimal = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty()) || !decimal(whole) || !decimal(fraction) {
        return None;
    }
    // The milliseconds are the digits as one number times ten to `shift`.
    let shift = power
        .saturating_add(3)
        .saturating_sub(i64::try_from(fraction.len()).ok()?);
    let count = whole.len().saturating_add(fraction.len());
    let cut = usize::try_from(shift.min(0).unsigned_abs()).unwrap_or(usize::MAX);
    let mut size = 0_u64;
    for byte in whole
        .bytes()
        .chain(fraction.bytes())
        .take(count.saturating_sub(cut))
    {
        let digit = char::from(byte).to_digit(10)?;
        size = size.checked_mul(10)?.checked_add(u64::from(digit))?;
    }
    if size > 0 {
        for _ in 0..shift.max(0) {
            size = size.checked_mul(10)?;
        }
    }
    if negative {
        0_i64.checked_sub_unsigned(size)
    } else {
        i64::try_from(size).ok()
    }
}

/// Whether `text` starts with `-`, and what follows its sign.
fn signed(text: &str) -> (bool, &str) {
    match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    }
}

/// The power of ten `text` writes after an `e`: a sign and digits, held to
/// what an `i64` holds, which is past every moment either way.
fn exponent(text: &str) -> Option<i64> {
    let (negative, digits) = signed(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let size = digits.bytes().fold(0_i64, |size, byte| {
        let digit = char::from(byte).to_digit(10).unwrap_or_default();
        size.saturating_mul(10).saturating_add(i64::from(digit))
    });
    Some(if negative {
        size.saturating_neg()
    } else {
        size
    })
}

/// `value` without what follows its point; none where it is no number, or
/// past what an `i64` holds.
///
/// ```
/// use lunarlight_exposition::number;
///
/// assert_eq!(number::whole(-2.75), Some(-2));
/// assert_eq!(number::whole(1e19), None);
/// ```
#[must_use]
pub fn whole(value: f64) -> Option<i64> {
    /// How many bits of a double hold its digits, below its power of two.
    const DIGITS: u32 = 52;
    /// How many bits are left above those and the first digit.
    const ABOVE: u32 = 11;
    let bits = value.to_bits();
    let power = u32::try_from((bits >> DIGITS) & 0x7ff).ok()?;
    // The first digit of a double is always 1, and is not written.
    let digits = (bits & 0x000f_ffff_ffff_ffff).saturating_add(0x0010_0000_0000_0000);
    // A double is its digits times two to its power, whose bias is 1023.
    let size = match power.checked_sub(1023) {
        None => 0,
        // From the top of the 64 bits down to where the power has them.
        Some(up) if up < 63 => (digits << ABOVE) >> 63_u32.saturating_sub(up),
        Some(63) if bits == (-9_223_372_036_854_775_808.0_f64).to_bits() => {
            return Some(i64::MIN);
        }
        Some(_) => return None,
    };
    let size = i64::try_from(size).ok()?;
    Some(if value.is_sign_negative() {
        size.saturating_neg()
    } else {
        size
    })
}

/// The double nearest to `value`, which is `value` itself up to two to the
/// fifty-third.
#[must_use]
pub fn double(value: i64) -> f64 {
    /// How many times the high half counts.
    const HIGH: f64 = 4_294_967_296.0;
    // Each half is a double exactly, so their sum is rounded once.
    let high = i32::try_from(value >> 32).unwrap_or_default();
    let low = u32::try_from(value & 0xffff_ffff).unwrap_or_default();
    f64::from(high) * HIGH + f64::from(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_as_prometheus_reads_one() {
        for (text, value) in [
            ("1", 1.0),
            ("+1.5", 1.5),
            (".5", 0.5),
            ("5.", 5.0),
            ("-1e-3", -0.001),
            ("1E5", 100_000.0),
            ("inf", f64::INFINITY),
            ("+Infinity", f64::INFINITY),
            ("-INF", f64::NEG_INFINITY),
        ] {
            assert_eq!(read(text), Some(value), "{text}");
        }
        assert!(read("NaN").is_some_and(f64::is_nan));
        assert!(read("nan").is_some_and(f64::is_nan));
        for text in [
            "", " 1", "1 ", "+NaN", "-nan", "1e400", "-1e400", "0x1", "0x1p3", "1_0", "e5", ".",
            "one",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_bound_has_one_spelling() {
        for (value, spelled) in [
            (1.0, "1.0"),
            (0.0, "0.0"),
            (-1.0, "-1.0"),
            (0.5, "0.5"),
            (100_000.0, "100000.0"),
            (1_000_000.0, "1e+06"),
            (123_456_789.0, "1.23456789e+08"),
            (0.0001, "0.0001"),
            (0.000_01, "1e-05"),
            (1e100, "1e+100"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "+Inf"),
            (f64::NEG_INFINITY, "-Inf"),
        ] {
            assert_eq!(bound(value), spelled);
        }
        assert_eq!(general(1.0), "1");
        assert_eq!(general(1.5e-7), "1.5e-07");
    }

    #[test]
    fn the_powers_written_out_are_the_callers() {
        assert_eq!(written(1e20, -6..21), "100000000000000000000");
        assert_eq!(written(1e21, -6..21), "1e+21");
        assert_eq!(written(0.000_001, -6..21), "0.000001");
        assert_eq!(written(0.000_000_1, -6..21), "1e-07");
        assert_eq!(written(0.0, 5..6), "0");
        assert_eq!(written(1.5, 5..6), "1.5e+00");
        assert_eq!(written(-0.0, -6..21), "-0");
    }

    #[test]
    fn a_moment_is_seconds_with_its_milliseconds() {
        for (moment, spelled) in [
            (0, "0"),
            (1, "0.001"),
            (1_010, "1.010"),
            (1_500, "1.500"),
            (-1_500, "-1.500"),
            (-1, "-0.001"),
            (i64::MIN, "-9223372036854775.808"),
        ] {
            assert_eq!(seconds(moment), spelled);
        }
    }

    #[test]
    fn seconds_are_read_as_whole_milliseconds() {
        assert_eq!(milliseconds(1.5), Some(1500));
        assert_eq!(milliseconds(-1.5), Some(-1500));
        assert_eq!(milliseconds(0.0019), Some(1));
        assert_eq!(milliseconds(-0.0019), Some(-1));
        assert_eq!(milliseconds(1e30), None);
        assert_eq!(milliseconds(-1e30), None);
        assert_eq!(milliseconds(9_223_372_036_854_776.0), None);
        assert_eq!(milliseconds(-9_223_372_036_854_776.0), Some(i64::MIN));
        assert_eq!(milliseconds(f64::NAN), None);
        assert_eq!(milliseconds(f64::INFINITY), None);
    }

    #[test]
    fn a_moment_is_read_from_its_digits() {
        for (text, moment) in [
            ("1.001", 1_001),
            ("-1.001", -1_001),
            ("+1.001", 1_001),
            ("1.0019", 1_001),
            ("-1.0019", -1_001),
            ("1001e-3", 1_001),
            ("1.001E0", 1_001),
            ("1.5e3", 1_500_000),
            ("1.5e+3", 1_500_000),
            ("15e-1", 1_500),
            (".5", 500),
            ("5.", 5_000),
            ("0", 0),
            ("-0", 0),
            ("0.0004", 0),
            ("-0.0009", 0),
            ("0e99999999999999999999", 0),
            ("1e-99999999999999999999", 0),
            ("000001.001000", 1_001),
            ("1767225600.123", 1_767_225_600_123),
            ("9223372036854775.807", i64::MAX),
            ("-9223372036854775.808", i64::MIN),
            ("-9223372036854775.8089", i64::MIN),
        ] {
            assert_eq!(moment(text), Some(moment), "{text}");
        }
        for text in [
            "",
            "+",
            "-",
            ".",
            "e5",
            ".e5",
            "1e",
            "1e+",
            "1e-",
            "1ee5",
            "1e5.0",
            "1.2.3",
            "1.0019x",
            "1xe-5",
            "--1",
            "+-1",
            "1_0",
            " 1",
            "0x10",
            "Inf",
            "-Inf",
            "NaN",
            "9223372036854775.808",
            "-9223372036854775.809",
            "1e16",
            "18446744073709551.616",
            "1e99999999999999999999",
        ] {
            assert_eq!(moment(text), None, "{text}");
        }
    }

    #[test]
    fn a_moment_written_in_seconds_reads_back_as_itself() {
        for at in [
            0,
            1,
            999,
            1_001,
            1_010,
            -1_001,
            1_767_225_600_123,
            i64::MAX,
            i64::MIN,
        ] {
            assert_eq!(moment(&seconds(at)), Some(at), "{at}");
        }
        // A double of the same seconds is a millisecond early.
        assert_eq!(read("1.001").and_then(milliseconds), Some(1_000));
    }

    #[test]
    fn a_double_is_cut_to_a_whole_number_exactly() {
        for (value, cut) in [
            (0.0, 0),
            (-0.0, 0),
            (0.999, 0),
            (-0.999, 0),
            (1.0, 1),
            (1.999, 1),
            (-7.5, -7),
            (4_503_599_627_370_496.0, 4_503_599_627_370_496),
            (4_503_599_627_370_497.0, 4_503_599_627_370_497),
            (9_007_199_254_740_992.0, 9_007_199_254_740_992),
            (4_611_686_018_427_387_904.0, 4_611_686_018_427_387_904),
            (-4_611_686_018_427_387_904.0, -4_611_686_018_427_387_904),
            (-9_223_372_036_854_775_808.0, i64::MIN),
        ] {
            assert_eq!(whole(value), Some(cut), "{value}");
        }
        for value in [
            9_223_372_036_854_775_808.0,
            -1e19,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(whole(value), None, "{value}");
        }
    }

    #[test]
    fn a_whole_number_is_the_nearest_double() {
        for (value, nearest) in [
            (0, 0.0),
            (-1, -1.0),
            (1_767_225_600_123, 1_767_225_600_123.0),
            (-4_294_967_297, -4_294_967_297.0),
            (9_007_199_254_740_993, 9_007_199_254_740_992.0),
            (9_007_199_254_740_995, 9_007_199_254_740_996.0),
            (i64::MAX, 9_223_372_036_854_775_808.0),
            (i64::MIN, -9_223_372_036_854_775_808.0),
        ] {
            assert_eq!(Some(double(value)), Some(nearest), "{value}");
        }
    }
}
