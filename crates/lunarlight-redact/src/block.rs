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

/// Where a key begins or ends, in a line that is not read. Nothing two of them
/// could share is in it, so the last one is the same wherever a line is cut. The
/// label is spelled as words: PCRE's compiler misreads `[A-Z0-9 ]{0,32}` here.
const EDGE: &str = r"-----(BEGIN|END) (?:[A-Z0-9]{1,16} ){0,2}PRIVATE KEY";

/// The most bytes an edge has, so the fewest that must be kept of a line for an
/// edge that is still arriving.
pub(crate) const LONGEST_EDGE: usize = "-----BEGIN PRIVATE KEY".len() + 2 * 17;

/// What only a full line of a key's body is as long as.
const FULL: usize = 40;

static LINES: LazyLock<Result<Lines, RuleError>> = LazyLock::new(|| {
    Ok(Lines {
        end: compiled(NAME, END)?,
        header: compiled(NAME, HEADER)?,
        body: compiled(NAME, BODY)?,
        edge: compiled(NAME, EDGE)?,
    })
});

/// What a line within a key is recognised by.
#[derive(Debug, Clone)]
pub(crate) struct Lines {
    end: Regex,
    header: Regex,
    body: Regex,
    edge: Regex,
}

/// A private key that has begun and not ended: how many words stand before each
/// of its lines. Nothing where it began in a line that was not read, until a
/// line of it tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Open(pub(crate) Option<usize>);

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

    /// The key that `found` opened in `line`, if the line did not close it.
    ///
    /// A log puts the same words before every line it writes, and that is how
    /// the next line of the key is known for one.
    pub(crate) fn opened(&self, line: &[u8], found: &std::ops::Range<usize>) -> Option<Open> {
        let key = line.get(found.clone()).unwrap_or_default();
        (found.end == line.len() && !self.end.is_match(key))
            .then(|| Open(Some(count(line.get(..found.start).unwrap_or_default()))))
    }

    /// The key that is open after `text`, the end of a line that is too long to
    /// be read, where `open` was before it.
    ///
    /// All that can be asked of such a line is whether a key began in it last or
    /// ended in it last. Asking again of what is kept of it answers the same.
    pub(crate) fn passed(&self, text: &[u8], open: Option<Open>) -> Option<Open> {
        match self.edge.captures_iter(text).last() {
            Some(edge) => edge
                .get(1)
                .is_some_and(|edge| edge.as_bytes() == b"BEGIN")
                .then_some(Open(None)),
            None => open,
        }
    }

    /// How many words a log puts before `line`, where the line is one that can
    /// only be of a key.
    fn before(&self, line: &[u8]) -> Option<usize> {
        if let Some(header) = self.header.find(line) {
            return Some(count(line.get(..header.start()).unwrap_or_default()));
        }
        let last = words(line).last()?;
        (last.len() >= FULL && self.body.is_match(last)).then(|| count(line) - 1)
    }

    /// What `line` is to the key that is `open`.
    pub(crate) fn read(&self, line: &[u8], open: &mut Open) -> Line {
        if let Some(end) = self.end.find(line) {
            return Line::Last(end.end());
        }
        open.0 = open.0.or_else(|| self.before(line));
        let before = open.0.unwrap_or_default();
        let count = count(line);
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

fn count(line: &[u8]) -> usize {
    words(line).count()
}

fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|byte| matches!(byte, b' ' | b'\t'))
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests;
