//! HTML's character references, read as a browser reads them.
//!
//! Unlike XML, HTML refuses no reference: one it does not know is text, a
//! name it knows may be written without its `;`, and a number names some
//! character whatever it is. Nothing here fails, and nothing a reference
//! says is longer than two characters.

use crate::html::entities::{LEGACY, NAMED};

/// The longest name in the list, without its `;`.
const LONGEST: usize = 31;

/// The characters the numbers 128 to 159 stand for, as windows-1252 has
/// them, which is what a page that writes `&#150;` means. A number this
/// leaves out stands for itself.
const WINDOWS: [(u32, char); 27] = [
    (0x80, '\u{20ac}'),
    (0x82, '\u{201a}'),
    (0x83, '\u{192}'),
    (0x84, '\u{201e}'),
    (0x85, '\u{2026}'),
    (0x86, '\u{2020}'),
    (0x87, '\u{2021}'),
    (0x88, '\u{2c6}'),
    (0x89, '\u{2030}'),
    (0x8a, '\u{160}'),
    (0x8b, '\u{2039}'),
    (0x8c, '\u{152}'),
    (0x8e, '\u{17d}'),
    (0x91, '\u{2018}'),
    (0x92, '\u{2019}'),
    (0x93, '\u{201c}'),
    (0x94, '\u{201d}'),
    (0x95, '\u{2022}'),
    (0x96, '\u{2013}'),
    (0x97, '\u{2014}'),
    (0x98, '\u{2dc}'),
    (0x99, '\u{2122}'),
    (0x9a, '\u{161}'),
    (0x9b, '\u{203a}'),
    (0x9c, '\u{153}'),
    (0x9e, '\u{17e}'),
    (0x9f, '\u{178}'),
];

/// What one reference says: one character, or for a few names two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Said {
    /// How many bytes the reference is written in, its `&` and any `;`
    /// included.
    pub(crate) length: usize,
    pub(crate) first: char,
    pub(crate) second: Option<char>,
}

/// The reference `rest` starts with, after its `&`, or `None` where the `&`
/// is only itself. In an attribute's value, a name written without its `;`
/// and followed by `=` or a letter or digit is text, so that a query string
/// such as `?a=1&copy=2` means what it says.
pub(crate) fn reference(rest: &str, attribute: bool) -> Option<Said> {
    let body = rest.get(1..)?;
    if let Some(number) = body.strip_prefix('#') {
        return numbered(number);
    }
    let bytes = body.as_bytes();
    // A name is looked for in no more letters than the longest has: past
    // them no `;` can close one, and each `&` costs a bounded step however
    // long a run of letters follows it.
    let run = bytes
        .iter()
        .take(LONGEST)
        .take_while(|byte| byte.is_ascii_alphanumeric())
        .count();
    let whole = body.get(..run)?;
    if bytes.get(run) == Some(&b';')
        && let Some(said) = named(whole)
    {
        return Some(said.written(run.saturating_add(2)));
    }
    // A name written without its `;` is read as the longest of the few
    // that may be, so `&notit;` is `¬` and `it;`.
    let (length, said) = (1..=run).rev().find_map(|length| {
        let name = body.get(..length)?;
        LEGACY.binary_search(&name).ok()?;
        Some((length, named(name)?))
    })?;
    let next = bytes.get(length);
    if attribute && next.is_some_and(|byte| *byte == b'=' || byte.is_ascii_alphanumeric()) {
        return None;
    }
    Some(said.written(length.saturating_add(1)))
}

impl Said {
    const fn written(self, length: usize) -> Self {
        Self { length, ..self }
    }
}

/// What the name says, its length still to be set.
fn named(name: &str) -> Option<Said> {
    let found = NAMED
        .binary_search_by(|(listed, _)| listed.cmp(&name))
        .ok()?;
    let (_, value) = NAMED.get(found)?;
    let mut chars = value.chars();
    Some(Said {
        length: 0,
        first: chars.next()?,
        second: chars.next(),
    })
}

/// The reference `&#` followed by `number`: decimal, or hexadecimal after
/// `x` or `X`, with or without its `;`. With no digit, it is text.
fn numbered(number: &str) -> Option<Said> {
    let (digits, radix, prefix) = match number.as_bytes().first() {
        Some(b'x' | b'X') => (number.get(1..)?, 16, 3_usize),
        _ => (number, 10, 2),
    };
    let count = digits
        .bytes()
        .take_while(|byte| char::from(*byte).is_digit(radix))
        .count();
    if count == 0 {
        return None;
    }
    // A number past the last character stays past it, however long it is.
    let value = digits.bytes().take(count).fold(0u32, |value, byte| {
        let digit = char::from(byte).to_digit(radix).unwrap_or_default();
        value.saturating_mul(radix).saturating_add(digit)
    });
    let closed = usize::from(digits.as_bytes().get(count) == Some(&b';'));
    Some(Said {
        length: prefix.saturating_add(count).saturating_add(closed),
        first: character(value),
        second: None,
    })
}

/// The character a number stands for. Zero, a surrogate and a number past
/// the last character stand for U+FFFD, the replacement character.
fn character(value: u32) -> char {
    if let Some((_, char)) = WINDOWS.iter().find(|(number, _)| *number == value) {
        return *char;
    }
    match value {
        0 => char::REPLACEMENT_CHARACTER,
        _ => char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER),
    }
}

#[cfg(test)]
mod tests;
