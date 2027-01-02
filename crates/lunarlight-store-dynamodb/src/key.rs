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

/// The most bytes of a partition key.
const MOST_PARTITION: usize = 2048;

/// The most bytes of a sort key.
const MOST_SORT: usize = 1024;

/// Whether a table has an item at `key`, or items under it: where its partition
/// and its sort key are no longer than DynamoDB takes. A key a store writes
/// always is one; a longer one holds nothing, and DynamoDB refuses to be asked
/// of it.
pub(crate) fn named(key: &[String]) -> bool {
    written(key).is_ok_and(|(first, rest)| first.len() <= MOST_PARTITION && rest.len() <= MOST_SORT)
}

fn closed(part: &str) -> String {
    format!("{}/", part.replace('~', "~0").replace('/', "~1"))
}

/// The key of the item with the partition `first` and the sort key `rest`, where
/// it is one of ours.
///
/// An item is a key's only where writing that key gives its partition and sort
/// key back. An item another program named otherwise, such as `a~2/` for the
/// `a~02/` of `["a~2"]`, or the partition `a/b/` for the `a/` and `/b/` of
/// `["a", "b"]`, is no key, and is refused as an item not this store's: listed,
/// it would be under a key whose item is another.
pub(crate) fn read(first: &str, rest: &str) -> Option<Vec<String>> {
    let all = format!("{first}{}", rest.strip_prefix('/')?);
    let parts = all.strip_suffix('/')?.split('/');
    let parts = parts.map(|part| part.replace("~1", "/").replace("~0", "~"));
    let key: Vec<String> = parts.collect();
    let (partition, sort) = written(&key).ok()?;
    (partition == first && sort == rest).then_some(key)
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::key;

    use super::*;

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

    #[test]
    fn an_item_named_otherwise_than_its_key_is_written_is_no_key() {
        // `~2` is no escape: the key it reads as is written `a~02/`.
        assert_eq!(read("a~2/", "/"), None);
        assert_eq!(read("a/", "/b~2/"), None);
        // A partition of two parts is the item of no key, which writes its
        // second part into the sort key.
        assert_eq!(read("a/b/", "/"), None);
        // Each read back as itself where it is written as its key writes it.
        assert_eq!(read("a~02/", "/"), Some(key(&["a~2"])));
        assert_eq!(read("a/", "/b~02/"), Some(key(&["a", "b~2"])));
    }
}
