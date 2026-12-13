//! A value of a TOML file: read from what the file writes, and written so
//! that a TOML reader reads back exactly it.

use std::fmt;

/// A value a TOML file holds, of a type every language reads the same way.
///
/// A float has no one spelling in every language, and a date or a time is
/// held differently by each reader, so neither is one: reading one answers
/// nothing, and a caller that sets one writes it as text.
#[derive(Clone, PartialEq, Eq)]
pub enum Value {
    /// A string, of any of TOML's four kinds.
    Text(String),
    /// An integer that fits in 64 bits, in decimal, hexadecimal, octal or
    /// binary, with `_` between its digits or not. One past those bits is
    /// no value here, as a TOML reader refuses it.
    Integer(i64),
    /// `true` or `false`.
    Bool(bool),
    /// An array, each item a value of its own.
    List(Vec<Value>),
}

impl fmt::Debug for Value {
    /// Which kind of value it is, and not what it says: a setting may be a
    /// credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text",
            Self::Integer(_) => "Integer",
            Self::Bool(_) => "Bool",
            Self::List(_) => "List",
        })
    }
}

impl Value {
    /// The value as TOML writes it: text in double quotes with its escapes,
    /// or in single quotes where `literal` and nothing in it needs one, an
    /// integer in decimal, and an array's items parted by `, `.
    ///
    /// A text written over one in single quotes keeps them where it can,
    /// as the author chose them, which is why `literal` is asked. An item
    /// of a list is always in double quotes: a list is written whole, with
    /// no item of it the author's.
    pub(crate) fn written(&self, literal: bool) -> String {
        let mut out = String::new();
        self.write(literal, &mut out);
        out
    }

    fn write(&self, literal: bool, out: &mut String) {
        match self {
            Self::Text(text) if literal && literal_holds(text) => {
                out.push('\'');
                out.push_str(text);
                out.push('\'');
            }
            Self::Text(text) => quoted(text, out),
            Self::Integer(number) => out.push_str(&number.to_string()),
            Self::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
            Self::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    item.write(false, out);
                }
                out.push(']');
            }
        }
    }
}

/// Whether `byte` is a control character no TOML string or comment holds
/// as it is: any below a space but the tab, and DEL.
pub(crate) const fn control(byte: u8) -> bool {
    (byte < 0x20 && byte != b'\t') || byte == 0x7f
}

/// Whether `text` can be written between single quotes, which escape
/// nothing: it holds no `'` and no control character but the tab.
fn literal_holds(text: &str) -> bool {
    !text.bytes().any(|byte| byte == b'\'' || control(byte))
}

/// `text` in double quotes, a `"`, a `\` and every control character
/// escaped: by its short escape where TOML 1.0 has one, and by its code
/// otherwise, which every TOML reader reads.
pub(crate) fn quoted(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            other if u8::try_from(other).is_ok_and(control) => {
                // A control character is below 0x80, so two of its four
                // digits are always `00`.
                let code = u32::from(other);
                out.push_str("\\u00");
                for nibble in [code >> 4, code & 0xf] {
                    out.extend(
                        char::from_digit(nibble, 16).map(|digit| digit.to_ascii_uppercase()),
                    );
                }
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

/// Whether `byte` may be in a bare key: an ASCII letter or digit, `_` or
/// `-`.
pub(crate) const fn bare_key(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// The key `step` as TOML writes it: bare where every byte of it may be,
/// and in double quotes otherwise.
pub(crate) fn key(step: &str) -> String {
    if !step.is_empty() && step.bytes().all(bare_key) {
        return step.to_owned();
    }
    let mut out = String::new();
    quoted(step, &mut out);
    out
}

/// The keys `steps` as one dotted key.
pub(crate) fn dotted<S: AsRef<str>>(steps: &[S]) -> String {
    let keys: Vec<String> = steps.iter().map(|step| key(step.as_ref())).collect();
    keys.join(".")
}

/// The integer a bare value `word` writes, as TOML reads one: a sign and
/// decimal digits without a leading zero, or `0x`, `0o` or `0b` and digits
/// of that base without a sign; a `_` only between two digits. Nothing for
/// any other word, and for one past 64 bits.
pub(crate) fn integer(word: &str) -> Option<i64> {
    let based = [("0x", 16), ("0o", 8), ("0b", 2)]
        .into_iter()
        .find_map(|(prefix, radix)| word.strip_prefix(prefix).map(|digits| (digits, radix)));
    let (negative, digits, radix) = if let Some((digits, radix)) = based {
        (false, digits, radix)
    } else {
        let (negative, digits) = match word.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, word.strip_prefix('+').unwrap_or(word)),
        };
        if digits.len() > 1 && digits.starts_with('0') {
            return None;
        }
        (negative, digits, 10)
    };
    let parted = digits.split('_');
    let mut clean = String::with_capacity(digits.len());
    for part in parted {
        if part.is_empty() || !part.chars().all(|digit| digit.is_digit(radix)) {
            return None;
        }
        clean.push_str(part);
    }
    let magnitude = u64::from_str_radix(&clean, radix).ok()?;
    if negative {
        0_i64.checked_sub_unsigned(magnitude)
    } else {
        i64::try_from(magnitude).ok()
    }
}

#[cfg(test)]
mod tests;
