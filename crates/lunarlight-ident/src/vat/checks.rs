//! Each state's check of its own VAT numbers, read after the prefix.
//!
//! The forms are those the European Commission lists for VIES, and each
//! check is its tax administration's: a weighted sum, Luhn's, ISO 7064's,
//! or, where a state gives its people's personal numbers as VAT numbers, a
//! birth date that exists and the personal number's own check. Each is
//! made in one order: the length, the form, the parts that are never given
//! out, and the check digits.

use crate::Kind;
use crate::text::{
    decimal, digits, eleven_test, luhn, mod_11_10, mod_97, modulo, values, weighted,
};

use super::Country;

mod people;

/// What a check answers: nothing, or what is wrong.
type Checked = Result<(), Kind>;

/// Whether `number`, after the prefix, is one `country` gives out.
pub(super) fn check(country: Country, number: &[u8]) -> Checked {
    match country {
        Country::Austria => austria(number),
        Country::Belgium => belgium(number),
        Country::Bulgaria => people::bulgaria(number),
        Country::Cyprus => cyprus(number),
        Country::Czechia => people::czechia(number),
        Country::Germany => germany(number),
        Country::Denmark => denmark(number),
        Country::Estonia => estonia(number),
        Country::Greece => greece(number),
        Country::Spain => spain(number),
        Country::Finland => finland(number),
        Country::France => france(number),
        Country::Croatia => croatia(number),
        Country::Hungary => hungary(number),
        Country::Ireland => ireland(number),
        Country::Italy => italy(number),
        Country::Lithuania => lithuania(number),
        Country::Luxembourg => luxembourg(number),
        Country::Latvia => people::latvia(number),
        Country::Malta => malta(number),
        Country::Netherlands => netherlands(number),
        Country::Poland => poland(number),
        Country::Portugal => portugal(number),
        Country::Romania => romania(number),
        Country::Sweden => sweden(number),
        Country::Slovenia => slovenia(number),
        Country::Slovakia => people::slovakia(number),
        Country::NorthernIreland => northern_ireland(number),
    }
}

/// Holds where `holds`, and is refused as `kind` where not.
pub(super) const fn so(holds: bool, kind: Kind) -> Checked {
    if holds { Ok(()) } else { Err(kind) }
}

/// `number` is `length` digits.
pub(super) fn digits_of(number: &[u8], length: usize) -> Checked {
    so(number.len() == length, Kind::Length)?;
    so(digits(number), Kind::Form)
}

/// `number` is digits, and does not start with a zero, which these states
/// never give a number.
/// A number of zeros alone, which no state issues though its sum passes.
fn issued(number: &[u8]) -> Checked {
    so(number.iter().any(|digit| *digit != b'0'), Kind::Unissued)
}

fn no_leading_zero(number: &[u8], length: usize) -> Checked {
    digits_of(number, length)?;
    so(number.first() != Some(&b'0'), Kind::Unissued)
}

/// The digit at `at` is `expected`, a check digit worked out from the rest.
pub(super) fn digit_is(number: &[u8], at: usize, expected: u32) -> Checked {
    let given = number
        .get(at)
        .and_then(|byte| char::from(*byte).to_digit(10));
    so(given == Some(expected), Kind::Check)
}

/// `U` and eight digits, the last of them the check of the seven before it
/// by a Luhn sum of its own: the digit that takes the sum of the seven, plus
/// four, to a multiple of ten.
fn austria(number: &[u8]) -> Checked {
    so(number.len() == 9, Kind::Length)?;
    let (Some(b'U'), Some(rest)) = (number.first(), number.get(1..)) else {
        return Err(Kind::Form);
    };
    so(digits(rest), Kind::Form)?;
    let seven = rest.get(..7).unwrap_or_default();
    digit_is(rest, 7, 16_u32.saturating_sub(luhn(seven)) % 10)
}

/// Ten digits, the first a 0 or a 1, whose last two are 97 less what is
/// left of the first eight modulo 97: from 01 to 97, so that eight digits
/// that are a multiple of 97 take 97, and never 00, 98 or 99, which make
/// the same sum modulo 97.
fn belgium(number: &[u8]) -> Checked {
    digits_of(number, 10)?;
    so(matches!(number.first(), Some(b'0' | b'1')), Kind::Unissued)?;
    so(number.iter().any(|digit| *digit != b'0'), Kind::Unissued)?;
    let (eight, check) = number.split_at(8);
    so(
        decimal(check) == 97_u32.saturating_sub(modulo(eight, 97)),
        Kind::Check,
    )
}

