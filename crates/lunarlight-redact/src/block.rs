//! A private key written over several lines.
//!
//! It is the one credential a pattern over a line cannot hold, and the one
//! that must not be left half removed. What is remembered from one line to the
//! next is a single number, so a stream forgets each line of a key as it goes,
//! however long the key is and whether or not its end ever comes.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::shape::compiled;

/// The name of the shape.
pub(crate) const NAME: &str = "private_key";

/// Where a key begins or ends. Nothing two of them could share is in it, so the
/// last one is the same wherever a line is cut. A certificate and a public key
/// open otherwise.
///
/// The label is spelled as words: PCRE's compiler misreads `[A-Z0-9 ]{0,32}` here.
pub(crate) const PATTERN: &str = r"-----(BEGIN|END) (?:[A-Z0-9]{1,16} ){0,2}PRIVATE KEY";

/// The most bytes an edge has, so the fewest that must be kept of a line for an
/// edge that is still arriving.
pub(crate) const LONGEST_EDGE: usize = "-----BEGIN PRIVATE KEY".len() + 2 * 17;

/// How far a key goes on in a line that it does not end in, as in a JSON string
/// with its breaks written `\n`: as long as it reads as a key.
const WITHIN: &str = r"^(?:\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,}|(?:Proc-Type|DEK-Info|Version|Comment): [^\\]*)*[ \t]*";

/// The lines of a key that are not its body.
const HEADER: &str = r"(?:^|[ \t])(?:Proc-Type|DEK-Info|Version|Comment): ";

/// A word of a key's body, which may be the end of a string in source code.
const BODY: &str = r#"^["']?[A-Za-z0-9+/=]+(?:\\+[nr])*["']?[,;\\]*$"#;

/// What only a full line of a key's body is as long as.
const FULL: usize = 40;

static LINES: LazyLock<Result<Lines, RuleError>> = LazyLock::new(|| {
    Ok(Lines {
        within: compiled(NAME, WITHIN)?,
        header: compiled(NAME, HEADER)?,
        body: compiled(NAME, BODY)?,
        edge: compiled(NAME, PATTERN)?,
    })
});

/// What a line within a key is recognised by.
#[derive(Debug, Clone)]
pub(crate) struct Lines {
    within: Regex,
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

    /// Where `line` has a private key that begins in it, and the last of them
    /// where the line did not end it.
    ///
    /// The edges are found first and once. Looked for from each beginning, the end
    /// of a key that has none would be looked for to the end of the line by every
    /// one of them.
    pub(crate) fn found(&self, line: &[u8]) -> (Vec<Range<usize>>, Option<Open>) {
        let edges = self.edges(line);
        let last_end = edges.iter().rposition(|edge| !edge.begins);
        let mut found = Vec::new();
        let mut open = None;
        let mut edges = edges.into_iter().enumerate().peekable();
        while let Some((at, Edge { range, begins })) = edges.next() {
            if !begins {
                continue;
            }
            let ended = if last_end.is_some_and(|end| at < end) {
                edges.find(|(_, edge)| !edge.begins)
            } else {
                None
            };
            let end = if let Some((_, end)) = ended {
                end.range.end
            } else {
                let next = edges
                    .peek()
                    .map_or(line.len(), |(_, edge)| edge.range.start);
                let rest = line.get(range.end..next).unwrap_or_default();
                let end = range.end + self.within.find(rest).map_or(0, |found| found.end());
                let before = line.get(..range.start).unwrap_or_default();
                open = (end == line.len()).then(|| Open(Some(count(before))));
                end
            };
            found.push(range.start..end);
        }
        (found, open)
    }

    /// Where keys begin and end in `text`, with the dashes after each.
    fn edges(&self, text: &[u8]) -> Vec<Edge> {
        self.edge
            .captures_iter(text)
            .filter_map(|edge| {
                let range = edge.get(0)?.range();
                let rest = text.get(range.end..)?;
                let rest = rest.strip_prefix(b" BLOCK").unwrap_or(rest);
                let rest = rest.strip_prefix(b"-----").unwrap_or(rest);
                Some(Edge {
                    range: range.start..text.len() - rest.len(),
                    begins: edge.get(1)?.as_bytes() == b"BEGIN",
                })
            })
            .collect()
    }

    /// The key that is open after `text`, the end of a line that is too long to
    /// be read, where `open` was before it.
    ///
    /// All that can be asked of such a line is whether a key began in it last or
    /// ended in it last. Asking again of what is kept of it answers the same.
    pub(crate) fn passed(&self, text: &[u8], open: Option<Open>) -> Option<Open> {
        match self.edges(text).last() {
            Some(edge) => edge.begins.then_some(Open(None)),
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
        if let Some(end) = self.edges(line).into_iter().find(|edge| !edge.begins) {
            return Line::Last(end.range.end);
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

/// Where a key begins or ends.
struct Edge {
    range: Range<usize>,
    begins: bool,
}

#[cfg(test)]
mod tests;
