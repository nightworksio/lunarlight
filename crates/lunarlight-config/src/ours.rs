//! A file that is wholly the caller's, marked so on its first line with the
//! digest of the rest.
//!
//! A program that writes a whole file another program reads, such as that
//! program's configuration, may rewrite it only while nobody else has
//! changed it: a person who edits it has made it theirs. So the first line
//! the program writes carries the SHA-256 of every byte after it, and a
//! file whose digest still holds is one the program wrote and nobody has
//! changed since.
//!
//! The digest is computed one way in every language. The marked line is
//! the file's first line, up to and not including the first `\n`; a `\r`
//! before that `\n` is part of the line end, so the line reads the same
//! whichever end it has. The digest is SHA-256 of every byte after that
//! `\n`, as they are, line ends included, and it is written as 64
//! lower-case hexadecimal digits straight after the caller's prefix, with
//! nothing after them on the line.

use std::fmt;
use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

use crate::lined::{breaks, line_end};
use crate::{Error, Kind};

/// The first line of a file the caller writes whole, which starts with its
/// prefix, such as `# app wrote this; sha256 `, and ends with the digest of
/// the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    prefix: String,
}

/// Whose a file is, as its first line says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Standing<'t> {
    /// The caller wrote it and nobody has changed it since: this is the
    /// rest of it, under the marked line.
    Ours(&'t str),
    /// Its first line starts as the caller's does, and the rest is not
    /// what that line's digest says: somebody changed the file, or the
    /// line, since the caller wrote it.
    Changed,
    /// Its first line is not the caller's: the file is somebody else's, or
    /// one the caller never wrote.
    Unmarked,
}

impl fmt::Debug for Standing<'_> {
    /// Which it is, and for a file that is the caller's how long the rest
    /// is, and not what it says: a configuration holds credentials.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ours(rest) => f.debug_struct("Ours").field("bytes", &rest.len()).finish(),
            Self::Changed => f.write_str("Changed"),
            Self::Unmarked => f.write_str("Unmarked"),
        }
    }
}

impl Marker {
    /// The marker whose line starts with `prefix`.
    ///
    /// # Errors
    ///
    /// [`Kind::Marks`] where it says nothing or holds a line end.
    pub fn new(prefix: &str) -> Result<Self, Error> {
        if prefix.trim().is_empty() || breaks(prefix) {
            return Err(Error::asked(Kind::Marks));
        }
        Ok(Self {
            prefix: prefix.to_owned(),
        })
    }

    /// `rest` with the marked line before it, ended with the line end of
    /// the first line of `rest`, or `\n` where it has none.
    #[must_use]
    pub fn mark(&self, rest: &str) -> String {
        format!("{}{}{}{rest}", self.prefix, digest(rest), line_end(rest))
    }

    /// Whose `text` is.
    #[must_use]
    pub fn check<'t>(&self, text: &'t str) -> Standing<'t> {
        let (first, rest, ended) = match text.split_once('\n') {
            Some((first, rest)) => (first, rest, true),
            None => (text, "", false),
        };
        let first = first.strip_suffix('\r').unwrap_or(first);
        let Some(written) = first.strip_prefix(&self.prefix) else {
            return Standing::Unmarked;
        };
        if ended && written == digest(rest) {
            Standing::Ours(rest)
        } else {
            Standing::Changed
        }
    }
}

/// The SHA-256 of `rest`, in lower-case hexadecimal.
fn digest(rest: &str) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(rest.as_bytes()) {
        // Writing to a `String` cannot fail, so the result says nothing.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker() -> Marker {
        Marker::new("# app wrote this; sha256 ").unwrap()
    }

    /// The SHA-256 of `a: 1\n`, as `sha256sum` writes it.
    const DIGEST: &str = "37b128c59f1f5097f73f82691cb519f1f568667faab5ced1b4ab979d36837eae";

    #[test]
    fn a_file_marked_is_its_rest_under_a_line_with_the_rest_s_digest() {
        let marked = marker().mark("a: 1\n");
        assert_eq!(marked, format!("# app wrote this; sha256 {DIGEST}\na: 1\n"));
        assert_eq!(marker().check(&marked), Standing::Ours("a: 1\n"));
        assert_eq!(digest("").len(), 64);
        assert_eq!(
            digest(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "the digest of nothing, as every SHA-256 writes it"
        );
    }

    #[test]
    fn a_marked_file_with_windows_line_ends_keeps_them_and_reads_as_ours() {
        let marked = marker().mark("a: 1\r\nb: 2\r\n");
        assert!(marked.contains(&format!("{}\r\na: 1", digest("a: 1\r\nb: 2\r\n"))));
        assert_eq!(marker().check(&marked), Standing::Ours("a: 1\r\nb: 2\r\n"));
        assert_eq!(marker().check(&marker().mark("")), Standing::Ours(""));
    }

    #[test]
    fn a_file_changed_since_it_was_marked_is_changed_and_one_never_marked_is_not_ours() {
        let marked = marker().mark("a: 1\n");
        assert_eq!(
            marker().check(&marked.replace("a: 1", "a: 2")),
            Standing::Changed
        );
        assert_eq!(
            marker().check(&format!("{marked}b: 2\n")),
            Standing::Changed
        );
        assert_eq!(marker().check(&marked.to_uppercase()), Standing::Unmarked);
        let upper = marked.replace(&digest("a: 1\n"), &digest("a: 1\n").to_uppercase());
        assert_eq!(
            marker().check(&upper),
            Standing::Changed,
            "the digest is lower case"
        );
        let line = marked.lines().next().unwrap_or_default();
        assert_eq!(
            marker().check(line),
            Standing::Changed,
            "a marked line with no line end marks nothing"
        );
        assert_eq!(marker().check("a: 1\n"), Standing::Unmarked);
        assert_eq!(marker().check(""), Standing::Unmarked);
    }

    #[test]
    fn a_prefix_that_says_nothing_or_breaks_its_line_is_refused() {
        for prefix in ["", "  ", "a\nb", "a\r"] {
            assert_eq!(
                Marker::new(prefix).map_err(|error| error.kind()),
                Err("marks"),
                "{prefix:?}"
            );
        }
    }

    #[test]
    fn nothing_shows_what_a_file_of_ours_holds() {
        assert_eq!(
            format!("{:?}", Standing::Ours("token: hunter2")),
            "Ours { bytes: 14 }"
        );
        assert_eq!(format!("{:?}", Standing::Changed), "Changed");
        assert_eq!(format!("{:?}", Standing::Unmarked), "Unmarked");
    }
}
