//! Keys and values as `QSettings` writes and reads them in an INI file.
//!
//! Each function follows one of `qsettings.cpp` (Qt 6):
//!
//! - [`unescaped_key`] is `iniUnescapedKey`: a `\` is the `/` that parts a
//!   group from a key, `%XX` is the character of that code and `%UXXXX` the
//!   UTF-16 unit of that code, both in hexadecimal; a `%` that starts
//!   neither is itself.
//! - [`escaped_key`] is `iniEscapedKey`: a `/` is written `\`, ASCII
//!   letters, digits, `_`, `-` and `.` as they are, any other character up
//!   to `U+00FF` as `%XX` and any other UTF-16 unit as `%UXXXX`, in upper
//!   case.
//! - [`unescaped`] is `iniUnescapedStringList` then `stringToVariant`: the
//!   value is read with the escapes `\a`, `\b`, `\f`, `\n`, `\r`, `\t`,
//!   `\v`, `\"`, `\?`, `\'` and `\\`, `\x` and hexadecimal digits, and `\`
//!   and octal digits, each giving one UTF-16 unit; a `\` before any other
//!   character drops both, and a `\` before a line end goes on to the next
//!   line. Double quotes keep what is between them, `,` and spaces among
//!   it, and a `,` outside them makes the value a list. Spaces at the start
//!   of each item are dropped, and at its end where it is not quoted. Each
//!   item is then a value of its own: `@ByteArray(…)` bytes, `@String(…)`
//!   text, `@Rect(x y w h)`, `@Size(w h)` and `@Point(x y)` numbers,
//!   `@Invalid()` no value, `@@…` text that starts with one `@`, and
//!   `@Variant(…)` and `@DateTime(…)`, which hold Qt's binary stream, kept
//!   as written. Anything else is text.
//! - [`escaped`] is `variantToString` then `iniEscapedString`, and
//!   `iniEscapedStringList` for a list: a value is written as Qt writes it.

use std::fmt::Write as _;

/// A value of an INI file, as `QSettings` reads it.
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// Text.
    Text(String),
    /// A list, which a `,` outside quotes makes: each item a value of its
    /// own. Qt writes a list of one item as that item alone, so such a
    /// list reads back as the item.
    List(Vec<Value>),
    /// `@ByteArray(…)`: the bytes, each one character of Latin-1.
    Bytes(Vec<u8>),
    /// `@Rect(x y width height)`.
    Rect(i32, i32, i32, i32),
    /// `@Size(width height)`.
    Size(i32, i32),
    /// `@Point(x y)`.
    Point(i32, i32),
    /// `@Invalid()`, no value, which Qt also writes for an empty list.
    Invalid,
    /// `@Variant(…)` or `@DateTime(…)`, which hold Qt's binary stream of a
    /// value of another type: the text it reads as, which is written back
    /// as Qt writes it.
    Kept(String),
}

impl std::fmt::Debug for Value {
    /// Which kind of value it is, and not what it says: a setting may be a
    /// credential.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text",
            Self::List(_) => "List",
            Self::Bytes(_) => "Bytes",
            Self::Rect(..) => "Rect",
            Self::Size(..) => "Size",
            Self::Point(..) => "Point",
            Self::Invalid => "Invalid",
            Self::Kept(_) => "Kept",
        })
    }
}

/// The digits Qt writes a code in.
const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// The key or the section name `written`, as Qt reads it.
pub(crate) fn unescaped_key(written: &str) -> String {
    let units: Vec<u16> = written.encode_utf16().collect();
    let mut out = Vec::with_capacity(units.len());
    let mut at = 0;
    while let Some(&unit) = units.get(at) {
        at = at.saturating_add(1);
        if unit == u16::from(b'\\') {
            out.push(u16::from(b'/'));
            continue;
        }
        if unit != u16::from(b'%') || at == units.len() {
            out.push(unit);
            continue;
        }
        let wide = units.get(at) == Some(&u16::from(b'U'));
        let first = if wide { at.saturating_add(1) } else { at };
        let count = if wide { 4 } else { 2 };
        let code = units
            .get(first..first.saturating_add(count))
            .and_then(|digits| String::from_utf16(digits).ok())
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|digits| u16::from_str_radix(&digits, 16).ok());
        match code {
            Some(code) => {
                out.push(code);
                at = first.saturating_add(count);
            }
            None => out.push(u16::from(b'%')),
        }
    }
    String::from_utf16_lossy(&out)
}

