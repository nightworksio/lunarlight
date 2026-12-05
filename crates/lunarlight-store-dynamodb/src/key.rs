//! Keys as a table holds them.
//!
//! The first part of a key is the partition of its item, and the rest is its sort
//! key. So what is under one first part is found together, and only a list of the
//! whole store reads the whole table.

use lunarlight_store::StoreError;

/// The partition and the sort key of the item at `key`.
///
/// Each part is closed by a `/`, and one within a part is written another way. So no
/// two keys are one item, the text is never empty, and a sort key starts with that
/// of each key it is under.
pub(crate) fn written(key: &[String]) -> Result<(String, String), StoreError> {
    let (first, rest) = key
        .split_first()
        .ok_or_else(|| StoreError::refused("a key has at least one part"))?;
    let rest = rest.iter().map(|part| closed(part));
    Ok((closed(first), format!("/{}", rest.collect::<String>())))
}

fn closed(part: &str) -> String {
    format!("{}/", part.replace('~', "~0").replace('/', "~1"))
}

/// The key of the item with the partition `first` and the sort key `rest`, where
/// it is one of ours.
pub(crate) fn read(first: &str, rest: &str) -> Option<Vec<String>> {
    let all = format!("{first}{}", rest.strip_prefix('/')?);
    let parts = all.strip_suffix('/')?.split('/');
    let parts = parts.map(|part| part.replace("~1", "/").replace("~0", "~"));
    Some(parts.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|&part| part.to_owned()).collect()
    }

    #[test]
    fn a_key_is_written_and_read_back() {
        for (parts, first, rest) in [
            (&["a"][..], "a/", "/"),
            (&["a", "b", "c"], "a/", "/b/c/"),
            (&["a/b", "~1", "~"], "a~1b/", "/~01/~0/"),
            (&["", ""], "/", "//"),
        ] {
            let written = written(&key(parts)).unwrap();
            assert_eq!(written, (first.to_owned(), rest.to_owned()));
            assert_eq!(read(first, rest), Some(key(parts)));
        }
        assert!(written(&[]).is_err());
    }

    #[test]
    fn an_item_of_another_is_no_key() {
        assert_eq!(read("a/", "b/"), None);
        assert_eq!(read("a", "/b"), None);
    }
}
