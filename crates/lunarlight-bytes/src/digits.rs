//! Decimal digits read as a number: the one test of "is this a number"
//! and the one reading of its value within a bound, which every reader of
//! a count, a port, a length or a date's field asks.
//!
//! Each is written over ASCII digits alone, as a protocol writes a number,
//! so a digit of another script is none. A value is read within the bound
//! the caller names, and refused past it, so that no reader saturates or
//! wraps where another refuses.

/// Whether `text` is ASCII digits, one at least.
///
/// ```
/// use lunarlight_bytes::digits;
///
/// assert!(digits("0042"));
/// assert!(!digits(""));
/// assert!(!digits("4.2"));
/// assert!(!digits("٣"));
/// ```
#[must_use]
pub fn digits(text: impl AsRef<[u8]>) -> bool {
    let text = text.as_ref();
    !text.is_empty() && text.iter().all(u8::is_ascii_digit)
}

/// How many ASCII digits `text` starts with, none where it does not start
/// with one: where a number written before something else ends.
///
/// ```
/// use lunarlight_bytes::leading_digits;
///
/// assert_eq!(leading_digits("2026-12-30"), 4);
/// assert_eq!(leading_digits("v1"), 0);
/// ```
#[must_use]
pub fn leading_digits(text: impl AsRef<[u8]>) -> usize {
    text.as_ref()
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

/// The number the ASCII digits `text` write, zeros before them taken as
/// nothing; nothing where `text` is not [`digits`] or the number is past
/// `most`.
///
/// ```
/// use lunarlight_bytes::decimal;
///
/// assert_eq!(decimal("0042", 100), Some(42));
/// assert_eq!(decimal("101", 100), None);
/// assert_eq!(decimal("+1", 100), None);
/// assert_eq!(decimal("18446744073709551616", u64::MAX), None);
/// ```
#[must_use]
pub fn decimal(text: impl AsRef<[u8]>, most: u64) -> Option<u64> {
    let text = text.as_ref();
    if !digits(text) {
        return None;
    }
    text.iter().try_fold(0_u64, |sum, digit| {
        sum.checked_mul(10)?
            .checked_add(u64::from(digit.saturating_sub(b'0')))
            .filter(|sum| *sum <= most)
    })
}

#[cfg(test)]
mod tests {
    use super::{decimal, digits, leading_digits};

    #[test]
    fn digits_are_ascii_digits_one_at_least() {
        for text in ["0", "9", "0123456789", "000"] {
            assert!(digits(text), "{text}");
            assert!(digits(text.as_bytes()), "{text}");
        }
        for text in [
            "", " 1", "1 ", "-1", "+1", "1.0", "1e3", "/", ":", "٣", "１",
        ] {
            assert!(!digits(text), "{text}");
        }
    }

    #[test]
    fn leading_digits_end_where_a_digit_does_not_follow() {
        assert_eq!(leading_digits(""), 0);
        assert_eq!(leading_digits("a1"), 0);
        assert_eq!(leading_digits("12a3"), 2);
        assert_eq!(leading_digits("123"), 3);
        assert_eq!(leading_digits("1٣"), 1);
    }

    #[test]
    fn a_decimal_is_read_within_its_bound() {
        assert_eq!(decimal("0", 0), Some(0));
        assert_eq!(decimal("1", 0), None);
        assert_eq!(decimal("0099", 99), Some(99));
        assert_eq!(decimal("100", 99), None);
        assert_eq!(decimal("18446744073709551615", u64::MAX), Some(u64::MAX));
        assert_eq!(decimal("18446744073709551616", u64::MAX), None);
        assert_eq!(decimal("99999999999999999999999", u64::MAX), None);
        assert_eq!(decimal(b"255".as_slice(), 255), Some(255));
        for text in ["", "1a", "a1", " 1", "-0", "1_000", "٣"] {
            assert_eq!(decimal(text, u64::MAX), None, "{text}");
        }
    }
}