/// The key or the section name `key`, as Qt writes it.
pub(crate) fn escaped_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for unit in key.encode_utf16() {
        let byte = u8::try_from(unit).ok();
        match byte {
            Some(b'/') => out.push('\\'),
            Some(byte) if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.') => {
                out.push(char::from(byte));
            }
            Some(byte) => {
                out.push('%');
                out.push(hex(byte >> 4));
                out.push(hex(byte & 0xF));
            }
            None => {
                out.push_str("%U");
                for shift in [12, 8, 4, 0] {
                    out.push(hex(u8::try_from((unit >> shift) & 0xF).unwrap_or_default()));
                }
            }
        }
    }
    out
}

/// The digit of `nibble`, from 0 to 15.
fn hex(nibble: u8) -> char {
    char::from(HEX.get(usize::from(nibble)).copied().unwrap_or(b'0'))
}

/// The value the bytes after a key's `=` say, up to the end of the line or
/// the `;` that starts a comment, as Qt reads it.
pub(crate) fn unescaped(raw: &str) -> Value {
    let (items, list) = items(raw);
    let mut values: Vec<Value> = items
        .iter()
        .map(|item| typed(&String::from_utf16_lossy(item)))
        .collect();
    // A value holds one item at least, which it is where it is no list.
    if list {
        Value::List(values)
    } else {
        values.pop().unwrap_or(Value::Text(String::new()))
    }
}

/// The items of `raw` as UTF-16 units, as `iniUnescapedStringList` reads
/// them, and whether a `,` outside quotes makes them a list.
fn items(raw: &str) -> (Vec<Vec<u16>>, bool) {
    let units: Vec<u16> = raw.encode_utf16().collect();
    let mut items = Vec::new();
    let mut item: Vec<u16> = Vec::new();
    let mut list = false;
    let mut quoted = false;
    let mut in_quotes = false;
    let mut at = skip_spaces(&units, 0);
    // Where trailing spaces may be chopped back to: past the last escape.
    let mut keep = 0;
    while let Some(&unit) = units.get(at) {
        at = at.saturating_add(1);
        match u8::try_from(unit).unwrap_or(0) {
            b'\\' => {
                let Some(&next) = units.get(at) else {
                    // A `\` that ends the value ends it with no spaces chopped.
                    keep = item.len();
                    break;
                };
                at = at.saturating_add(1);
                let (pushed, moved) = escape(&units, at, next);
                item.extend(pushed);
                at = moved;
                keep = item.len();
            }
            b'"' => {
                quoted = true;
                in_quotes = !in_quotes;
                if !in_quotes {
                    at = skip_spaces(&units, at);
                }
            }
            b',' if !in_quotes => {
                if !quoted {
                    chop(&mut item, keep);
                }
                list = true;
                items.push(std::mem::take(&mut item));
                quoted = false;
                keep = 0;
                at = skip_spaces(&units, at);
            }
            _ => item.push(unit),
        }
    }
    if !quoted {
        chop(&mut item, keep);
    }
    items.push(item);
    (items, list)
}

