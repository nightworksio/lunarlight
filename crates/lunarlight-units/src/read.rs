//! A size read from the way a person writes one, and in no spelling that
//! could mean another size.

use crate::{Error, System, Unit};

/// The most bytes of a size's text: a size is a number and a unit, and a
/// text longer than this is no size anybody wrote, so it is refused before
/// it is read.
pub const MOST_TEXT_BYTES: usize = 64;

/// The most digits after the point that are read, once the zeros at their
/// end are left off. The largest unit is 2⁶⁰ bytes, less than 10¹⁹, so a
/// nineteenth digit of any unit is worth less than a byte.
pub const MOST_FRACTION_DIGITS: usize = 18;

/// The most bytes a size is: the most a signed count of 64 bits holds,
/// 8 EiB less a byte. A file's size and offset are signed 64 bits on every
/// system, and so is a database's `BIGINT` and PHP's integer, so every
/// language reads the same sizes and none holds one another cannot.
pub const MOST_BYTES: u64 = 9_223_372_036_854_775_807;

/// What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case, means
/// where a size is written with one.
///
/// A download client writes `10G` for 1024³ bytes and a disk tool for
/// 1000³, and nothing in the letter says which. So a bare letter is refused
/// unless the caller names what the program it reads from means by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Bare {
    /// A bare letter is refused as [`Error::Ambiguous`].
    #[default]
    Refused,
    /// A bare letter is the decimal unit: `G` is `GB`.
    Decimal,
    /// A bare letter is the binary unit: `G` is `GiB`.
    Binary,
}

impl Bare {
    /// Each, refusing first.
    pub const ALL: [Self; 3] = [Self::Refused, Self::Decimal, Self::Binary];

    /// Its name, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Decimal => "decimal",
            Self::Binary => "binary",
        }
    }

    const fn system(self) -> Option<System> {
        match self {
            Self::Refused => None,
            Self::Decimal => Some(System::Decimal),
            Self::Binary => Some(System::Binary),
        }
    }
}

/// The letters a unit's prefix starts with, smallest first: kilo or kibi,
/// mega or mebi, and so on.
const PREFIXES: [u8; 6] = *b"kmgtpe";

/// The count of bytes `text` writes, a number and a unit.
///
/// The number is digits, with at most one point between two of them; the
/// unit is one of [`Unit`]'s symbols as it is written, case included, or
/// nothing, which is bytes. ASCII white space may stand around both and
/// between them: `1.5 GB`, `1.5GB` and ` 512 ` are each read. A fraction
/// is read to the nearest byte, a half up, as [`Written`](crate::Written)
/// rounds: `0.1 KiB` is 102 bytes.
///
/// A spelling that names a unit only by a convention some programs keep
/// and others do not is refused, since reading it either way is wrong for
/// someone: `KB` is 1000 bytes to a disk's maker and 1024 to an operating
/// system, `Mb` is a megabit, and `kib` is no symbol at all. A bare letter
/// is read as `bare` says, and refused where it says nothing.
///
/// # Errors
///
/// Where the text is longer than [`MOST_TEXT_BYTES`] (refused before it is
/// read) or holds nothing; where the number is not digits with at most one
/// point between them, has more than [`MOST_FRACTION_DIGITS`] places, or
/// has a fraction of a byte; where the unit is unknown or could mean more
/// than one size; and where the size is more than [`MOST_BYTES`].
pub fn read(text: &str, bare: Bare) -> Result<u64, Error> {
    if text.len() > MOST_TEXT_BYTES {
        return Err(Error::TooLong);
    }
    let text = text.trim_ascii();
    if text.is_empty() {
        return Err(Error::Empty);
    }
    // The number runs to the first letter or white space, so that a sign, a
    // comma or a digit of another script is the number's fault, and not
    // taken for a unit.
    let end = text
        .find(|character: char| character.is_ascii_alphabetic() || character.is_ascii_whitespace())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(end);
    let (whole, fraction) = digits(number)?;
    let unit = unit_of(unit.trim_ascii_start(), bare)?;
    // Zeros at the end of a fraction say nothing of its size.
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > MOST_FRACTION_DIGITS {
        return Err(Error::Places);
    }
    if unit == Unit::Byte && !fraction.is_empty() {
        return Err(Error::PartialByte);
    }
    bytes(whole, fraction, unit.bytes()).ok_or(Error::TooLarge)
}

/// The unit `written` names, a bare letter read as `bare` says.
fn unit_of(written: &str, bare: Bare) -> Result<Unit, Error> {
    if written.is_empty() {
        return Ok(Unit::Byte);
    }
    if let Some(unit) = Unit::named(written) {
        return Ok(unit);
    }
    let folded = written.to_ascii_lowercase();
    let prefix = PREFIXES
        .iter()
        .position(|letter| folded.as_bytes() == [*letter]);
    if let (Some(at), Some(system)) = (prefix, bare.system()) {
        return system
            .units()
            .get(at.saturating_add(1))
            .copied()
            .ok_or(Error::Unit { meant: None });
    }
    let spelt = prefix.is_some()
        || Unit::ALL
            .into_iter()
            .any(|unit| unit.name().eq_ignore_ascii_case(written));
    // A spelling that could mean several sizes is told apart from a slip
    // of one: `KB` names no one symbol to suggest, and `MBB` names `MB`.
    Err(if spelt {
        Error::Ambiguous
    } else {
        Error::Unit {
            meant: Unit::nearest(written).map(Unit::name),
        }
    })
}

/// The digits before and after the point of `number`, where it is digits
/// with at most one point between two of them.
fn digits(number: &str) -> Result<(&str, &str), Error> {
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return Err(Error::Number),
        None => (number, ""),
    };
    let decimal = |part: &str| part.bytes().all(|digit| digit.is_ascii_digit());
    if whole.is_empty() || !decimal(whole) || !decimal(fraction) {
        return Err(Error::Number);
    }
    Ok((whole, fraction))
}

/// `whole.fraction` units of `unit` bytes each, to the nearest byte, a half
/// up, where that is at most [`MOST_BYTES`].
///
/// Worked in 128 bits: the fraction is less than 10¹⁸ and a unit at most
/// 2⁶⁰ bytes, so their product is less than 2¹²⁰; the whole number is held
/// to 64 bits as it is read, and times a unit less than 2¹²⁴.
fn bytes(whole: &str, fraction: &str, unit: u64) -> Option<u64> {
    let whole = whole.bytes().try_fold(0_u64, |number, digit| {
        number
            .checked_mul(10)?
            .checked_add(u64::from(digit.saturating_sub(b'0')))
    })?;
    let part = fraction.bytes().fold(0_u128, |number, digit| {
        number
            .saturating_mul(10)
            .saturating_add(u128::from(digit.saturating_sub(b'0')))
    });
    let unit = u128::from(unit);
    let scale = 10_u128.pow(u32::try_from(fraction.len()).ok()?);
    // To the nearest byte, a half up: ⌊(2 × part × unit + scale) ÷ 2 × scale⌋.
    let rounded = part
        .saturating_mul(unit)
        .saturating_mul(2)
        .saturating_add(scale)
        .checked_div(scale.saturating_mul(2))?;
    let total = u128::from(whole)
        .saturating_mul(unit)
        .saturating_add(rounded);
    u64::try_from(total)
        .ok()
        .filter(|total| *total <= MOST_BYTES)
}

#[cfg(test)]
mod tests;
