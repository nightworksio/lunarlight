//! The tokens of JSON that are more than one byte: strings and numbers.
//!
//! Each is read byte by byte from where it starts, and says where it ends.
//! What a string says is borrowed from the text where it has no escape,
//! which is most strings, and built only where it has one.

use std::borrow::Cow;

use crate::Kind;
use crate::style::Marks;

/// Why a token is not JSON, and the byte it is wrong at.
pub(crate) type Wrong = (Kind, usize);

/// Reads the string whose opening quote is at `start` of `text`: where it
/// ends, just after its closing quote, and what it says. What it shows of
/// how the document writes strings goes into `marks`.
pub(crate) fn string<'t>(
    text: &'t str,
    start: usize,
    marks: &mut Marks,
) -> Result<(usize, Cow<'t, str>), Wrong> {
    let bytes = text.as_bytes();
    let mut at = start.saturating_add(1);
    // The bytes from `run` to `at` are copied as they are.
    let mut run = at;
    let mut built: Option<String> = None;
    loop {
        let Some(&byte) = bytes.get(at) else {
            return Err((Kind::End, bytes.len()));
        };
        match byte {
            b'"' => {
                let rest = text.get(run..at).unwrap_or_default();
                let said = match built {
                    Some(mut built) => {
                        built.push_str(rest);
                        Cow::Owned(built)
                    }
                    None => Cow::Borrowed(rest),
                };
                return Ok((at.saturating_add(1), said));
            }
            b'\\' => {
                let built = built.get_or_insert_with(String::new);
                built.push_str(text.get(run..at).unwrap_or_default());
                let (character, end) = escape(bytes, at, marks)?;
                built.push(character);
                at = end;
                run = at;
            }
            0..=0x1f => return Err((Kind::Control, at)),
            _ => {
                marks.raw(byte);
                at = at.saturating_add(1);
            }
        }
    }
}

/// Reads the escape whose backslash is at `at`: the character it stands
/// for, and where it ends.
fn escape(bytes: &[u8], at: usize, marks: &mut Marks) -> Result<(char, usize), Wrong> {
    let Some(&kind) = bytes.get(at.saturating_add(1)) else {
        return Err((Kind::End, bytes.len()));
    };
    let character = match kind {
        b'"' => '"',
        b'\\' => '\\',
        b'/' => {
            marks.escaped('/', true);
            '/'
        }
        b'b' => '\u{8}',
        b'f' => '\u{c}',
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'u' => return unicode(bytes, at, marks),
        _ => return Err((Kind::Escape, at)),
    };
    Ok((character, at.saturating_add(2)))
}

/// Reads the `\u` escape whose backslash is at `at`, and the one after it
/// where the two are the halves of one character.
fn unicode(bytes: &[u8], at: usize, marks: &mut Marks) -> Result<(char, usize), Wrong> {
    let high = hex(bytes, at, marks)?;
    let (code, end) = if (0xD800..0xDC00).contains(&high) {
        let low = if bytes.get(at.saturating_add(6)..at.saturating_add(8)) == Some(b"\\u") {
            hex(bytes, at.saturating_add(6), marks)?
        } else {
            return Err((Kind::Surrogate, at));
        };
        if !(0xDC00..0xE000).contains(&low) {
            return Err((Kind::Surrogate, at));
        }
        (
            high.saturating_sub(0xD800)
                .saturating_mul(0x400)
                .saturating_add(low.saturating_sub(0xDC00))
                .saturating_add(0x1_0000),
            at.saturating_add(12),
        )
    } else {
        (high, at.saturating_add(6))
    };
    // What is left that names no character is the second half alone.
    let character = char::from_u32(code).ok_or((Kind::Surrogate, at))?;
    marks.escaped(character, false);
    Ok((character, end))
}

/// The four hexadecimal digits of the `\u` escape whose backslash is at
/// `at`, as a number.
fn hex(bytes: &[u8], at: usize, marks: &mut Marks) -> Result<u32, Wrong> {
    let mut code = 0_u32;
    for offset in 2..6 {
        let Some(&digit) = bytes.get(at.saturating_add(offset)) else {
            return Err((Kind::End, bytes.len()));
        };
        let value = char::from(digit).to_digit(16).ok_or((Kind::Escape, at))?;
        marks.hex(digit);
        code = code.saturating_mul(16).saturating_add(value);
    }
    Ok(code)
}

/// Where the number that starts at `start` of `bytes` ends, or `None` where
/// it is not written as JSON writes one.
///
/// A digit right after the number is part of what is wrong, not the start
/// of the next token: `01` is a zero before another digit, not two numbers.
pub(crate) fn number(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start;
    if bytes.get(at) == Some(&b'-') {
        at = at.saturating_add(1);
    }
    at = match bytes.get(at) {
        Some(b'0') => at.saturating_add(1),
        Some(b'1'..=b'9') => digits(bytes, at),
        _ => return None,
    };
    if bytes.get(at) == Some(&b'.') {
        at = some_digits(bytes, at.saturating_add(1))?;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at = at.saturating_add(1);
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at = at.saturating_add(1);
        }
        at = some_digits(bytes, at)?;
    }
    if bytes.get(at).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    Some(at)
}

/// Whether `text` is one number, as JSON writes one, and nothing else.
pub(crate) fn is_number(text: &str) -> bool {
    number(text.as_bytes(), 0) == Some(text.len())
}

/// Where the digits from `at` end.
fn digits(bytes: &[u8], at: usize) -> usize {
    let count = bytes
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    at.saturating_add(count)
}

/// Where the digits from `at` end, where there is at least one.
fn some_digits(bytes: &[u8], at: usize) -> Option<usize> {
    let end = digits(bytes, at);
    (end > at).then_some(end)
}

#[cfg(test)]
mod tests;
