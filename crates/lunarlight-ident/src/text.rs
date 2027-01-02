//! What every identifier is read with: its spaces and separators left out,
//! its letters in capitals, and the sums its check digits hold to.

use lunarlight_calendar::days_in;

use crate::{Error, Kind, Scheme};

/// The longest text read, in bytes. The longest identifier here is an IBAN
/// of 34 characters, 42 with a space between each group of four, so a text
/// past this is no identifier however it is spaced, and nothing is built
/// from it.
pub const MOST_BYTES: usize = 64;

/// What is read as a space, wherever it stands: what a person types, what a
/// paste from a cell brings, and the no-break and thin spaces a document
/// groups digits with.
pub const SPACES: [char; 7] = [' ', '\t', '\n', '\r', '\u{a0}', '\u{2009}', '\u{202f}'];

/// What a person writes between the groups of an identifier, beside a
/// space: `NL91-ABNA-…`, `12.34.56.78`.
pub const SEPARATORS: [char; 2] = ['-', '.'];

/// The characters of an identifier beside its separators.
#[derive(Clone, Copy)]
pub(crate) enum Takes {
    /// ASCII digits.
    Digits,
    /// ASCII digits and letters.
    Alphanumeric,
    /// ASCII digits and letters, and `+` and `*`, which an Irish VAT number
    /// of the old form has in its second place.
    Vat,
}

impl Takes {
    /// Whether `character` is one of these.
    const fn takes(self, character: char) -> bool {
        match self {
            Self::Digits => character.is_ascii_digit(),
            Self::Alphanumeric => character.is_ascii_alphanumeric(),
            Self::Vat => character.is_ascii_alphanumeric() || matches!(character, '+' | '*'),
        }
    }
}

/// The text with every space and separator left out and its letters in
/// capitals, held to [`MOST_BYTES`] before it is read: what each identifier
/// checks.
pub(crate) fn compact(text: &str, scheme: Scheme, takes: Takes) -> Result<String, Error> {
    if text.len() > MOST_BYTES {
        return Err(Error::new(scheme, Kind::TooLong));
    }
    let mut kept = String::with_capacity(text.len());
    for character in text.chars() {
        if SPACES.contains(&character) || SEPARATORS.contains(&character) {
            continue;
        }
        if !takes.takes(character) {
            return Err(Error::new(scheme, Kind::Character));
        }
        kept.push(character.to_ascii_uppercase());
    }
    if kept.is_empty() {
        Err(Error::new(scheme, Kind::Empty))
    } else {
        Ok(kept)
    }
}

/// Whether bytes are all ASCII digits, and at least one, as `bytes` reads
/// every number.
pub(crate) use lunarlight_bytes::digits;

/// The value of each byte read as a digit, a byte that is none read as
/// nothing: each caller has held its bytes to digits first.
pub(crate) fn values(bytes: &[u8]) -> impl DoubleEndedIterator<Item = u32> + '_ {
    bytes
        .iter()
        .map(|byte| char::from(*byte).to_digit(10).unwrap_or_default())
}

/// The value of `bytes`, digits, as a decimal number, as `bytes` reads
/// every number. Each caller has held its bytes to digits first and reads
/// a few of them, a month or an office's code, so no sum comes near the
/// bound; anything else reads as none.
pub(crate) fn decimal(bytes: &[u8]) -> u32 {
    lunarlight_bytes::decimal(bytes, u32::MAX.into())
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or_default()
}

/// What is left of the decimal number `bytes` write, divided by `modulus`,
/// read a digit at a time so that no number of digits overflows.
pub(crate) fn modulo(bytes: &[u8], modulus: u32) -> u32 {
    values(bytes).fold(0, |left, digit| {
        left.saturating_mul(10)
            .saturating_add(digit)
            .checked_rem(modulus)
            .unwrap_or_default()
    })
}

/// The sum of each digit times the weight in its place, from the first:
/// the check most countries' numbers are made with.
pub(crate) fn weighted(bytes: &[u8], weights: &[u32]) -> u32 {
    values(bytes).zip(weights).fold(0, |sum, (digit, weight)| {
        sum.saturating_add(digit.saturating_mul(*weight))
    })
}

