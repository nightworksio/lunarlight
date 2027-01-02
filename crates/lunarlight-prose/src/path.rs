//! A path of a file system.

use lunarlight_unicode::is_alphanumeric;

/// The marks a segment of a path takes beside letters and digits.
///
/// The list is short on purpose. White space is left out, so that a
/// sentence with a slash in it is no path, and so is every character a
/// regular expression is written with but the dot, so that `/a+b/i` is
/// read as one.
pub(crate) const PATH_MARKS: &str = "-_.~@%,=";

/// The most characters of an extension. A relative path is told from
/// `and/or` by its last segment having one.
pub(crate) const MOST_EXTENSION: usize = 12;

/// Whether `text` is a path: `/a/b`, `./x`, `../x`, `~/x`, `C:\x`,
/// `\\server\share`, or a relative one whose last segment has an
/// extension, `a/b.ext`.
///
/// A path that starts with a drive, two backslashes or a dot and a
/// backslash is Windows's, and its segments are parted by either slash.
/// Every other is parted by `/` alone.
pub(crate) fn is_path(text: &str) -> bool {
    let mut front = text.bytes();
    let drive = front
        .next()
        .is_some_and(|letter| letter.is_ascii_alphabetic())
        && front.next() == Some(b':')
        && front
            .next()
            .is_some_and(|slash| slash == b'\\' || slash == b'/');
    if drive {
        return has_segments(text.get(3..).unwrap_or_default(), true);
    }
    if let Some(rest) = text.strip_prefix("\\\\") {
        return !rest.is_empty() && has_segments(rest, true);
    }
    if let Some(rest) = text.strip_prefix('/') {
        return !rest.is_empty() && has_segments(rest, false);
    }
    // `~`, `.` and `..` are segments like any other, so the whole text is
    // read, and what follows them says which slashes part it.
    for start in ["~", ".", ".."] {
        let after = text.strip_prefix(start).unwrap_or_default();
        if after.starts_with('/') {
            return has_segments(text, false);
        }
        if after.starts_with('\\') {
            return has_segments(text, true);
        }
    }
    is_relative(text)
}

/// Whether `character` is one a segment is written with.
fn is_named(character: char) -> bool {
    is_alphanumeric(character) || PATH_MARKS.contains(character)
}

/// Whether `rest` is segments with one slash between each two, a
/// backslash counting as one where `windows` says so. The last may be
/// empty, as the path of a directory ends in a slash, and no other.
fn has_segments(rest: &str, windows: bool) -> bool {
    let mut segments = rest
        .split(|character| character == '/' || (windows && character == '\\'))
        .peekable();
    while let Some(segment) = segments.next() {
        let last = segments.peek().is_none();
        if !(segment.chars().all(is_named) && (last || !segment.is_empty())) {
            return false;
        }
    }
    true
}

/// Whether `text` is a relative path whose last segment has an extension:
/// a letter, then letters and digits, [`MOST_EXTENSION`] at most.
///
/// The extension is what follows the last dot of the text. It holds no
/// slash, so that dot is in the last segment; and a text without a dot is
/// all extension, which the slash a path holds keeps it from being.
fn is_relative(text: &str) -> bool {
    let extension = text
        .rsplit_once('.')
        .map_or(text, |(_, extension)| extension);
    let lettered = extension
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    text.contains('/')
        && lettered
        && extension.len() <= MOST_EXTENSION
        && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && has_segments(text, false)
}
