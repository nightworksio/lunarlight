//! A set of words of three lower-case letters, written as a bitmap in
//! hexadecimal.
//!
//! The bitmap has one bit for each word of three letters, in alphabetical
//! order, `aaa` first, four to a hexadecimal digit, the first in its highest
//! bit. Both data files keep the languages of three letters this way, since
//! there are some eighteen thousand words and a list of them would be far
//! longer than one bit each.

/// Whether `word`'s bit is set in `bitmap`.
pub(crate) fn holds(bitmap: &str, word: &str) -> bool {
    set_bit(bitmap, word).is_some()
}

/// How many bits are set before `word`'s in `bitmap`, where its own is set.
///
/// A line that holds something for each word of the set holds it in the
/// order of their bits, so this is where `word`'s is.
pub(crate) fn rank(bitmap: &str, word: &str) -> Option<usize> {
    let (at, own) = set_bit(bitmap, word)?;
    let before = (bitmap
        .as_bytes()
        .get(..at / 4)?
        .iter()
        .filter_map(|byte| digit(*byte))
        .map(u32::count_ones)
        .sum::<u32>())
    .saturating_add((own >> 4_usize.saturating_sub(at % 4)).count_ones());
    usize::try_from(before).ok()
}

/// The place of `word`'s bit and the value of the digit that holds it,
/// where that bit is set.
fn set_bit(bitmap: &str, word: &str) -> Option<(usize, u32)> {
    if word.len() != 3 {
        return None;
    }
    let mut at = 0_usize;
    for byte in word.bytes() {
        let letter = byte.checked_sub(b'a').filter(|letter| *letter < 26)?;
        at = at.saturating_mul(26).saturating_add(usize::from(letter));
    }
    let own = digit(*bitmap.as_bytes().get(at / 4)?)?;
    (own & (8 >> (at % 4)) != 0).then_some((at, own))
}

/// The value of a hexadecimal digit of the bitmap.
fn digit(byte: u8) -> Option<u32> {
    char::from(byte).to_digit(16)
}

#[cfg(test)]
mod tests;