/// Luhn's sum of the digits, modulo 10: from the right, every second digit
/// doubled and a product past 9 read as the sum of its digits. It is 0
/// where the last digit is the check of the others.
pub(crate) fn luhn(bytes: &[u8]) -> u32 {
    let sum = values(bytes)
        .rev()
        .enumerate()
        .fold(0_u32, |sum, (at, digit)| {
            let doubled = digit.saturating_mul(2);
            let value = match at % 2 {
                0 => digit,
                _ if doubled >= 10 => doubled.saturating_sub(9),
                _ => doubled,
            };
            sum.saturating_add(value)
        });
    sum % 10
}

/// Whether the digits hold to ISO 7064's MOD 11,10, the check of a German
/// and of a Croatian number: a carry that starts at 5, doubled modulo 11
/// before each digit is added modulo 10, and is 1 after the last.
pub(crate) fn mod_11_10(bytes: &[u8]) -> bool {
    let carry = values(bytes).fold(5_u32, |carry, digit| {
        let carry = if carry == 0 { 10 } else { carry };
        (carry.saturating_mul(2) % 11).saturating_add(digit) % 10
    });
    carry == 1
}

/// The weights of the 11-test, from the first of the nine digits to the
/// last. The last digit's weight is -1, written as 10, which is the same
/// modulo 11 and keeps the sum from going below nothing.
const ELEVEN_TEST: [u32; 9] = [9, 8, 7, 6, 5, 4, 3, 2, 10];

/// Whether `digits` are nine ASCII digits that pass the 11-test: the first
/// eight weighed from 9 down to 2 and the last by -1, to a sum that divides
/// by eleven.
///
/// It is the check of a Dutch citizen service number (BSN) and of a
/// company's RSIN, which a Dutch VAT number given out before 2020 is made
/// of, and about one in eleven runs of nine digits passes it. Nine zeros
/// pass the sum, and are no number anyone is given: a caller that tells a
/// number from a run of digits refuses them as well.
#[must_use]
pub fn eleven_test(digits: &[u8]) -> bool {
    digits.len() == ELEVEN_TEST.len()
        && digits.iter().all(u8::is_ascii_digit)
        && weighted(digits, &ELEVEN_TEST).is_multiple_of(11)
}

/// What is left modulo 97 of `characters` read as ISO 7064's MOD 97-10
/// reads them, a digit as itself and a capital as the two digits of its
/// place after the digits, `A` as 10 and `Z` as 35; nothing where one is
/// neither.
///
/// It is the check of an IBAN, whose remainder is 1 with its first four
/// characters moved to its end, of a Dutch sole trader's VAT number, with
/// `NL` before it, and of a creditor's reference. It is read in capitals,
/// as each of them is written once its spaces are left out.
#[must_use]
pub fn mod_97_10(characters: &[u8]) -> Option<u32> {
    characters
        .iter()
        .all(|character| character.is_ascii_digit() || character.is_ascii_uppercase())
        .then(|| mod_97(characters.iter()))
}

/// What is left modulo 97 of the characters read as ISO 7064's MOD 97-10
/// reads them: a digit as itself and a letter as the two digits of its
/// place after the digits, `A` as 10 and `Z` as 35.
pub(crate) fn mod_97<'a>(characters: impl Iterator<Item = &'a u8>) -> u32 {
    characters.fold(0, |left, character| {
        // Each character is a digit or a capital, so each is one of 36.
        let value = char::from(*character).to_digit(36).unwrap_or_default();
        let shift = if value < 10 { 10 } else { 100 };
        // What is left is below 97, so neither step comes near the bound.
        left.saturating_mul(shift).saturating_add(value) % 97
    })
}

