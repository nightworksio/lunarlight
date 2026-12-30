//! What a plain scalar is to a reader of YAML 1.1, beyond what the core
//! schema of YAML 1.2 reads.
//!
//! The types and their forms are those of <https://yaml.org/type/>. Its readers
//! differ on some: whether a word may mix its cases, whether a number in base
//! 60 may start with `0`, whether an exponent needs its sign, whether a date
//! alone may leave out a `0`. What any of them takes for more than text is
//! taken here, since what asks quotes a text that is, and quotes make it the
//! same text to them all.

use std::ops::RangeInclusive;

/// Whether a reader of YAML 1.1 takes the plain scalar `text`, which the
/// core schema reads as text, for anything else.
pub(crate) fn typed(text: &str) -> bool {
    word(text) || number(text) || moment(text)
}

/// Whether `text` is a word of a boolean, the merge key or the key of a
/// mapping's default value. The definition lists a word in small letters,
/// with a capital first and in capitals, and some readers take any mix.
fn word(text: &str) -> bool {
    const BOOLEANS: [&str; 8] = ["y", "yes", "n", "no", "on", "off", "true", "false"];
    matches!(text, "<<" | "=") || BOOLEANS.iter().any(|word| text.eq_ignore_ascii_case(word))
}

/// Whether `text` is an integer in base 2, 8, 10, 16 or 60, or a float in
/// base 10 or 60. A `_` may stand among the digits of each.
fn number(text: &str) -> bool {
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let based = [("0b", 2), ("0x", 16)].into_iter().any(|(prefix, radix)| {
        unsigned
            .strip_prefix(prefix)
            .is_some_and(|digits| !digits.is_empty() && spaced(digits, |each| each.is_digit(radix)))
    });
    based || decimal(unsigned)
}

/// Whether every character of `text` is a `_` or one that `is` accepts.
fn spaced(text: &str, is: impl Fn(char) -> bool) -> bool {
    text.chars().all(|each| each == '_' || is(each))
}

/// Whether `unsigned` is a number written in decimal digits: `1_000`, which is
/// base 8 after a `0` and which some readers take as `1,000`, `1:30` and
/// `1:30.5` in base 60, or a float, which the definition lets hold any digits
/// and points after its first point.
fn decimal(unsigned: &str) -> bool {
    let end = unsigned
        .find(|each: char| !matches!(each, '_' | ',') && !each.is_ascii_digit())
        .unwrap_or(unsigned.len());
    let (whole, rest) = unsigned.split_at(end);
    let counts = whole.starts_with(|first: char| first.is_ascii_digit());
    if counts && rest.is_empty() {
        return true;
    }
    if let Some(sixtieths) = rest.strip_prefix(':') {
        let (sixtieths, fraction) = sixtieths.split_once('.').unwrap_or((sixtieths, ""));
        return counts
            && sixtieths.split(':').all(sixtieth)
            && spaced(fraction, |each| each.is_ascii_digit());
    }
    let Some(fraction) = rest.strip_prefix('.') else {
        return false;
    };
    let (fraction, exponent) = match fraction.split_once(['e', 'E']) {
        Some((fraction, exponent)) => (fraction, Some(exponent)),
        None => (fraction, None),
    };
    (counts || whole.is_empty())
        && spaced(fraction, |each| each == '.' || each.is_ascii_digit())
        && exponent.is_none_or(|exponent| {
            let power = exponent.strip_prefix(['-', '+']).unwrap_or(exponent);
            digits(power, 1..=usize::MAX)
        })
}

/// Whether `text` is a digit of base 60, `0` to `59`, its first `0` written
/// or not.
fn sixtieth(text: &str) -> bool {
    match text.as_bytes() {
        [ones] => ones.is_ascii_digit(),
        [tens, ones] => matches!(tens, b'0'..=b'5') && ones.is_ascii_digit(),
        _ => false,
    }
}

/// Whether `text` is decimal digits alone, and as many as `count` holds,
/// which is one at least.
fn digits(text: &str, count: RangeInclusive<usize>) -> bool {
    count.contains(&text.len()) && lunarlight_bytes::digits(text)
}

/// Whether `text` is a date, or a date and a time of day.
fn moment(text: &str) -> bool {
    let mut parts = text.splitn(3, '-');
    let (Some(year), Some(month), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let end = rest
        .find(|each: char| !each.is_ascii_digit())
        .unwrap_or(rest.len());
    let (day, rest) = rest.split_at(end);
    digits(year, 4..=4)
        && digits(month, 1..=2)
        && digits(day, 1..=2)
        && (rest.is_empty() || time(rest))
}

/// Whether `rest`, what follows a date, is a time of day with what parts
/// the two, a `T` or white space, and a zone or none: `T21:59:43.10-05:00`.
fn time(rest: &str) -> bool {
    // The day takes every digit, so `rest` starts with what parts the two;
    // anything but a `T` or white space starts an hour that is no number.
    let clock = rest
        .strip_prefix(['T', 't'])
        .unwrap_or_else(|| rest.trim_start_matches([' ', '\t']));
    let mut parts = clock.splitn(3, ':');
    let (Some(hour), Some(minute), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let Some((second, rest)) = rest.split_at_checked(2) else {
        return false;
    };
    let rest = match rest.strip_prefix('.') {
        Some(fraction) => fraction.trim_start_matches(|each: char| each.is_ascii_digit()),
        None => rest,
    };
    digits(hour, 1..=2) && digits(minute, 2..=2) && digits(second, 2..=2) && zone(rest)
}

/// Whether `rest`, what follows a time of day, is nothing, or a zone with
/// or without white space before it: `Z`, `-5`, `+05:30`, and `+0530`, which
/// some readers take too.
fn zone(rest: &str) -> bool {
    let zone = rest.trim_start_matches([' ', '\t']);
    let Some(offset) = zone.strip_prefix(['-', '+']) else {
        return matches!(zone, "" | "Z");
    };
    match offset.split_once(':') {
        Some((hours, minutes)) => {
            digits(hours, 1..=2) && (minutes.is_empty() || digits(minutes, 2..=2))
        }
        None => digits(offset, 1..=4),
    }
}

#[cfg(test)]
mod tests;
