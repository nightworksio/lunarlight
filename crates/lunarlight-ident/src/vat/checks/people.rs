//! The states that give some of their VAT numbers from a person's own
//! number, which starts with a birth date: such a number holds where its
//! date exists and its own check holds.

use crate::Kind;
use crate::text::{decimal, digits, modulo, real_date, weighted};

use super::{Checked, digit_is, digits_of, so};

/// The two digits of `digits` from `at`, as a number.
fn two(digits: &[u8], at: usize) -> u32 {
    decimal(digits.get(at..at.saturating_add(2)).unwrap_or_default())
}

/// Nine digits, a company's, whose last is the check of the first eight
/// weighted 1 to 8, or 3 to 10 where that leaves 10; or ten, a person's,
/// which is a citizen's EGN, a foreigner's PNF, or another's, each by its
/// own check.
pub(super) fn bulgaria(number: &[u8]) -> Checked {
    so(matches!(number.len(), 9 | 10), Kind::Length)?;
    so(digits(number), Kind::Form)?;
    let first = number
        .get(..number.len().saturating_sub(1))
        .unwrap_or_default();
    if number.len() == 9 {
        let check = match weighted(first, &[1, 2, 3, 4, 5, 6, 7, 8]) % 11 {
            10 => weighted(first, &[3, 4, 5, 6, 7, 8, 9, 10]) % 11,
            check => check,
        };
        return digit_is(number, 8, check % 10);
    }
    let held = |expected: u32| digit_is(number, 9, expected).is_ok();
    // A citizen's EGN: a birth date, its month past 20 in the 1800s and
    // past 40 from 2000, and a check of its own.
    let month = two(number, 2);
    let (year, month) = match month {
        41.. => (2000, month.saturating_sub(40)),
        21.. => (1800, month.saturating_sub(20)),
        _ => (1900, month),
    };
    let born = real_date(two(number, 0).saturating_add(year), month, two(number, 4));
    let egn = born && held(weighted(first, &[2, 4, 8, 5, 10, 9, 7, 3, 6]) % 11 % 10);
    // A foreigner's PNF.
    let pnf = held(weighted(first, &[21, 19, 17, 13, 11, 9, 7, 3, 1]) % 10);
    // Anyone else's: 11 less the weighted sum, modulo 11, where 10 is no
    // digit and holds for none.
    let sum = weighted(first, &[4, 3, 2, 7, 6, 5, 4, 3, 2]);
    let other = held(11_u32.saturating_sub(sum % 11) % 11);
    so(egn || pnf || other, Kind::Check)
}

/// Eight digits, a company's, not starting with 9, whose last is 11 less
/// the seven before it weighted 8 down to 2, modulo 11, where 0 is written
/// as 1 and 10 as 0; nine starting with 6, a person's special number,
/// checked the same way from its second digit; and otherwise nine or ten,
/// a person's birth number ([`birth_number`]).
pub(super) fn czechia(number: &[u8]) -> Checked {
    so(matches!(number.len(), 8..=10), Kind::Length)?;
    so(digits(number), Kind::Form)?;
    let weights = [8, 7, 6, 5, 4, 3, 2];
    if number.len() == 8 {
        so(number.first() != Some(&b'9'), Kind::Unissued)?;
        let seven = number.get(..7).unwrap_or_default();
        let check = match 11_u32.saturating_sub(weighted(seven, &weights) % 11) % 11 {
            0 => 1,
            check => check,
        };
        return digit_is(number, 7, check % 10);
    }
    if number.len() == 9 && number.first() == Some(&b'6') {
        let seven = number.get(1..8).unwrap_or_default();
        // 8 less 10 less the sum, modulo 11, modulo 10: the sum and 8,
        // modulo 10.
        let left = weighted(seven, &weights) % 11;
        return digit_is(number, 8, left.saturating_add(8) % 10);
    }
    birth_number(number)
}

/// A Czech or Slovak birth number: a date, its month past 50 for a woman
/// and past 20 where the day's numbers ran out, and then three digits, as
/// the numbers given out until 1954 have, or four, whose whole is a
/// multiple of 11; or, for one born before 1985, whose first nine leave 10
/// and whose last digit is 0.
fn birth_number(number: &[u8]) -> Checked {
    let ten = number.len() == 10;
    // Nine digits were given out until 1954, so ten whose year is below 54
    // are of this century, and nine from 80 of the 1800s. The century
    // tells a date apart only on 29 February, which 2000 has and 1900 does
    // not.
    let year = two(number, 0);
    let century = match (ten, year) {
        (true, ..54) => 2000,
        (false, 80..) => 1800,
        _ => 1900,
    };
    let year = year.saturating_add(century);
    so(ten || year <= 1953, Kind::Unissued)?;
    let month = two(number, 2) % 50 % 20;
    so(real_date(year, month, two(number, 4)), Kind::Unissued)?;
    if ten {
        // Nine digits that leave 10 have no check digit, and until 1985
        // such a number was given out with 0; from then on it was not
        // given out at all.
        let nine = number.get(..9).unwrap_or_default();
        let check = match modulo(nine, 11) {
            10 if year < 1985 => 0,
            check => check,
        };
        return digit_is(number, 9, check);
    }
    Ok(())
}

/// Eleven digits: a company's, starting from 4, weighted 9, 1, 4, 8, 3, 10,
/// 2, 5, 7, 6 and 1 to a remainder of 3 modulo 11; or a person's, whose
/// last digit is one more than the first ten weighted 10, 5, 8, 4, 2, 1, 6,
/// 3, 7 and 9, modulo 11 and then 10. A person's code given out from 2017
/// starts with 32; an older one with the day, month and year of birth, and
/// its seventh digit the century, from 0 for the 1800s.
pub(super) fn latvia(number: &[u8]) -> Checked {
    digits_of(number, 11)?;
    if number.first().is_some_and(|first| *first > b'3') {
        let sum = weighted(number, &[9, 1, 4, 8, 3, 10, 2, 5, 7, 6, 1]);
        return so(sum % 11 == 3, Kind::Check);
    }
    if !number.starts_with(b"32") {
        let century = decimal(number.get(6..7).unwrap_or_default());
        let year = century
            .saturating_mul(100)
            .saturating_add(1800)
            .saturating_add(two(number, 4));
        so(
            real_date(year, two(number, 2), two(number, 0)),
            Kind::Unissued,
        )?;
    }
    let ten = number.get(..10).unwrap_or_default();
    let sum = weighted(ten, &[10, 5, 8, 4, 2, 1, 6, 3, 7, 9]).saturating_add(1);
    digit_is(number, 10, sum % 11 % 10)
}

/// Ten digits: a person's birth number ([`birth_number`]), or a company's,
/// not starting with a zero, whose third digit is 2, 3, 4, 7, 8 or 9 and
/// whose whole is a multiple of 11.
pub(super) fn slovakia(number: &[u8]) -> Checked {
    digits_of(number, 10)?;
    if birth_number(number).is_ok() {
        return Ok(());
    }
    so(number.first() != Some(&b'0'), Kind::Unissued)?;
    so(
        matches!(number.get(2), Some(b'2' | b'3' | b'4' | b'7' | b'8' | b'9')),
        Kind::Unissued,
    )?;
    so(modulo(number, 11) == 0, Kind::Check)
}
