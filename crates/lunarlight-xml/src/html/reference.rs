//! HTML's character references, read as a browser reads them.
//!
//! Unlike XML, HTML refuses no reference: one it does not know is text, a
//! name it knows may be written without its `;`, and a number names some
//! character whatever it is. Nothing here fails, and nothing a reference
//! says is longer than two characters.

use lunarlight_lines::windows_1252;

use crate::decode::Said;
use crate::html::entities::{LEGACY, NAMED};

/// The longest name in the list, without its `;`.
const MOST_NAME_BYTES: usize = 31;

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
        .take(MOST_NAME_BYTES)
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

/// The character a number stands for. From 128 to 159 it is the character
/// of Windows-1252, which is what a page that writes `&#150;` means, and
/// a number Windows-1252 leaves undefined stands for itself. Zero, a
/// surrogate and a number past the last character stand for U+FFFD, the
/// replacement character.
fn character(value: u32) -> char {
    if let Ok(byte @ 0x80..=0x9F) = u8::try_from(value) {
        return windows_1252(byte);
    }
    match value {
        0 => char::REPLACEMENT_CHARACTER,
        _ => char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER),
    }
}

#[cfg(test)]
mod tests;
