//! Keys as the paths of a branch hold them.
//!
//! Each part of a key is a directory, and its value is the file [`VALUE`] in
//! the directory of its last part. A key and a longer one under it are then a
//! file and a directory beside it, never one path that would have to be both,
//! and what is under a prefix is the tree of the prefix's directory.

use std::fmt::Write as _;

use lunarlight_store::StoreError;

/// The name of the file a key's value is kept in, in the key's directory. No
/// directory of a part has it, as each of theirs starts with `_`.
pub(crate) const VALUE: &str = "value";

/// What the name of a write stamp's mark starts with, in a key's directory
/// on GitLab, before the stamp: no directory of a part has it, as each of
/// theirs starts with `_`, and it is not [`VALUE`].
const MARK: &str = "stamp-";

/// The most bytes of one name in a path: as long a name as the file systems a
/// branch is checked out to take.
const MOST_NAME: usize = 255;

/// Whether `byte` is written in a part's name as it is: a lower-case letter, a
/// digit, `-` or `_`.
///
/// Every other byte is escaped, so no name differs from another by its case
/// alone, as a file system that ignores case would take them for one, and no
/// name ends with a `.` or a space, which Windows takes off.
const fn kept(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
}

/// The name of the directory of `part`: `_`, then the part, every byte but
/// those [`kept`] says written as `%` and two upper-case hexadecimal digits.
///
/// The `_` makes no name empty, `.`, `..` or [`VALUE`].
///
/// # Errors
///
/// Where the name is longer than [`MOST_NAME`].
fn named(part: &str) -> Result<String, StoreError> {
    let mut name = String::from("_");
    for byte in part.bytes() {
        if kept(byte) {
            name.push(char::from(byte));
        } else {
            // Writing to a `String` does not fail.
            let _ = write!(name, "%{byte:02X}");
        }
    }
    if name.len() > MOST_NAME {
        return Err(StoreError::refused(format_args!(
            "a part of the key is written in more than the {MOST_NAME} bytes a file's name takes"
        )));
    }
    Ok(name)
}

/// The part whose directory is `name`, where [`named`] writes it so: a name
/// written any other way is no directory of this store's, so each key is at
/// one path alone.
fn part(name: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.strip_prefix('_')?.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let high = char::from(rest.next()?).to_digit(16)?;
        let low = char::from(rest.next()?).to_digit(16)?;
        bytes.push(u8::try_from(high.checked_mul(16)?.checked_add(low)?).ok()?);
    }
    let part = String::from_utf8(bytes).ok()?;
    (named(&part).ok()?.as_str() == name).then_some(part)
}

/// The directory of the parts of `key` below `root`, the root itself where
/// it has none: empty where the store is at the root of its branch.
///
/// # Errors
///
/// Where a part's name is longer than a file's name may be.
pub(crate) fn directory(root: &str, key: &[String]) -> Result<String, StoreError> {
    let mut directory = root.to_owned();
    for part in key {
        if !directory.is_empty() {
            directory.push('/');
        }
        directory.push_str(&named(part)?);
    }
    Ok(directory)
}

/// The path of the file the value of `key` is kept in, below `root`.
///
/// # Errors
///
/// Where `key` has no part, or a part's name is longer than a file's name
/// may be.
pub(crate) fn path(root: &str, key: &[String]) -> Result<String, StoreError> {
    if key.is_empty() {
        return Err(StoreError::refused("a key has at least one part"));
    }
    Ok(format!("{}/{VALUE}", directory(root, key)?))
}

/// The path of the mark of `stamp` beside the file at `path`, a value's,
/// which a write on GitLab deletes and makes in the same commit as the
/// value: GitLab refuses to delete a file that is not there in the commit
/// it makes, so a write of a mark another write took away is refused.
pub(crate) fn mark(path: &str, stamp: &str) -> String {
    let directory = path.strip_suffix(VALUE).unwrap_or(path);
    format!("{directory}{MARK}{stamp}")
}

/// Whether a file at `path` is at one the store kept below `root` takes for
/// its own: `root` itself or a directory it is below, which the store keeps
/// as directories, or below `root` in the directory of a part, whose name
/// starts with `_`. A file another writes there is one the store reads as
/// a key's, or keeps it from writing; one anywhere else it passes over.
pub(crate) fn taken(root: &str, path: &str) -> bool {
    if root.is_empty() {
        return path.starts_with('_');
    }
    let above = root
        .strip_prefix(path)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let below = path
        .strip_prefix(root)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|below| below.starts_with('_'));
    above || below
}

/// The key whose value is kept in the file at `path`, where the file is one
/// this store keeps below `root`.
pub(crate) fn key_of(root: &str, path: &str) -> Option<Vec<String>> {
    let below = match root {
        "" => path,
        root => path.strip_prefix(root)?.strip_prefix('/')?,
    };
    let mut names: Vec<&str> = below.split('/').collect();
    if names.pop()? != VALUE || names.is_empty() {
        return None;
    }
    names.into_iter().map(part).collect()
}

#[cfg(test)]
mod tests;
