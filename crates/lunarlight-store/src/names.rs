//! Keys as the names of items, for a backend whose store names an item by
//! one text and lists the names that start with another.
//!
//! Each part of a key is closed by a `~`, so no two keys have one name, and
//! the name of each key under another starts with the name of that one.
//! Letters, digits and `-` are written as they are, and any other byte as
//! `_` and its two lower-case hexadecimal digits: a store may refuse some
//! characters in a name, and more of them in a prefix, and none refuses
//! these. So a name is never more than those, `_` and `~`, and a backend
//! may name what is not a key with any other character.
//!
//! ```
//! use lunarlight_store::names;
//!
//! let key = ["notes".to_owned(), "a/b".to_owned()];
//! assert_eq!(names::name(&key)?, "notes~a_2fb~");
//! assert_eq!(names::read("notes~a_2fb~"), Some(key.to_vec()));
//! # Ok::<(), lunarlight_store::StoreError>(())
//! ```

use std::fmt::Write as _;

use crate::error::StoreError;

/// The name of the item at `key`.
///
/// # Errors
///
/// When `key` has no parts, which no item is at.
pub fn name(key: &[String]) -> Result<String, StoreError> {
    if key.is_empty() {
        return Err(StoreError::refused("a key has at least one part"));
    }
    Ok(prefix(key))
}

/// What the name of each key under `key` starts with: the empty text for
/// the whole store.
#[must_use]
pub fn prefix(key: &[String]) -> String {
    let mut name = String::new();
    for part in key {
        for byte in part.bytes() {
            if byte.is_ascii_alphanumeric() || byte == b'-' {
                name.push(char::from(byte));
            } else {
                // Writing to a `String` does not fail.
                let _ = write!(name, "_{byte:02x}");
            }
        }
        name.push('~');
    }
    name
}

/// The key whose name is `name`, where it is one.
///
/// A name is a key's only where writing that key gives the name back. An
/// item another program named otherwise, such as `_41~` for the `A~` of
/// `["A"]`, or `_2F~` for the `_2f~` of `["/"]`, is no key: it would be
/// listed under a key whose item is another.
#[must_use]
pub fn read(name: &str) -> Option<Vec<String>> {
    let key = name
        .strip_suffix('~')?
        .split('~')
        .map(part)
        .collect::<Option<Vec<_>>>()?;
    (prefix(&key) == name).then_some(key)
}

/// A part as it was written, with each `_` and the two digits after it read
/// as the byte they are.
fn part(written: &str) -> Option<String> {
    let mut pieces = written.split('_');
    let mut bytes = pieces.next()?.as_bytes().to_vec();
    for piece in pieces {
        let (byte, rest) = piece.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(byte, 16).ok()?);
        bytes.extend_from_slice(rest.as_bytes());
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
