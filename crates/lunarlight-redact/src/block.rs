//! A private key written over several lines.
//!
//! It is the one credential a pattern over a line cannot hold, and the one
//! that must not be left half removed. What is remembered from one line to the
//! next is a single number, so a stream forgets each line of a key as it goes,
//! however long the key is and whether or not its end ever comes.

use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::shape::compiled;

/// The name of the shape.
pub(crate) const NAME: &str = "private_key";

/// The key within one line: up to its end where that is on the same line, as
/// in a JSON string with its breaks written `\n`, and otherwise as far as the
/// line still reads as a key. A certificate and a public key open otherwise.
pub(crate) const PATTERN: &str = r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----(?:[^\n]*?-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|(?:\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,}|(?:Proc-Type|DEK-Info|Version|Comment): [^\\]*)*[ \t]*)";

/// What ends a key, with whatever is on its line before that.
const END: &str = r"^[^\n]*?-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----";

/// The lines of a key that are not its body.
const HEADER: &str = r"(?:^|[ \t])(?:Proc-Type|DEK-Info|Version|Comment): ";

/// A word of a key's body, which may be the end of a string in source code.
const BODY: &str = r#"^["']?[A-Za-z0-9+/=]+(?:\\+[nr])*["']?[,;\\]*$"#;

static LINES: LazyLock<Result<Lines, RuleError>> = LazyLock::new(|| {
    Ok(Lines {
        end: compiled(NAME, END)?,
        header: compiled(NAME, HEADER)?,
        body: compiled(NAME, BODY)?,
    })
});

/// What a line within a key is recognised by.
#[derive(Debug, Clone)]
pub(crate) struct Lines {
    end: Regex,
    header: Regex,
    body: Regex,
}

/// What a line is to the key that was open when it began.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// Within the key.
    Within,
    /// The last of it, which ends here.
    Last(usize),
    /// Not of it: the key was cut short.
    Outside,
}

impl Lines {
    pub(crate) fn new() -> Result<Self, RuleError> {
        LINES.clone()
    }

    /// How many words stand before a key that `found` opened in `line` and the
    /// line did not close, if it did not.
    ///
    /// A log puts the same words before every line it writes, and that is how
    /// the next line of the key is known for one.
    pub(crate) fn opened(&self, line: &[u8], found: &std::ops::Range<usize>) -> Option<usize> {
        let key = line.get(found.clone()).unwrap_or_default();
        (found.end == line.len() && !self.end.is_match(key))
            .then(|| words(line.get(..found.start).unwrap_or_default()).count())
    }

    /// What `line` is to an open key that had `before` words before it.
    pub(crate) fn read(&self, line: &[u8], before: usize) -> Line {
        if let Some(end) = self.end.find(line) {
            return Line::Last(end.end());
        }
        let count = words(line).count();
        // An encrypted key has an empty line in it, which a log writes as the
        // words before every line and nothing after them.
        let empty = count == 0 || (count == before && before > 1);
        let body = (count == 1 || count == before + 1)
            && words(line)
                .last()
                .is_some_and(|word| self.body.is_match(word));
        if empty || body || self.header.is_match(line) {
            Line::Within
        } else {
            Line::Outside
        }
    }
}

fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|byte| matches!(byte, b' ' | b'\t'))
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests;