/// What the escape `\` and `next` gives, with the unit after it at `at`,
/// and where the text goes on.
fn escape(units: &[u16], at: usize, next: u16) -> (Option<u16>, usize) {
    let named = match u8::try_from(next).unwrap_or(0) {
        b'a' => Some(0x07),
        b'b' => Some(0x08),
        b'f' => Some(0x0C),
        b'n' => Some(0x0A),
        b'r' => Some(0x0D),
        b't' => Some(0x09),
        b'v' => Some(0x0B),
        b'"' | b'?' | b'\'' | b'\\' => Some(next),
        _ => None,
    };
    if named.is_some() {
        return (named, at);
    }
    let radix = match u8::try_from(next).unwrap_or(0) {
        b'x' => 16,
        b'0'..=b'7' => 8,
        b'\n' | b'\r' => {
            // A line end escaped goes on to the next line; `\r\n` and
            // `\n\r` are one line end.
            let other = units.get(at).copied();
            let paired =
                other.is_some_and(|other| (other == 0x0A || other == 0x0D) && other != next);
            return (None, if paired { at.saturating_add(1) } else { at });
        }
        // Any other character after a `\` is dropped with it.
        _ => return (None, at),
    };
    let mut value: u16 = if radix == 8 {
        next.wrapping_sub(u16::from(b'0'))
    } else {
        0
    };
    let mut moved = at;
    let mut digits = usize::from(radix == 8);
    while let Some(digit) = units
        .get(moved)
        .and_then(|&unit| char::from_u32(u32::from(unit)))
        .and_then(|unit| unit.to_digit(radix))
    {
        value = value
            .wrapping_mul(u16::try_from(radix).unwrap_or(16))
            .wrapping_add(u16::try_from(digit).unwrap_or(0));
        moved = moved.saturating_add(1);
        digits = digits.saturating_add(1);
    }
    // `\x` with no digit after it gives nothing.
    ((digits > 0).then_some(value), moved)
}

/// The first unit at or after `at` that is no space and no tab.
fn skip_spaces(units: &[u16], at: usize) -> usize {
    let blanks = units
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|&&unit| unit == 0x20 || unit == 0x09)
        .count();
    at.saturating_add(blanks)
}

/// `item` with the spaces and tabs at its end gone, back to `keep` at most.
fn chop(item: &mut Vec<u16>, keep: usize) {
    while item.len() > keep
        && item
            .last()
            .is_some_and(|&unit| unit == 0x20 || unit == 0x09)
    {
        item.pop();
    }
}

/// The value the item `text` is, as `stringToVariant` reads it.
fn typed(text: &str) -> Value {
    if text.starts_with('@') && text.ends_with(')') {
        let inside = |prefix: &str| {
            text.strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(')'))
        };
        if let Some(bytes) = inside("@ByteArray(") {
            return Value::Bytes(
                bytes
                    .encode_utf16()
                    .map(|unit| u8::try_from(unit).unwrap_or(b'?'))
                    .collect(),
            );
        }
        if let Some(said) = inside("@String(") {
            return Value::Text(said.to_owned());
        }
        if text.starts_with("@Variant(") || text.starts_with("@DateTime(") {
            return Value::Kept(text.to_owned());
        }
        let numbers = |prefix: &str| {
            let at = prefix.len().saturating_sub(1);
            text.starts_with(prefix).then(|| arguments(text, at))
        };
        if let Some([x, y, width, height]) = numbers("@Rect(").as_deref() {
            return Value::Rect(*x, *y, *width, *height);
        }
        if let Some([width, height]) = numbers("@Size(").as_deref() {
            return Value::Size(*width, *height);
        }
        if let Some([x, y]) = numbers("@Point(").as_deref() {
            return Value::Point(*x, *y);
        }
        if text == "@Invalid()" {
            return Value::Invalid;
        }
    }
    match text.strip_prefix("@@") {
        Some(rest) => Value::Text(format!("@{rest}")),
        None => Value::Text(text.to_owned()),
    }
}

