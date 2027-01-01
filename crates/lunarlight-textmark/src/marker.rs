//! A marker as it is written: the characters, the name in them, and the
//! check that tells a name from what is left of one.

use crate::MOST_NAME;

/// What stands before the tag characters of a marker. Without it an emoji
/// that a text ends in would take them for its own, as a flag's do, and
/// letters that are set apart would be set apart by the marker too.
pub(crate) const LEAD: char = '\u{200C}';

/// What a marker before a text begins with, as ASCII.
pub(crate) const START: char = '(';

/// What a marker after a text begins with, as ASCII.
pub(crate) const END: char = ')';

/// What a marker ends with, as ASCII.
pub(crate) const CLOSE: char = '|';

/// What a byte that is not written as itself begins with, as ASCII.
const ESCAPE: char = '%';

/// How many characters check a name.
pub(crate) const CHECKED: usize = 4;

/// The characters a check is written in: those of base64url.
const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The digits of an escaped byte.
const DIGITS: &str = "0123456789ABCDEF";

/// Where the tag characters begin: each is its ASCII and this.
const TAGS: u32 = 0xE_0000;

/// The marker before a text named `name`.
pub(crate) fn start(name: &str) -> String {
    marker(START, &escaped(name), name)
}

/// The marker after a text named `name`.
pub(crate) fn end(name: &str) -> String {
    marker(END, "", name)
}

fn marker(begin: char, held: &str, name: &str) -> String {
    let ascii = format!("{begin}{held}{}{CLOSE}", check(name));
    let tags = ascii.chars().filter_map(|sign| {
        let tag = u32::from(sign).saturating_add(TAGS);
        char::from_u32(tag)
    });
    std::iter::once(LEAD).chain(tags).collect()
}

/// The ASCII a tag character is the twin of, where it is one: a space to a
/// `~`, or the delete that ends the tags of a flag.
pub(crate) fn ascii(character: char) -> Option<char> {
    let ascii = u32::from(character).checked_sub(TAGS)?;
    let ascii = char::from_u32(ascii)?;
    matches!(ascii, ' '..='\u{7F}').then_some(ascii)
}

/// `name` as a marker holds it: an ASCII sign as itself, and every other
/// byte, and each sign that means something in a marker, escaped.
fn escaped(name: &str) -> String {
    let mut written = String::new();
    for byte in name.bytes() {
        let sign = char::from(byte);
        if sign.is_ascii_graphic() && !matches!(sign, START | END | CLOSE | ESCAPE) {
            written.push(sign);
        } else {
            written.push(ESCAPE);
            written.push(digit(DIGITS, u32::from(byte >> 4)));
            written.push(digit(DIGITS, u32::from(byte & 0xF)));
        }
    }
    written
}

/// The name `held` and `check` say, what a marker before a text has between
/// its first and its last character. None where the check is another
/// name's, where the name is longer than [`MOST_NAME`], or where it is
/// written otherwise than [`start`] writes it.
pub(crate) fn name(held: &str, checked: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut signs = held.chars();
    while let Some(sign) = signs.next() {
        if sign == ESCAPE {
            let high = signs.next()?.to_digit(16)?;
            let low = signs.next()?.to_digit(16)?;
            let byte = high.checked_mul(16)?.checked_add(low)?;
            bytes.push(u8::try_from(byte).ok()?);
        } else {
            bytes.push(u8::try_from(sign).ok()?);
        }
    }
    let name = String::from_utf8(bytes).ok()?;
    let fits = !name.is_empty() && name.len() <= MOST_NAME;
    let same = fits && escaped(&name) == held && check(&name) == checked;
    same.then_some(name)
}

/// The four characters that check `name`: `OpenPGP`'s CRC-24 of its bytes,
/// six bits to a character, the highest first.
pub(crate) fn check(name: &str) -> String {
    let mut crc: u32 = 0x00B7_04CE;
    for byte in name.bytes() {
        crc ^= u32::from(byte) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if crc & 0x0100_0000 != 0 {
                crc ^= 0x0186_4CFB;
            }
        }
    }
    let six = [18, 12, 6, 0].map(|shift| digit(ALPHABET, crc >> shift & 0x3F));
    six.into_iter().collect()
}

/// The character of `alphabet` at `value`, which is below its length.
fn digit(alphabet: &str, value: u32) -> char {
    let at = usize::try_from(value).unwrap_or_default();
    alphabet
        .as_bytes()
        .get(at)
        .copied()
        .map_or(ESCAPE, char::from)
}