/// Whether `day` of `month`, from 1 to 12, in `year` is a day of the
/// Gregorian calendar, run back past the year it was taken up in: 29
/// February is one in a year that is a multiple of 4 and not of 100, or of
/// 400.
///
/// The personal numbers some countries give a VAT number from begin with
/// a birth date, which is held to it, and a caller that reads a date of
/// its own, as a scanner does of a timestamp, holds that date to the same
/// calendar.
///
/// The days of each month are `lunarlight-calendar`'s, the one leap-year
/// rule every crate asks.
#[must_use]
pub fn real_date(year: u32, month: u32, day: u32) -> bool {
    day >= 1 && i64::from(day) <= days_in(i64::from(year), i64::from(month))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_and_separators_go_and_letters_become_capitals() {
        let text = " nl91\u{a0}abna-0417.1643\u{202f}00\t";
        assert_eq!(
            compact(text, Scheme::Iban, Takes::Alphanumeric),
            Ok("NL91ABNA0417164300".into())
        );
        for (text, kind) in [
            (" - . ", Kind::Empty),
            ("", Kind::Empty),
            ("12a", Kind::Character),
            ("1é", Kind::Character),
            ("1+", Kind::Character),
        ] {
            let takes = if text == "1+" {
                Takes::Alphanumeric
            } else {
                Takes::Digits
            };
            assert_eq!(
                compact(text, Scheme::Gtin, takes),
                Err(Error::new(Scheme::Gtin, kind))
            );
        }
        assert_eq!(compact("8+", Scheme::Vat, Takes::Vat), Ok("8+".into()));
        assert_eq!(compact("8*", Scheme::Vat, Takes::Vat), Ok("8*".into()));
        assert_eq!(
            compact("8_", Scheme::Vat, Takes::Vat),
            Err(Error::new(Scheme::Vat, Kind::Character))
        );
        let long = "1".repeat(MOST_BYTES);
        assert_eq!(compact(&long, Scheme::Kvk, Takes::Digits), Ok(long.clone()));
        assert_eq!(
            compact(&format!("{long} "), Scheme::Kvk, Takes::Digits),
            Err(Error::new(Scheme::Kvk, Kind::TooLong))
        );
    }

    #[test]
    fn the_sums_are_the_standards() {
        assert!(digits(b"0123"));
        assert!(!digits(b""));
        assert!(!digits(b"12A"));
        assert_eq!(decimal(b"0407"), 407);
        assert_eq!(
            modulo(b"12345678901234567890", 97),
            u32::try_from(12_345_678_901_234_567_890_u128 % 97).unwrap()
        );
        assert_eq!(modulo(b"5", 0), 0);
        assert_eq!(weighted(b"123", &[3, 2, 1]), 10);
        // Luhn's own example, and one digit off.
        assert_eq!(luhn(b"79927398713"), 0);
        assert_eq!(luhn(b"79927398710"), 7);
        assert_eq!(luhn(b"18"), 0);
        assert_eq!(luhn(b"59"), 0);
        // ISO 7064's example of MOD 11,10, and the German VAT number of
        // its tax office's own example.
        assert!(mod_11_10(b"136695976"));
        assert!(!mod_11_10(b"136695978"));
        assert!(mod_11_10(b"33392005961"));
        assert_eq!(mod_97(b"3214282912345698765432161182".iter()), 1);
        assert_eq!(mod_97(b"A".iter()), 10);
        assert_eq!(mod_97(b"Z9".iter()), 359 % 97);
        assert_eq!(mod_97_10(b"3214282912345698765432161182"), Some(1));
        assert_eq!(mod_97_10(b"Z9"), Some(359 % 97));
        assert_eq!(mod_97_10(b""), Some(0));
        for refused in [&b"z9"[..], b"1 2", b"12-3", b"\xc3\xa9"] {
            assert_eq!(mod_97_10(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn the_eleven_test_is_nine_digits_weighed_to_a_multiple_of_eleven() {
        for passes in [
            &b"111222333"[..],
            b"123456782",
            b"999999990",
            b"000000012",
            b"000000000",
        ] {
            assert!(eleven_test(passes), "{passes:?}");
        }
        for fails in [
            &b"123456789"[..],
            b"123456781",
            b"12345678",
            b"1234567820",
            b"0123456782",
            b"12345678a",
            b"1234.5678",
            b"",
        ] {
            assert!(!eleven_test(fails), "{fails:?}");
        }
    }

    #[test]
    fn a_date_is_one_the_calendar_has() {
        assert!(real_date(2000, 2, 29));
        assert!(real_date(2024, 2, 29));
        assert!(!real_date(1900, 2, 29));
        assert!(!real_date(2023, 2, 29));
        assert!(real_date(2023, 2, 28));
        assert!(real_date(2023, 12, 31));
        assert!(!real_date(2023, 4, 31));
        assert!(real_date(2023, 4, 30));
        assert!(!real_date(2023, 13, 1));
        assert!(!real_date(2023, 0, 1));
        assert!(!real_date(2023, 1, 0));
        assert!(real_date(2023, 1, 1));
    }

    #[test]
    fn each_month_ends_on_its_own_last_day() {
        let lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (month, last) in (1..).zip(lengths) {
            assert!(real_date(2026, month, last), "{month}");
            assert!(!real_date(2026, month, last + 1), "{month}");
        }
        assert!(!real_date(2100, 2, 29));
    }
}