/// Eight digits, not starting with `12`, and the letter that is the check
/// of them: each digit in an odd place read through a table of its own.
fn cyprus(number: &[u8]) -> Checked {
    so(number.len() == 9, Kind::Length)?;
    let (eight, letter) = number.split_at(8);
    so(
        digits(eight) && letter.iter().all(u8::is_ascii_uppercase),
        Kind::Form,
    )?;
    so(!eight.starts_with(b"12"), Kind::Unissued)?;
    let sum = values(eight).enumerate().fold(0_u32, |sum, (at, digit)| {
        let value = if at % 2 == 0 {
            of(&CYPRIOT, digit).unwrap_or_default()
        } else {
            digit
        };
        sum.saturating_add(value)
    });
    so(
        letter.first().copied() == of(LETTERS, sum % 26),
        Kind::Check,
    )
}

/// What a digit in an odd place of a Cypriot number counts for.
const CYPRIOT: [u32; 10] = [1, 0, 5, 7, 9, 13, 15, 17, 19, 21];

/// The capitals, which a check letter is chosen from by its place.
const LETTERS: &[u8; 26] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// What `table` holds at `at`.
fn of<T: Copy>(table: &[T], at: u32) -> Option<T> {
    usize::try_from(at)
        .ok()
        .and_then(|at| table.get(at))
        .copied()
}

/// Where `character` stands in `table`.
fn place(table: &[u8], character: u8) -> Option<u32> {
    table
        .iter()
        .position(|one| *one == character)
        .and_then(|at| u32::try_from(at).ok())
}

/// Nine digits, not starting with a zero, ISO 7064's MOD 11,10.
fn germany(number: &[u8]) -> Checked {
    no_leading_zero(number, 9)?;
    so(mod_11_10(number), Kind::Check)
}

/// Eight digits, not starting with a zero, weighted 2, 7, 6, 5, 4, 3, 2
/// and 1 to a multiple of eleven.
fn denmark(number: &[u8]) -> Checked {
    no_leading_zero(number, 8)?;
    so(
        weighted(number, &[2, 7, 6, 5, 4, 3, 2, 1]).is_multiple_of(11),
        Kind::Check,
    )
}

/// Nine digits weighted 3, 7 and 1 in turn to a multiple of ten.
fn estonia(number: &[u8]) -> Checked {
    digits_of(number, 9)?;
    issued(number)?;
    so(
        weighted(number, &[3, 7, 1, 3, 7, 1, 3, 7, 1]).is_multiple_of(10),
        Kind::Check,
    )
}

/// Nine digits, the last the check of the eight before it: each doubles
/// what the ones before it add up to, and the check is twice the whole
/// modulo 11, then modulo 10.
fn greece(number: &[u8]) -> Checked {
    digits_of(number, 9)?;
    issued(number)?;
    let eight = number.get(..8).unwrap_or_default();
    let sum = values(eight).fold(0_u32, |sum, digit| {
        sum.saturating_mul(2).saturating_add(digit)
    });
    digit_is(number, 8, sum.saturating_mul(2) % 11 % 10)
}

/// Spain's letters of a DNI's check, by what is left of its number modulo
/// 23.
const DNI: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";

/// The letters a company's number (a CIF) may be checked with, in place of
/// the digit, by that digit.
const CIF: &[u8; 10] = b"JABCDEFGHI";

