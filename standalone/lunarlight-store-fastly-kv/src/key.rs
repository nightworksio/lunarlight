//! Keys as the names of items.

use std::fmt::Write as _;

use lunarlight_store::StoreError;

use crate::layout::Names;

/// The name of the item at `key`.
pub(crate) fn name(names: Names, key: &[String]) -> Result<String, StoreError> {
    if key.is_empty() {
        return Err(StoreError::refused("a key has at least one part"));
    }
    Ok(match names {
        Names::Escaped => prefix(names, key),
        Names::Joined(separator) => joined(key, separator),
    })
}

/// What the name of each key under `key` starts with.
pub(crate) fn prefix(names: Names, key: &[String]) -> String {
    match names {
        Names::Escaped => escaped(key),
        Names::Joined(_) if key.is_empty() => String::new(),
        Names::Joined(separator) => {
            let mut name = joined(key, separator);
            name.push(separator);
            name
        }
    }
}

/// The key of the item `name`, where it is one of ours.
pub(crate) fn read(names: Names, name: &str) -> Option<Vec<String>> {
    match names {
        Names::Escaped => {
            let parts = name.strip_suffix('~')?.split('~');
            parts.map(|part| decoded(part, '_')).collect()
        }
        Names::Joined(separator) => {
            let parts = name.split(separator);
            parts.map(|part| decoded(part, '%')).collect()
        }
    }
}

/// Each part closed by a `~`, so no two keys have one name. Letters, digits and
/// `-` are written as they are, and any other byte as `_` and two digits: Fastly
/// refuses some characters in a name, and more of them in a prefix.
fn escaped(key: &[String]) -> String {
    let mut name = String::new();
    for part in key {
        for byte in part.bytes() {
            if byte.is_ascii_alphanumeric() || byte == b'-' {
                name.push(char::from(byte));
            } else {
                name.push('_');
                name.push_str(&hex(&[byte]));
            }
        }
        name.push('~');
    }
    name
}

/// The parts joined by `separator`, with it and `%` within a part written as `%`
/// and the two digits of each of their bytes.
fn joined(key: &[String], separator: char) -> String {
    let mut name = String::new();
    for (place, part) in key.iter().enumerate() {
        if place > 0 {
            name.push(separator);
        }
        for character in part.chars() {
            if character == separator || character == '%' {
                let mut bytes = [0; 4];
                for byte in character.encode_utf8(&mut bytes).bytes() {
                    // Writing to a `String` does not fail.
                    let _ = write!(name, "%{byte:02X}");
                }
            } else {
                name.push(character);
            }
        }
    }
    name
}

/// Each of `bytes` as two digits.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut digits = String::new();
    for byte in bytes {
        // Writing to a `String` does not fail.
        let _ = write!(digits, "{byte:02x}");
    }
    digits
}

/// A part as it was written, with each `escape` and two digits read as the byte
/// they are.
fn decoded(written: &str, escape: char) -> Option<String> {
    let mut pieces = written.split(escape);
    let mut bytes = pieces.next()?.as_bytes().to_vec();
    for piece in pieces {
        let (byte, rest) = piece.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(byte, 16).ok()?);
        bytes.extend_from_slice(rest.as_bytes());
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|&part| part.to_owned()).collect()
    }

    const ESCAPED: Names = Names::Escaped;
    const JOINED: Names = Names::Joined('/');

    #[test]
    fn a_key_is_written_and_read_back() {
        for (parts, written) in [
            (&["a"][..], "a~"),
            (&["a", "B-2", "c"], "a~B-2~c~"),
            (&["a/b", "~_", "."], "a_2fb~_7e_5f~_2e~"),
            (&["\u{e9}\n"], "_c3_a9_0a~"),
            (&["", ""], "~~"),
        ] {
            assert_eq!(name(ESCAPED, &key(parts)).unwrap(), written);
            assert_eq!(read(ESCAPED, written), Some(key(parts)));
        }
    }

    #[test]
    fn a_key_is_joined_and_read_back() {
        for (parts, written) in [
            (&["a"][..], "a"),
            (&["a", "B-2", "c"], "a/B-2/c"),
            (&["a/b", "%", "~_."], "a%2Fb/%25/~_."),
            (&["\u{e9}\n"], "\u{e9}\n"),
            (&["", ""], "/"),
        ] {
            assert_eq!(name(JOINED, &key(parts)).unwrap(), written);
            assert_eq!(read(JOINED, written), Some(key(parts)));
        }
        let wide = Names::Joined('\u{e9}');
        let written = name(wide, &key(&["\u{e9}", "b"])).unwrap();
        assert_eq!(written, "%C3%A9\u{e9}b");
        assert_eq!(read(wide, &written), Some(key(&["\u{e9}", "b"])));
    }

    #[test]
    fn a_key_has_parts_and_a_prefix_need_not() {
        for names in [ESCAPED, JOINED] {
            assert!(name(names, &[]).is_err());
            assert_eq!(prefix(names, &[]), "");
        }
        assert_eq!(prefix(JOINED, &key(&["a", "b"])), "a/b/");
        assert_eq!(prefix(ESCAPED, &key(&["a", "b"])), "a~b~");
    }

    #[test]
    fn an_item_of_another_is_no_key() {
        for name in ["", "a", "_~", "_2~", "_zz~", "_ff~", "_\u{e9}1~"] {
            assert_eq!(read(ESCAPED, name), None, "{name}");
        }
        for name in ["%", "a/%2", "%zz", "%ff", "%\u{e9}1"] {
            assert_eq!(read(JOINED, name), None, "{name}");
        }
    }
}
