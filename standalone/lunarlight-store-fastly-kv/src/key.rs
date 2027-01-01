//! Keys as the names of items.
//!
//! In this crate's own layout a name is written as every store with flat names
//! writes one, by `lunarlight_store::names`. In another program's, the parts are
//! joined by a character.

use lunarlight_encoding::percent::write_escape;
use lunarlight_store::StoreError;

use crate::layout::Names;

/// The longest name Fastly gives an item, in bytes.
const MOST_NAME_BYTES: usize = 1024;

/// The longest key whose name Fastly takes whatever its parts hold, as
/// `lunarlight_store::key_bytes` counts it.
///
/// A byte is written as three at most, `_2e` or `%2F`, and a part is closed by
/// one; a character that joins the parts and is four bytes long is as long
/// where it stands between two.
pub(crate) const fn most(names: Names) -> usize {
    match names {
        Names::Joined(separator) if separator.len_utf8() > 3 => MOST_NAME_BYTES / 4,
        Names::Escaped | Names::Joined(_) => MOST_NAME_BYTES / 3,
    }
}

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
        Names::Escaped => lunarlight_store::names::prefix(key),
        Names::Joined(_) if key.is_empty() => String::new(),
        Names::Joined(separator) => {
            let mut name = joined(key, separator);
            name.push(separator);
            name
        }
    }
}

/// The key of the item `name`, where it is one of ours: where writing that key
/// gives `name` back.
pub(crate) fn read(names: Names, name: &str) -> Option<Vec<String>> {
    match names {
        Names::Escaped => lunarlight_store::names::read(name),
        Names::Joined(separator) => {
            let parts = name.split(separator);
            parts.map(|part| unjoined(part, separator)).collect()
        }
    }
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
                name.push_str(&escaped(character));
            } else {
                name.push(character);
            }
        }
    }
    name
}

/// `character` as `%` and the two upper-case digits of each of its bytes.
fn escaped(character: char) -> String {
    let mut bytes = [0; 4];
    let mut written = String::new();
    for byte in character.encode_utf8(&mut bytes).bytes() {
        write_escape(&mut written, byte);
    }
    written
}

/// A part as [`joined`] wrote it, where it is one: a `%` begins the escape of
/// `%` or of `separator`, and nothing else. So `a%20b`, which another program
/// may write for `a b`, and `a%2fb` beside `a%2Fb`, are no part, as writing a
/// part never gives them.
fn unjoined(written: &str, separator: char) -> Option<String> {
    let (percent, apart) = (escaped('%'), escaped(separator));
    let mut part = String::new();
    let mut rest = written;
    while let Some(at) = rest.find('%') {
        let (before, from) = rest.split_at_checked(at)?;
        part.push_str(before);
        rest = if let Some(after) = from.strip_prefix(percent.as_str()) {
            part.push('%');
            after
        } else {
            part.push(separator);
            from.strip_prefix(apart.as_str())?
        };
    }
    part.push_str(rest);
    Some(part)
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::{every_text, key};

    use super::*;

    const ESCAPED: Names = Names::Escaped;
    const JOINED: Names = Names::Joined('/');

    #[test]
    fn a_key_is_written_as_every_store_with_flat_names_writes_one() {
        for (parts, written) in [(&["a"][..], "a~"), (&["a/b", "~"], "a_2fb~_7e~")] {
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
            (&["%2F", "%25"], "%252F/%2525"),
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

    /// What is written longest is an escaped byte, and a character that joins
    /// parts of nothing.
    #[test]
    fn a_key_of_the_most_bytes_has_a_name_fastly_takes_in_either_layout() {
        for (names, most_bytes) in [
            (ESCAPED, 341),
            (JOINED, 341),
            (Names::Joined('\u{ffff}'), 341),
            (Names::Joined('\u{10000}'), 256),
        ] {
            assert_eq!(most(names), most_bytes, "{names:?}");
            let apart = match names {
                Names::Escaped => '.',
                Names::Joined(separator) => separator,
            };
            let filled = apart
                .to_string()
                .repeat((most_bytes - 1) / apart.len_utf8());
            let empty = vec![String::new(); most_bytes];
            for key in [vec![filled], empty] {
                assert!(lunarlight_store::key_bytes(&key) <= most_bytes);
                let named = name(names, &key).unwrap();
                assert!(named.len() <= MOST_NAME_BYTES, "{names:?}: {}", named.len());
            }
        }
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
        for name in ["", "a", "_~", "_2~", "_zz~", "_ff~", "_\u{e9}1~", "_41~"] {
            assert_eq!(read(ESCAPED, name), None, "{name}");
        }
        // Each is what writing no key gives: `a%20b` is how another program may
        // write `a b`, and `a%2fb` is not how `a/b` is written.
        for name in [
            "%", "a/%2", "%zz", "%ff", "%\u{e9}1", "a%20b", "a%2fb", "%2f", "%41",
        ] {
            assert_eq!(read(JOINED, name), None, "{name}");
        }
        let wide = Names::Joined('\u{e9}');
        assert_eq!(read(wide, "%C3%A9"), Some(key(&["\u{e9}"])));
        for name in ["%c3%a9", "%C3", "%C3%A8"] {
            assert_eq!(read(wide, name), None, "{name}");
        }
    }

    #[test]
    fn a_name_is_a_key_only_where_writing_the_key_gives_it_back() {
        for (names, characters) in [
            (JOINED, &["a", "/", "%", "2", "5", "F", "f", "\u{e9}"][..]),
            (
                Names::Joined('\u{e9}'),
                &["\u{e9}", "%", "C", "3", "A", "9", "a"],
            ),
            (ESCAPED, &["a", "A", "~", "_", "2", "f", "F", "4", "1"]),
        ] {
            for written in every_text(characters, 4) {
                if let Some(key) = read(names, &written) {
                    let again = name(names, &key).unwrap();
                    assert_eq!(again, written, "{names:?}");
                }
            }
        }
    }
}