/// Nine characters, seven digits in the middle, by what the first says the
/// number is: a resident's DNI, eight digits and the letter of what they
/// leave modulo 23; a foreigner's NIE, whose `X`, `Y` or `Z` is read as 0,
/// 1 or 2 before it; a number of `K`, `L` or `M`, the letter of its seven
/// digits alone; and a company's CIF, a letter of its kind and the Luhn
/// check of its seven digits, as a digit or a letter.
fn spain(number: &[u8]) -> Checked {
    so(number.len() == 9, Kind::Length)?;
    let seven = number.get(1..8).unwrap_or_default();
    so(digits(seven), Kind::Form)?;
    // The number is nine long, so both are there.
    let first = number.first().copied().unwrap_or_default();
    let last = number.get(8).copied().unwrap_or_default();
    let letter = |value: u32| of(DNI, value % 23);
    let expected = match first {
        b'K' | b'L' | b'M' => letter(decimal(seven)),
        b'0'..=b'9' => letter(decimal(number.get(..8).unwrap_or_default())),
        b'X' | b'Y' | b'Z' => {
            let lead = u32::from(first.saturating_sub(b'X'));
            letter(
                lead.saturating_mul(10_000_000)
                    .saturating_add(decimal(seven)),
            )
        }
        b'A'..=b'H' | b'J' | b'N' | b'P' | b'Q' | b'R' | b'S' | b'U' | b'V' | b'W' => {
            let mut appended = seven.to_vec();
            appended.push(b'0');
            let digit = 10_u32.saturating_sub(luhn(&appended)) % 10;
            let as_letter = of(CIF, digit);
            return so(
                char::from(last).to_digit(10) == Some(digit) || Some(last) == as_letter,
                Kind::Check,
            );
        }
        _ => return Err(Kind::Form),
    };
    so(Some(last) == expected, Kind::Check)
}

/// Eight digits weighted 7, 9, 10, 5, 8, 4, 2 and 1 to a multiple of
/// eleven.
fn finland(number: &[u8]) -> Checked {
    digits_of(number, 8)?;
    issued(number)?;
    so(
        weighted(number, &[7, 9, 10, 5, 8, 4, 2, 1]).is_multiple_of(11),
        Kind::Check,
    )
}

/// What France writes a number's key in: digits and the capitals but `I`
/// and `O`, which read as `1` and `0`.
const FRENCH: &[u8; 34] = b"0123456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Two characters of a key and the nine digits of a company's SIREN, which
/// holds to Luhn but in Monaco, whose numbers have `000` there. A key of
/// two digits is what is left of the SIREN and `12` modulo 97; a key with
/// a letter in it, as a number of the newer form has, is read as a number
/// of its own and held to the SIREN modulo 11.
fn france(number: &[u8]) -> Checked {
    so(number.len() == 11, Kind::Length)?;
    let (key, siren) = number.split_at(2);
    let at = |index: usize| {
        key.get(index)
            .and_then(|character| place(FRENCH, *character))
    };
    let (Some(first), Some(second)) = (at(0), at(1)) else {
        return Err(Kind::Form);
    };
    so(digits(siren), Kind::Form)?;
    if !siren.starts_with(b"000") {
        so(luhn(siren) == 0, Kind::Check)?;
    }
    let left = modulo(siren, 97);
    if first < 10 && second < 10 {
        let expected = (left.saturating_mul(100).saturating_add(12)) % 97;
        return so(decimal(key) == expected, Kind::Check);
    }
    // A key with a letter in it is read as a number: from 0 where it
    // starts with a digit, and from 240 where it starts with a letter.
    let key = if first < 10 {
        first
            .saturating_mul(24)
            .saturating_add(second)
            .saturating_sub(10)
    } else {
        first
            .saturating_mul(34)
            .saturating_add(second)
            .saturating_sub(100)
    };
    let left = modulo(siren, 11).saturating_add(1).saturating_add(key / 11);
    so(left % 11 == key % 11, Kind::Check)
}

/// Eleven digits, ISO 7064's MOD 11,10.
fn croatia(number: &[u8]) -> Checked {
    digits_of(number, 11)?;
    so(mod_11_10(number), Kind::Check)
}

/// Eight digits weighted 9, 7, 3 and 1 in turn to a multiple of ten.
fn hungary(number: &[u8]) -> Checked {
    digits_of(number, 8)?;
    issued(number)?;
    so(
        weighted(number, &[9, 7, 3, 1, 9, 7, 3, 1]).is_multiple_of(10),
        Kind::Check,
    )
}

/// What Ireland's check letter is chosen from, by what is left modulo 23.
const IRISH: &[u8; 23] = b"WABCDEFGHIJKLMNOPQRSTUV";

