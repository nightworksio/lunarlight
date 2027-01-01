//! Keys as the names of items.
//!
//! In this crate's own layout a name is written as every store with flat names
//! writes one, by `lunarlight_store::names`. In another program's, the parts are
//! joined by a character.

use lunarlight_encoding::percent::write_escape;
use lunarlight_store::StoreError;

use crate::layout::Names;

/// The longest name Fastly gives an item, in bytes.
pub(crate) const MOST_NAME_BYTES: usize = 1024;

/// The characters Fastly refuses anywhere in a name. It refuses one that
/// begins with a `.` too, which `.`, `..` and `.well-known/acme-challenge/` do.
pub(crate) const REFUSED: [char; 7] = ['#', ';', '?', '^', '|', '\n', '\r'];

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

/// The name of the item at `key`, or nothing where Fastly has no item of such a
/// name: of none so long, of none of no bytes, as one empty part is named where
/// parts are joined, and of none that begins with a `.`, as an empty part joined
/// to another by it does.
pub(crate) fn name(names: Names, key: &[String]) -> Result<Option<String>, StoreError> {
    if key.is_empty() {
        return Err(StoreError::partless());
    }
    let name = match names {
        Names::Escaped => prefix(names, key),
        Names::Joined(separator) => joined(key, separator),
    };
    let taken = (1..=MOST_NAME_BYTES).contains(&name.len()) && !name.starts_with('.');
    Ok(taken.then_some(name))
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
            let key = parts.map(unjoined).collect::<Option<Vec<_>>>()?;
            (joined(&key, separator) == name).then_some(key)
        }
    }
}

/// The parts joined by `separator`. Within a part, `separator`, `%` and each
/// character Fastly refuses in a name are written as `%` and the two digits of
/// each of their bytes, and so is a `.` the name would begin with.
fn joined(key: &[String], separator: char) -> String {
    let mut name = String::new();
    for (place, part) in key.iter().enumerate() {
        if place > 0 {
            name.push(separator);
        }
        for character in part.chars() {
            let apart = character == separator || character == '%';
            let refused = REFUSED.contains(&character) || (character == '.' && name.is_empty());
            if apart || refused {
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

/// `written` with each `%` and the two digits after it read as the byte they
/// are, where what comes of it is text. That [`joined`] writes it so is for the
/// whole name to tell: `a%20b`, which another program may write for `a b`, and
/// `a%2fb` beside `a%2Fb`, are no key's.
fn unjoined(written: &str) -> Option<String> {
    let mut pieces = written.split('%');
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
    use lunarlight_testkit::{every_text, key};

    use super::*;

    const ESCAPED: Names = Names::Escaped;
    const JOINED: Names = Names::Joined('/');

    #[test]
    fn a_key_is_written_as_every_store_with_flat_names_writes_one() {
        for (parts, written) in [(&["a"][..], "a~"), (&["a/b", "~"], "a_2fb~_7e~")] {
            assert_eq!(name(ESCAPED, &key(parts)).unwrap().unwrap(), written);
            assert_eq!(read(ESCAPED, written), Some(key(parts)));
        }
    }

    #[test]
    fn a_key_is_joined_and_read_back() {
        for (parts, written) in [
            (&["a"][..], "a"),
            (&["a", "B-2", "c"], "a/B-2/c"),
            (&["a/b", "%", "~_."], "a%2Fb/%25/~_."),
            (&["#;?^|", "\r"], "%23%3B%3F%5E%7C/%0D"),
            (&[".a", ".b", "."], "%2Ea/.b/."),
            (&["."], "%2E"),
            (&["%2F", "%25"], "%252F/%2525"),
            (&["\u{e9}\n"], "\u{e9}%0A"),
            (&["", ""], "/"),
        ] {
            assert_eq!(name(JOINED, &key(parts)).unwrap().unwrap(), written);
            assert_eq!(read(JOINED, written), Some(key(parts)));
        }
        let wide = Names::Joined('\u{e9}');
        let written = name(wide, &key(&["\u{e9}", "b"])).unwrap().unwrap();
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
                assert!(name(names, &key).unwrap().is_some(), "{names:?}");
            }
        }
    }

    /// The name alone says whether Fastly has such an item: of 1024 bytes and
    /// no more, of one and no fewer, and none that begins with a `.`.
    #[test]
    fn a_key_whose_name_fastly_has_no_item_of_has_none() {
        let long = |bytes: usize| vec!["k".repeat(bytes)];
        assert_eq!(name(ESCAPED, &long(1023)).unwrap().unwrap().len(), 1024);
        assert_eq!(name(ESCAPED, &long(1024)).unwrap(), None);
        assert!(name(JOINED, &long(1024)).unwrap().is_some());
        assert_eq!(name(JOINED, &long(1025)).unwrap(), None);
        assert_eq!(name(JOINED, &key(&[""])).unwrap(), None);
        let dotted = Names::Joined('.');
        assert_eq!(name(dotted, &key(&["", "a"])).unwrap(), None);
        assert_eq!(name(dotted, &key(&["a", ""])).unwrap().unwrap(), "a.");
        assert_eq!(name(dotted, &key(&[".a"])).unwrap().unwrap(), "%2Ea");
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
            "%", "a/%2", "%zz", "%ff", "%\u{e9}1", "a%20b", "a%2fb", "%2f", "%41", "a;b", "a\nb",
            ".a", "a/%2Eb",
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
            (JOINED, &[".", "%", "2", "E", "3", "B", ";", "/"]),
            (
                Names::Joined('\u{e9}'),
                &["\u{e9}", "%", "C", "3", "A", "9", "a"],
            ),
            (ESCAPED, &["a", "A", "~", "_", "2", "f", "F", "4", "1"]),
        ] {
            for written in every_text(characters, 4) {
                let Some(key) = read(names, &written) else {
                    continue;
                };
                // An empty name is the one empty part's, and no item's.
                let again = name(names, &key).unwrap();
                let named = (!written.is_empty()).then_some(written);
                assert_eq!(again, named, "{names:?}");
            }
        }
    }
}
