//! The numbers of a version, read within what a scheme's readers hold.

use lunarlight_bytes::decimal;

use crate::Error;

/// The most a number of `SemVer`, PEP 440 or a tag may be: what an unsigned
/// 64-bit integer holds, as the readers of those schemes hold one.
pub(crate) const MOST_UNSIGNED: u64 = u64::MAX;

/// The most a number of Composer may be: what PHP's integer holds, as the
/// `version_compare` Composer orders with reads one.
pub(crate) const MOST_SIGNED: u64 = i64::MAX.unsigned_abs();

/// The value of `digits`, ASCII digits that start at byte `at` of the text,
/// leading zeros taken as nothing, as `bytes` reads every number.
///
/// # Errors
///
/// [`Error::TooLarge`] past `most`.
pub(crate) fn number(digits: &str, at: usize, most: u64) -> Result<u64, Error> {
    decimal(digits, most).ok_or(Error::TooLarge { at })
}

/// The number `text` is, where it is ASCII digits and nothing else and no
/// larger than [`MOST_UNSIGNED`]: a number that cannot be read whole is one whose
/// order is not asserted.
pub(crate) fn whole(text: &str) -> Option<u64> {
    decimal(text, MOST_UNSIGNED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_up_to_what_its_scheme_holds() {
        assert_eq!(number("0", 0, MOST_UNSIGNED), Ok(0));
        assert_eq!(number("007", 0, MOST_UNSIGNED), Ok(7));
        assert_eq!(
            number("18446744073709551615", 0, MOST_UNSIGNED),
            Ok(u64::MAX)
        );
        assert_eq!(
            number("18446744073709551616", 3, MOST_UNSIGNED),
            Err(Error::TooLarge { at: 3 })
        );
        assert_eq!(
            number("9223372036854775807", 0, MOST_SIGNED),
            Ok(MOST_SIGNED)
        );
        assert_eq!(
            number("9223372036854775808", 1, MOST_SIGNED),
            Err(Error::TooLarge { at: 1 })
        );
    }

    #[test]
    fn a_whole_number_is_digits_alone_and_held() {
        assert_eq!(whole("0"), Some(0));
        assert_eq!(whole("007"), Some(7));
        assert_eq!(whole("18446744073709551615"), Some(u64::MAX));
        for text in ["", "a1", "1a", "1.0", "18446744073709551616"] {
            assert_eq!(whole(text), None, "{text}");
        }
    }
}