/// The numbers after the `(` at `at` of `text`, as `splitArgs` parts them
/// and `toInt` reads each: an item ends at a space and at each `)`, and one
/// that is no number is 0.
fn arguments(text: &str, at: usize) -> Vec<i32> {
    let mut items = Vec::new();
    let mut item = String::new();
    for character in text.get(at.saturating_add(1)..).unwrap_or_default().chars() {
        match character {
            ')' => items.push(number(&item)),
            ' ' => items.push(number(&std::mem::take(&mut item))),
            other => item.push(other),
        }
    }
    items
}

/// The number `item` says, as `QString::toInt` reads it: an optional sign
/// and decimal digits that 32 bits hold, white space at its edges left out;
/// 0 for anything else.
fn number(item: &str) -> i32 {
    // Qt trims what `QChar::isSpace` calls space, Unicode's white space.
    let trimmed = item.trim();
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return 0;
    }
    trimmed.parse().unwrap_or(0)
}

/// `value` as Qt writes it after a key's `=`.
///
/// # Errors
///
/// A list within a list, which Qt writes only as its binary stream.
pub(crate) fn escaped(value: &Value) -> Result<String, Nested> {
    match value {
        Value::List(items) if items.is_empty() => Ok("@Invalid()".to_owned()),
        Value::List(items) => {
            let mut written = Vec::with_capacity(items.len());
            for item in items {
                if matches!(item, Value::List(_)) {
                    return Err(Nested);
                }
                written.push(escaped_string(&spelled(item)));
            }
            Ok(written.join(", "))
        }
        other => Ok(escaped_string(&spelled(other))),
    }
}

/// A list was to be written within a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Nested;

/// The text Qt makes of a value that is no list, as `variantToString`
/// makes it.
fn spelled(value: &Value) -> String {
    match value {
        Value::Text(text) if text.contains('\0') => format!("@String({text})"),
        Value::Text(text) if text.starts_with('@') => format!("@{text}"),
        Value::Text(text) | Value::Kept(text) => text.clone(),
        Value::Bytes(bytes) => {
            let latin: String = bytes.iter().map(|&byte| char::from(byte)).collect();
            format!("@ByteArray({latin})")
        }
        Value::Rect(x, y, width, height) => format!("@Rect({x} {y} {width} {height})"),
        Value::Size(width, height) => format!("@Size({width} {height})"),
        Value::Point(x, y) => format!("@Point({x} {y})"),
        Value::Invalid | Value::List(_) => "@Invalid()".to_owned(),
    }
}

/// `text` as `iniEscapedString` writes it.
fn escaped_string(text: &str) -> String {
    // A byte array and a binary stream, a date's among them, are written a
    // character a byte, each past ASCII as its code; anything else as UTF-8.
    let codec = !["@ByteArray(", "@Variant(", "@DateTime("]
        .iter()
        .any(|prefix| text.starts_with(prefix));
    let mut out = String::with_capacity(text.len());
    let mut quotes = false;
    let mut digit_escaped = false;
    for character in text.chars() {
        let code = u32::from(character);
        quotes |= matches!(character, ';' | ',' | '=');
        if digit_escaped && character.is_ascii_hexdigit() {
            let _ = write!(out, "\\x{code:x}");
            continue;
        }
        digit_escaped = false;
        match character {
            '\0' => {
                out.push_str("\\0");
                digit_escaped = true;
            }
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{B}' => out.push_str("\\v"),
            '"' | '\\' => {
                out.push('\\');
                out.push(character);
            }
            _ if code <= 0x1F || (code >= 0x7F && !codec) => {
                // Writing to a `String` cannot fail, so the result says nothing.
                for unit in character.encode_utf16(&mut [0; 2]) {
                    let _ = write!(out, "\\x{unit:x}");
                }
                digit_escaped = true;
            }
            _ => out.push(character),
        }
    }
    if quotes || out.starts_with(' ') || out.ends_with(' ') {
        format!("\"{out}\"")
    } else {
        out
    }
}

#[cfg(test)]
mod tests;
