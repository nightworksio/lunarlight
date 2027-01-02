//! Keys as the paths of a branch hold them.
//!
//! Each part of a key is a directory, or one in another where its name is
//! longer than a file system takes, and its value is the file [`VALUE`] in
//! the directory of its last part. A key and a longer one under it are then a
//! file and a directory beside it, never one path that would have to be both,
//! and what is under a prefix is the tree of the prefix's directory.

use lunarlight_forge::MOST_FILE_PATH;
use lunarlight_store::StoreError;

use crate::stored::STAMP;

/// The name of the file a key's value is kept in, in the key's directory. No
/// directory of a part has it, as each of theirs starts with `_`.
pub(crate) const VALUE: &str = "value";

/// What the name of a write stamp's mark starts with, in a key's directory
/// on GitLab, before the stamp: no directory of a part has it, as each of
/// theirs starts with `_`, and it is not [`VALUE`].
const MARK: &str = "stamp-";

/// What the name of a directory starts with that goes on with the part of
/// the directory it is in: no directory of a part has it, as each of theirs
/// starts with `_`, and it is neither [`VALUE`] nor a mark.
const MORE: char = '-';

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

/// The directory of `part`: `_`, then the part, every byte but those
/// [`kept`] says written as `%` and two upper-case hexadecimal digits.
///
/// The `_` makes no name empty, `.`, `..` or [`VALUE`]. A part written in
/// more than [`MOST_NAME`] bytes goes on in a directory below, whose name
/// starts with [`MORE`], and in one below that, each name as long as it may
/// be with no escaped byte in two: so a part has one path, and one that
/// fits a name is that name alone.
fn named(part: &str) -> String {
    let mut written = String::from("_");
    let mut name = written.len();
    for byte in part.bytes() {
        let piece = if kept(byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        };
        if name.saturating_add(piece.len()) > MOST_NAME {
            written.push('/');
            written.push(MORE);
            name = MORE.len_utf8();
        }
        name = name.saturating_add(piece.len());
        written.push_str(&piece);
    }
    written
}

/// Whether a directory of the name `name` may hold another its part goes on
/// in: where a piece of [`named`]'s, which is at most the three bytes of an
/// escaped one, may not have fitted it.
pub(crate) fn goes_on(name: &str) -> bool {
    name.len().saturating_add(3) > MOST_NAME
}

/// The directory `name`, in that of the part begun as `written`, or in a
/// prefix's where none is begun, as the part's own: nothing where it is
/// none of this store's, or of another part.
pub(crate) fn within(written: &str, name: &str) -> Option<String> {
    if written.is_empty() {
        name.starts_with('_').then(|| name.to_owned())
    } else {
        name.starts_with(MORE).then(|| format!("{written}/{name}"))
    }
}

/// The part whose directory is `written`, where [`named`] writes it so: a
/// directory written any other way is none of this store's, so each key is
/// at one path alone.
pub(crate) fn part(written: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(written.len());
    let joined = written.strip_prefix('_')?.replace("/-", "");
    let mut rest = joined.bytes();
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
    (named(&part) == written).then_some(part)
}

/// The directory of the parts of `key` below `root`, the root itself where
/// it has none: empty where the store is at the root of its branch.
pub(crate) fn directory(root: &str, key: &[String]) -> String {
    let mut directory = root.to_owned();
    for part in key {
        if !directory.is_empty() {
            directory.push('/');
        }
        directory.push_str(&named(part));
    }
    directory
}

/// The path of the file the value of `key` is kept in, below `root`.
///
/// # Errors
///
/// Where `key` has no part, or its path, or that of a mark beside it, which
/// is longer, is more than the [`MOST_FILE_PATH`] bytes a forge is asked
/// for: on every forge, so a key one of them holds is one they all do.
pub(crate) fn path(root: &str, key: &[String]) -> Result<String, StoreError> {
    if key.is_empty() {
        return Err(StoreError::partless());
    }
    named_within(root, key).ok_or_else(|| {
        StoreError::refused(format_args!(
            "the key is written in more than the {MOST_FILE_PATH} bytes a file's path takes"
        ))
    })
}

/// The path of the file the value of `key` is kept in, below `root`, or
/// nothing where a forge is asked for none so long, and so keeps none.
///
/// # Errors
///
/// Where `key` has no part.
pub(crate) fn path_kept(root: &str, key: &[String]) -> Result<Option<String>, StoreError> {
    if key.is_empty() {
        return Err(StoreError::partless());
    }
    Ok(named_within(root, key))
}

/// The path of the value of `key`, where it and its mark's are no longer than
/// a file's path is.
fn named_within(root: &str, key: &[String]) -> Option<String> {
    let path = format!("{}/{VALUE}", directory(root, key));
    let longest = mark(&path, &"0".repeat(STAMP)).len();
    (longest <= MOST_FILE_PATH).then_some(path)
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
    if names.pop()? != VALUE {
        return None;
    }
    // Each part's directories, as `named` writes them.
    let mut parts: Vec<String> = Vec::new();
    for name in names {
        if name.starts_with(MORE) {
            let part = parts.last_mut()?;
            part.push('/');
            part.push_str(name);
        } else {
            parts.push(name.to_owned());
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.iter().map(|written| part(written)).collect()
}

#[cfg(test)]
mod tests;