/// Eight or nine characters: seven digits and a check letter, and since
/// 2013 a second letter, which counts toward the check; or the old form, a
/// digit, a letter, `+` or `*`, five digits and the check, whose digits
/// are read as the five and the first behind a zero.
fn ireland(number: &[u8]) -> Checked {
    so(matches!(number.len(), 8 | 9), Kind::Length)?;
    let (head, letters) = number.split_at(7);
    let old_digits = head.get(2..).unwrap_or_default();
    let first_digit = head.first().is_some_and(u8::is_ascii_digit);
    so(first_digit && digits(old_digits), Kind::Form)?;
    so(
        letters.iter().all(|letter| IRISH.contains(letter)),
        Kind::Form,
    )?;
    // The second place is a digit, a capital, `+` or `*`, as nothing else
    // is read: seven digits are the newer form, and the rest the old.
    let (seven, second) = if digits(head) {
        (head.to_vec(), letters.get(1).copied())
    } else {
        let mut seven = vec![b'0'];
        seven.extend_from_slice(old_digits);
        seven.extend(head.first());
        (seven, None)
    };
    let second = second
        .and_then(|letter| place(IRISH, letter))
        .unwrap_or_default();
    let sum = weighted(&seven, &[8, 7, 6, 5, 4, 3, 2]).saturating_add(second.saturating_mul(9));
    so(letters.first().copied() == of(IRISH, sum % 23), Kind::Check)
}

/// Eleven digits: seven of the company's, not all zero, three of the
/// provincial office that gave it out, and Luhn's check.
fn italy(number: &[u8]) -> Checked {
    digits_of(number, 11)?;
    let company = number.get(..7).unwrap_or_default();
    so(company.iter().any(|digit| *digit != b'0'), Kind::Unissued)?;
    let office = decimal(number.get(7..10).unwrap_or_default());
    so(
        (1..=100).contains(&office) || matches!(office, 120 | 121 | 888 | 999),
        Kind::Unissued,
    )?;
    so(luhn(number) == 0, Kind::Check)
}

/// Nine digits, a company's, or twelve, one registered for a time, each
/// with a 1 before its last digit, which is the check of the others
/// weighted 1 to 9 and round again; where that leaves 10, weighted from 3.
fn lithuania(number: &[u8]) -> Checked {
    so(matches!(number.len(), 9 | 12), Kind::Length)?;
    so(digits(number), Kind::Form)?;
    let last = number.len().saturating_sub(1);
    so(
        number.get(last.saturating_sub(1)) == Some(&b'1'),
        Kind::Unissued,
    )?;
    let rest = number.get(..last).unwrap_or_default();
    // The weights run 1 to 9 and round again, from the first digit or from
    // the third weight.
    let sum = |from: u32| {
        values(rest).zip(from..).fold(0_u32, |sum, (digit, at)| {
            sum.saturating_add(digit.saturating_mul((at % 9).saturating_add(1)))
        })
    };
    let check = match sum(0) % 11 {
        10 => sum(2) % 11,
        check => check,
    };
    digit_is(number, last, check % 10)
}

/// Eight digits, whose last two are what is left of the first six modulo
/// 89.
fn luxembourg(number: &[u8]) -> Checked {
    digits_of(number, 8)?;
    issued(number)?;
    let (six, check) = number.split_at(6);
    so(modulo(six, 89) == decimal(check), Kind::Check)
}

/// Eight digits, not starting with a zero, weighted 3, 4, 6, 7, 8, 9, 10
/// and 1 to a multiple of 37.
fn malta(number: &[u8]) -> Checked {
    no_leading_zero(number, 8)?;
    so(
        weighted(number, &[3, 4, 6, 7, 8, 9, 10, 1]).is_multiple_of(37),
        Kind::Check,
    )
}

/// Nine digits, `B` and two digits, which number the trader's branches
/// from 01. The Netherlands has given out two kinds, and a number holds
/// to the check of one of them.
///
/// A number given out before 2020 is the nine digits of a company's RSIN,
/// or of a sole trader's citizen service number, and holds to the 11-test:
/// weighted 9 down to 2 and the last by -1, to a multiple of eleven. A sole
/// trader's number given out since is a number of its own, so that it no
/// longer holds a person's citizen service number, and the whole of it,
/// `NL` and `B` among it, holds to ISO 7064's MOD 97-10.
fn netherlands(number: &[u8]) -> Checked {
    so(number.len() == 12, Kind::Length)?;
    let (nine, rest) = number.split_at(9);
    let (letter, branch) = rest.split_at(1);
    so(digits(nine) && letter == b"B" && digits(branch), Kind::Form)?;
    so(nine.iter().any(|digit| *digit != b'0'), Kind::Unissued)?;
    so(branch != b"00", Kind::Unissued)?;
    let eleven = eleven_test(nine);
    let ninety_seven = mod_97(b"NL".iter().chain(number)) == 1;
    so(eleven || ninety_seven, Kind::Check)
}

