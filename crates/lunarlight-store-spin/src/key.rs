//! Keys as the names of rows.

use std::fmt::Write as _;

use lunarlight_store::StoreError;

/// The name of the row at `key`.
pub(crate) fn name(key: &[String]) -> Result<String, StoreError> {
    if key.is_empty() {
        return Err(StoreError::refused("a key has at least one part"));
    }
    Ok(prefix(key))
}

/// What the name of each key under `key` starts with.
///
/// Each part is closed by a `~`, so no two keys have one name. Letters, digits and
/// `-` are written as they are, and any other byte as `_` and two digits: a store
/// behind the host may refuse a character in a name, and none refuses these.
pub(crate) fn prefix(key: &[String]) -> String {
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

/// The key of the row `name`, where it is one of ours.
pub(crate) fn read(name: &str) -> Option<Vec<String>> {
    name.strip_suffix('~')?.split('~').map(part).collect()
}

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
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|&part| part.to_owned()).collect()
    }

    #[test]
    fn a_key_is_written_and_read_back() {
        for (parts, written) in [
            (&["a"][..], "a~"),
            (&["a", "B-2", "c"], "a~B-2~c~"),
            (&["a/b", "~_", "."], "a_2fb~_7e_5f~_2e~"),
            (&["\u{e9}\n"], "_c3_a9_0a~"),
            (&["", ""], "~~"),
        ] {
            assert_eq!(name(&key(parts)).unwrap(), written);
            assert_eq!(read(written), Some(key(parts)));
        }
    }

    #[test]
    fn a_key_has_parts_and_a_prefix_need_not() {
        assert!(name(&[]).is_err());
        assert_eq!(prefix(&[]), "");
    }

    #[test]
    fn a_row_of_another_is_no_key() {
        for name in ["", "a", "_~", "_2~", "_zz~", "_ff~", "_\u{e9}1~"] {
            assert_eq!(read(name), None, "{name}");
        }
    }
}
