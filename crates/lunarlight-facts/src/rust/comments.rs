//! The comments of Rust, which the parser lets go of before anything else
//! sees the code. They are found by a walk over the source that steps over
//! what may hold a `//` or a `/*` without opening a comment: strings, raw
//! strings and characters.

use std::ops::Range;

use crate::CommentKind;

/// A comment: where it is, what it is, and the marks around its text.
pub(super) struct Found {
    pub(super) bytes: Range<usize>,
    pub(super) kind: CommentKind,
    pub(super) marks: (&'static str, &'static str),
}

/// The comments of `source`, in order. A block that is never closed runs to
/// the end, as Rust's own reader reads one before it says that it is wrong.
pub(super) fn comments(source: &str) -> Vec<Found> {
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let next = bytes.get(at.saturating_add(1)).copied();
        let end = match (byte, next) {
            (b'/', Some(b'/')) => {
                let end = source
                    .get(at..)
                    .and_then(|rest| rest.find('\n'))
                    .map_or(source.len(), |line| at.saturating_add(line));
                found.push(line(source, at..end));
                end
            }
            (b'/', Some(b'*')) => {
                let end = block_end(bytes, at);
                found.push(block(source, at..end));
                end
            }
            (b'"', _) => string_end(bytes, at.saturating_add(1)),
            (b'\'', _) => character_end(bytes, at),
            // Any other byte is of a word, or of none: the word at it then
            // ends where it starts.
            _ => word_end(bytes, at),
        };
        // The walk steps past `at` whatever an arm answers, so it ends.
        at = end.max(at.saturating_add(1));
    }
    found
}

/// The line comment at `bytes`.
fn line(source: &str, bytes: Range<usize>) -> Found {
    let whole = source.get(bytes.clone()).unwrap_or_default();
    let (kind, open) = if whole.starts_with("///") && !whole.starts_with("////") {
        (CommentKind::Doc, "///")
    } else if whole.starts_with("//!") {
        (CommentKind::Doc, "//!")
    } else {
        (CommentKind::Line, "//")
    };
    Found {
        bytes,
        kind,
        marks: (open, ""),
    }
}

/// The block comment at `bytes`.
fn block(source: &str, bytes: Range<usize>) -> Found {
    let whole = source.get(bytes.clone()).unwrap_or_default();
    let (kind, open) = if whole.starts_with("/**") && !whole.starts_with("/***") && whole != "/**/"
    {
        (CommentKind::Doc, "/**")
    } else if whole.starts_with("/*!") {
        (CommentKind::Doc, "/*!")
    } else {
        (CommentKind::Block, "/*")
    };
    Found {
        bytes,
        kind,
        marks: (open, "*/"),
    }
}

/// The byte after the block comment that opens at `at`. Blocks nest.
fn block_end(bytes: &[u8], at: usize) -> usize {
    let mut depth = 0_usize;
    let mut at = at;
    while let Some(&byte) = bytes.get(at) {
        let next = bytes.get(at.saturating_add(1)).copied();
        match (byte, next) {
            (b'/', Some(b'*')) => {
                depth = depth.saturating_add(1);
                at = at.saturating_add(2);
            }
            (b'*', Some(b'/')) => {
                depth = depth.saturating_sub(1);
                at = at.saturating_add(2);
                if depth == 0 {
                    return at;
                }
            }
            _ => at = at.saturating_add(1),
        }
    }
    bytes.len()
}

/// The byte after the string whose text starts at `at`.
fn string_end(bytes: &[u8], mut at: usize) -> usize {
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at = at.saturating_add(2),
            b'"' => return at.saturating_add(1),
            _ => at = at.saturating_add(1),
        }
    }
    bytes.len()
}

/// The byte after the raw string whose `#`s start at `at`, or `at` where no
/// string opens there.
fn raw_end(bytes: &[u8], at: usize) -> usize {
    let hashes = bytes
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|&&byte| byte == b'#')
        .count();
    let open = at.saturating_add(hashes);
    if bytes.get(open) != Some(&b'"') {
        return at;
    }
    let mut at = open.saturating_add(1);
    while let Some(&byte) = bytes.get(at) {
        at = at.saturating_add(1);
        // The `#`s are counted after a `"` alone: counted after every byte,
        // a string of many `#`s in a raw string of as many would take their
        // square.
        if byte != b'"' {
            continue;
        }
        let closed = bytes
            .get(at..at.saturating_add(hashes))
            .is_some_and(|after| after.iter().all(|&byte| byte == b'#'));
        if closed {
            return at.saturating_add(hashes);
        }
    }
    bytes.len()
}

/// The byte after the character at `at`, or after its `'` where it is a
/// lifetime or a label: `'a` is one, `'a'` a character.
fn character_end(bytes: &[u8], at: usize) -> usize {
    let start = at.saturating_add(1);
    if bytes.get(start) == Some(&b'\\') {
        let mut at = start.saturating_add(2);
        while let Some(&byte) = bytes.get(at) {
            at = at.saturating_add(1);
            if byte == b'\'' {
                return at;
            }
        }
        return bytes.len();
    }
    // A character is one, of up to four bytes, and then a `'`.
    let width = bytes.get(start).map_or(1, |&first| match first {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    });
    let close = start.saturating_add(width);
    if bytes.get(close) == Some(&b'\'') {
        close.saturating_add(1)
    } else {
        start
    }
}

/// Whether `byte` is of a word: a letter, a digit, `_`, or a byte of a
/// character past ASCII, which a name may hold. A word opens at any of
/// them, as the suffix of a number is of its word too, and so does not
/// open a raw string: `1r"…"` is a number and a string.
const fn in_word(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric() || byte >= 0x80
}

/// The byte after the word at `at`, and after the raw string it opens where
/// it is a raw string's prefix: `r#"…"#`, `br"…"`. It is `at` where the byte
/// there is of no word. A word whole, so that an `r` at its end opens
/// nothing. The quote after any other word, as after
/// the `b` of `b"…"` and `b'…'`, is the walk's to read.
fn word_end(bytes: &[u8], at: usize) -> usize {
    let length = bytes
        .get(at..)
        .unwrap_or_default()
        .iter()
        .take_while(|&&byte| in_word(byte))
        .count();
    let end = at.saturating_add(length);
    let word = bytes.get(at..end).unwrap_or_default();
    match (word, bytes.get(end)) {
        (b"r" | b"br" | b"cr", Some(b'"' | b'#')) => raw_end(bytes, end),
        _ => end,
    }
}

#[cfg(test)]
mod tests;
