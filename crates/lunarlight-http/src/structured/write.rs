//! Writing a field, as RFC 9651, section 4.1, writes one.

use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::{
    Bare, Dictionary, InnerList, Item, MOST_INTEGER, Member, StructuredError, key_byte, key_start,
    token_byte,
};

/// `list` as a field's value: its members apart by `, `.
///
/// # Errors
///
/// [`StructuredError::Unwritable`] where a value is not one RFC 9651 can
/// write.
pub fn write_list(list: &[Member]) -> Result<String, StructuredError> {
    let mut out = String::new();
    for (at, member) in list.iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        member.write_to(&mut out)?;
    }
    Ok(out)
}

/// `dictionary` as a field's value: each key, and `=` and its value but
/// where the value is `?1` alone, which a key without one means.
///
/// # Errors
///
/// [`StructuredError::Unwritable`] where a key or a value is not one RFC
/// 9651 can write.
pub fn write_dictionary(dictionary: &Dictionary) -> Result<String, StructuredError> {
    let mut out = String::new();
    for (at, (key, member)) in dictionary.iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        write_key(&mut out, key)?;
        match member {
            Member::Item(Item {
                bare: Bare::Boolean(true),
                parameters,
            }) => write_parameters(&mut out, parameters)?,
            member => {
                out.push('=');
                member.write_to(&mut out)?;
            }
        }
    }
    Ok(out)
}

impl Member {
    /// The member as a list writes it.
    ///
    /// # Errors
    ///
    /// [`StructuredError::Unwritable`] where a value is not one RFC 9651
    /// can write.
    pub fn write(&self) -> Result<String, StructuredError> {
        let mut out = String::new();
        self.write_to(&mut out)?;
        Ok(out)
    }

    fn write_to(&self, out: &mut String) -> Result<(), StructuredError> {
        match self {
            Self::Item(item) => item.write_to(out),
            Self::InnerList(list) => list.write_to(out),
        }
    }
}

impl InnerList {
    /// The list as a field writes it: `(`, its items apart by spaces, `)`,
    /// then its parameters.
    ///
    /// # Errors
    ///
    /// [`StructuredError::Unwritable`] where a value is not one RFC 9651
    /// can write.
    pub fn write(&self) -> Result<String, StructuredError> {
        let mut out = String::new();
        self.write_to(&mut out)?;
        Ok(out)
    }

    fn write_to(&self, out: &mut String) -> Result<(), StructuredError> {
        out.push('(');
        for (at, item) in self.items.iter().enumerate() {
            if at > 0 {
                out.push(' ');
            }
            item.write_to(out)?;
        }
        out.push(')');
        write_parameters(out, &self.parameters)
    }
}

impl Item {
    /// The item as a field writes it: its value, then its parameters.
    ///
    /// # Errors
    ///
    /// [`StructuredError::Unwritable`] where a value is not one RFC 9651
    /// can write.
    pub fn write(&self) -> Result<String, StructuredError> {
        let mut out = String::new();
        self.write_to(&mut out)?;
        Ok(out)
    }

    fn write_to(&self, out: &mut String) -> Result<(), StructuredError> {
        self.bare.write_to(out)?;
        write_parameters(out, &self.parameters)
    }
}

impl Bare {
    /// The value as a field writes it.
    ///
    /// # Errors
    ///
    /// [`StructuredError::Unwritable`] where it is not one RFC 9651 can
    /// write.
    pub fn write(&self) -> Result<String, StructuredError> {
        let mut out = String::new();
        self.write_to(&mut out)?;
        Ok(out)
    }

    fn write_to(&self, out: &mut String) -> Result<(), StructuredError> {
        match self {
            Self::Integer(number) => write_integer(out, *number),
            Self::Decimal(decimal) => {
                let _ = write!(out, "{decimal}");
                Ok(())
            }
            Self::String(text) => write_string(out, text),
            Self::Token(token) => write_token(out, token),
            Self::Bytes(bytes) => {
                let _ = write!(out, ":{}:", STANDARD.encode(bytes));
                Ok(())
            }
            Self::Boolean(flag) => {
                out.push_str(if *flag { "?1" } else { "?0" });
                Ok(())
            }
            Self::Date(seconds) => {
                out.push('@');
                write_integer(out, *seconds)
            }
            Self::DisplayString(text) => {
                write_display_string(out, text);
                Ok(())
            }
        }
    }
}

/// Each parameter as `;key`, and `=value` but where the value is `?1`.
fn write_parameters(
    out: &mut String,
    parameters: &[(String, Bare)],
) -> Result<(), StructuredError> {
    for (key, value) in parameters {
        out.push(';');
        write_key(out, key)?;
        if *value != Bare::Boolean(true) {
            out.push('=');
            value.write_to(out)?;
        }
    }
    Ok(())
}

fn write_key(out: &mut String, key: &str) -> Result<(), StructuredError> {
    let bytes = key.as_bytes();
    let first = bytes.first().copied().is_some_and(key_start);
    if !first || !bytes.iter().all(|byte| key_byte(*byte)) {
        return Err(StructuredError::Unwritable);
    }
    out.push_str(key);
    Ok(())
}

fn write_integer(out: &mut String, number: i64) -> Result<(), StructuredError> {
    if number.unsigned_abs() > MOST_INTEGER.unsigned_abs() {
        return Err(StructuredError::Unwritable);
    }
    let _ = write!(out, "{number}");
    Ok(())
}

/// A string, with `"` and `\` escaped; any byte that is not printable
/// ASCII cannot be written in one, and is refused rather than dropped.
fn write_string(out: &mut String, text: &str) -> Result<(), StructuredError> {
    if !text.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        return Err(StructuredError::Unwritable);
    }
    out.push('"');
    for character in text.chars() {
        if matches!(character, '"' | '\\') {
            out.push('\\');
        }
        out.push(character);
    }
    out.push('"');
    Ok(())
}

fn write_token(out: &mut String, token: &str) -> Result<(), StructuredError> {
    let bytes = token.as_bytes();
    let first = bytes
        .first()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'*');
    if !first || !bytes.iter().skip(1).all(|byte| token_byte(*byte)) {
        return Err(StructuredError::Unwritable);
    }
    out.push_str(token);
    Ok(())
}

/// A display string: each byte of its UTF-8 that is `%`, `"` or not
/// printable ASCII as `%` and two lower-case hex digits.
fn write_display_string(out: &mut String, text: &str) {
    out.push_str("%\"");
    for byte in text.bytes() {
        if matches!(byte, b'%' | b'"') || !(b' '..=b'~').contains(&byte) {
            let _ = write!(out, "%{byte:02x}");
        } else {
            out.push(char::from(byte));
        }
    }
    out.push('"');
}