/// Ten digits weighted 6, 5, 7, 2, 3, 4, 5, 6, 7 and -1 to a multiple of
/// eleven.
fn poland(number: &[u8]) -> Checked {
    digits_of(number, 10)?;
    issued(number)?;
    // -1 is written as 10, the same modulo 11.
    so(
        weighted(number, &[6, 5, 7, 2, 3, 4, 5, 6, 7, 10]).is_multiple_of(11),
        Kind::Check,
    )
}

/// Nine digits, not starting with a zero, the last 11 less the first
/// eight weighted 9 down to 2, modulo 11 and then 10.
fn portugal(number: &[u8]) -> Checked {
    no_leading_zero(number, 9)?;
    let sum = weighted(number, &[9, 8, 7, 6, 5, 4, 3, 2]);
    digit_is(number, 8, 11_u32.saturating_sub(sum % 11) % 11 % 10)
}

/// Two to ten digits, not starting with a zero: a company's CUI, as VIES
/// takes them, whose last digit is ten times the others, weighted 7, 5, 3,
/// 2, 1, 7, 5, 3 and 2 from the left of nine, modulo 11 and then 10.
fn romania(number: &[u8]) -> Checked {
    so((2..=10).contains(&number.len()), Kind::Length)?;
    so(digits(number), Kind::Form)?;
    so(number.first() != Some(&b'0'), Kind::Unissued)?;
    let last = number.len().saturating_sub(1);
    let rest = number.get(..last).unwrap_or_default();
    // The digits stand at the right of nine, as if zeros were before them.
    let weights = ROMANIAN
        .get(ROMANIAN.len().saturating_sub(rest.len())..)
        .unwrap_or_default();
    digit_is(
        number,
        last,
        weighted(rest, weights).saturating_mul(10) % 11 % 10,
    )
}

/// The weights of a Romanian number, at the right of which its digits
/// stand.
const ROMANIAN: [u32; 9] = [7, 5, 3, 2, 1, 7, 5, 3, 2];

/// Twelve digits: a company's ten, which hold to Luhn, and `01`.
fn sweden(number: &[u8]) -> Checked {
    digits_of(number, 12)?;
    let (ten, branch) = number.split_at(10);
    so(branch == b"01", Kind::Unissued)?;
    issued(ten)?;
    so(luhn(ten) == 0, Kind::Check)
}

/// Eight digits, not starting with a zero, the last 11 less the first
/// seven weighted 8 down to 2, modulo 11; where that is 10, 0, and where it
/// is 11, no number.
fn slovenia(number: &[u8]) -> Checked {
    no_leading_zero(number, 8)?;
    let check = 11_u32.saturating_sub(weighted(number, &[8, 7, 6, 5, 4, 3, 2]) % 11);
    digit_is(number, 7, if check == 10 { 0 } else { check })
}

/// A trader in Northern Ireland: nine digits, or twelve with a branch's
/// three, weighted 8 down to 2, 10 and 1 to a multiple of 97, or for a
/// number from 100 a remainder of 42 or 55, as the United Kingdom's newer
/// numbers have; or a government department, `GD` and three digits below
/// 500, or a health authority, `HA` and three from 500.
fn northern_ireland(number: &[u8]) -> Checked {
    match number.len() {
        5 => {
            let (letters, rest) = number.split_at(2);
            so(matches!(letters, b"GD" | b"HA") && digits(rest), Kind::Form)?;
            so((letters == b"GD") == (decimal(rest) < 500), Kind::Unissued)
        }
        9 | 12 => {
            so(digits(number), Kind::Form)?;
            let nine = number.get(..9).unwrap_or_default();
            issued(nine)?;
            let left = weighted(nine, &[8, 7, 6, 5, 4, 3, 2, 10, 1]) % 97;
            let newer = decimal(nine.get(..3).unwrap_or_default()) >= 100;
            so(left == 0 || (newer && matches!(left, 42 | 55)), Kind::Check)
        }
        _ => Err(Kind::Length),
    }
}
