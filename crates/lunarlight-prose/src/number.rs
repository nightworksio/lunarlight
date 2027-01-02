//! A number, with the sign and the unit it is written with.

use lunarlight_unicode::is_alphabetic;

/// The signs a number starts with: plus, the hyphen and the minus sign.
const SIGNS: [char; 3] = ['+', '-', '\u{2212}'];

/// The spaces between a number and its unit: the space, the no-break
/// space and the narrow no-break space.
const SPACES: [char; 3] = [' ', '\u{a0}', '\u{202f}'];

/// The units that are a mark and no letters: per cent, per mille and the
/// degree.
const UNIT_MARKS: [&str; 3] = ["%", "\u{2030}", "\u{b0}"];

/// The most letters of a unit, and of what it is counted per: `km`, `kWh`,
/// `mmHg`. A longer word after a number is a word, `5 apples`.
pub(crate) const MOST_UNIT_LETTERS: usize = 4;

/// The prefixes of a number written in another base than ten, as code
/// writes one, each with the digits it is written in: `0x1F`, `0b101`,
/// `0o17`.
const RADIXES: [(&str, u32); 3] = [("0x", 16), ("0b", 2), ("0o", 8)];

/// Whether `text` is a number: digits, parted by `.` or `,` in either
/// part, with a sign before them, an exponent after them, `1e10` or
/// `6.02E-23`, and a unit after that, where there is one; or a number of
/// code in another base, `0xFF`, `0b1010` or `0o755`, with a sign where
/// there is one.
///
/// Which of `.` and `,` parts the thousands is not asked: `1,234.56` and
/// `1.234,56` are both numbers, and so is `1.2.3`. The digits are ASCII's,
/// and a prefix and an exponent's `e` are of either case.
pub(crate) fn is_number(text: &str) -> bool {
    let unsigned = text.strip_prefix(SIGNS).unwrap_or(text);
    if is_radix(unsigned) {
        return true;
    }
    // A fraction may be written without its zero, `.5`.
    let whole = unsigned.strip_prefix(['.', ',']).unwrap_or(unsigned);
    let length = digits(whole);
    let after = whole.get(length..).unwrap_or_default();
    let unit = after.get(exponent(after)..).unwrap_or_default();
    length > 0 && (unit.is_empty() || is_unit(unit.strip_prefix(SPACES).unwrap_or(unit)))
}

/// Whether `text` is a number of code in another base than ten: a prefix
/// of [`RADIXES`] and one digit or more of its base.
fn is_radix(text: &str) -> bool {
    RADIXES.iter().any(|&(prefix, base)| {
        let named = text
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix));
        let rest = text.get(prefix.len()..).unwrap_or_default();
        named && !rest.is_empty() && rest.chars().all(|digit| digit.is_digit(base))
    })
}

/// How many bytes at the front of `text` are an exponent: `e` or `E`, a
/// sign where there is one, and digits. None where they are not, so `4e`
/// is a number with a unit.
fn exponent(text: &str) -> usize {
    let Some(signed) = text.strip_prefix(['e', 'E']) else {
        return 0;
    };
    let unsigned = signed.strip_prefix(['+', '-']).unwrap_or(signed);
    let length = unsigned.bytes().take_while(u8::is_ascii_digit).count();
    if length == 0 {
        return 0;
    }
    text.len()
        .saturating_sub(unsigned.len())
        .saturating_add(length)
}

/// How many bytes at the front of `text` are digits, and separators that
/// stand between two digits.
fn digits(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut at = 0_usize;
    while let Some(&byte) = bytes.get(at) {
        let next = at.saturating_add(1);
        let parts = (byte == b'.' || byte == b',')
            && at > 0
            && bytes.get(next).is_some_and(u8::is_ascii_digit);
        if !(byte.is_ascii_digit() || parts) {
            break;
        }
        at = next;
    }
    at
}

/// Whether `unit` is one: a mark alone, or a few letters, with a degree
/// sign before them (`°C`) or a slash and a few more after them (`km/h`).
fn is_unit(unit: &str) -> bool {
    if UNIT_MARKS.contains(&unit) {
        return true;
    }
    let named = unit.strip_prefix('\u{b0}').unwrap_or(unit);
    let (counted, per) = named
        .split_once('/')
        .map_or((named, None), |(counted, per)| (counted, Some(per)));
    is_short(counted) && per.is_none_or(is_short)
}

/// Whether `letters` is letters alone, [`MOST_UNIT_LETTERS`] at most.
fn is_short(letters: &str) -> bool {
    letters.chars().all(is_alphabetic) && (1..=MOST_UNIT_LETTERS).contains(&letters.chars().count())
}
