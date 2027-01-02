//! A private key written over several lines.
//!
//! It is the one credential a pattern over a line cannot hold, and the one
//! that must not be left half removed. What is remembered from one line to the
//! next is a single number, so a stream forgets each line of a key as it goes,
//! however long the key is and whether or not its end ever comes.
//!
//! A key begins at the line that says so, or at a body that begins as only a
//! private key's does: one split over files or put together from strings has
//! no such line. An end with no beginning before it runs back over the lines
//! of a body right above it, as far as [`MOST_RUN`] of them.

use std::ops::Range;
use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::error::RuleError;
use crate::scan::{back, is_space};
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
pub(crate) const MOST_EDGE_BYTES: usize = "-----BEGIN PRIVATE KEY".len() + 2 * 17;

/// How far a key goes on in a line that it does not end in, as in a JSON string
/// with its breaks written `\n`: as long as it reads as a key. A header is
/// read before a word of the body, as each of its names would read as one,
/// and its value goes on to a backslash, or to the five dashes every edge
/// begins with and no further, so a key never goes on into the next one.
pub(crate) const WITHIN: &str = r"^(?:(?:Proc-Type|DEK-Info|Version|Comment): (?:[^\\-]|-{1,4}(?:[^-]|$))*|\\+[nr/]|[A-Za-z0-9+/=]+|[ \t]+[A-Za-z0-9+/=]{40,})*[ \t]*";

/// Where a key's body begins with no line before it that says so. It is the
/// start of what DER writes for a private key: its first sequence and the
/// version after it, in PKCS #8, in PKCS #1 and in SEC 1, with the length of
/// the sequence in one byte, in two or in none; or OpenSSH's own name. A
/// certificate and a public key begin otherwise, as no version follows their
/// first sequence. It begins a word, as Base64 is never cut within one.
pub(crate) const BODY_START: &str = r"(?:^|[^A-Za-z0-9+/=])((?:MII[A-Za-z0-9+/]{3}IBA(?:D|A[JK])|MI[GH][A-Za-z0-9+/]AgE(?:AM|BB)|M[A-Za-z0-9+/]{2}CAQ(?:Aw|EE)|b3BlbnNzaC1rZXktdjE)[A-Za-z0-9+/=]*)";

/// The most lines an end with no beginning runs back over: the body of a key
/// of 8192 bits is a hundred.
pub(crate) const MOST_RUN: usize = 128;

/// The lines of a key that are not its body.
pub(crate) const HEADER: &str = r"(?:^|[ \t])(?:Proc-Type|DEK-Info|Version|Comment): ";

/// A word of a key's body, which may be the end of a string in source code.
pub(crate) const BODY: &str = r#"^["']?[A-Za-z0-9+/=]+(?:\\+[nr])*["']?[,;\\]*$"#;

/// What only a full line of a key's body is as long as.
pub(crate) const FULL: usize = 40;

static LINES: LazyLock<Result<Lines, RuleError>> = LazyLock::new(|| {
    Ok(Lines {
        within: compiled(NAME, WITHIN)?,
        header: compiled(NAME, HEADER)?,
        body: compiled(NAME, BODY)?,
        edge: compiled(NAME, PATTERN)?,
        body_start: compiled(NAME, BODY_START)?,
    })
});

/// What a line within a key is recognised by.
#[derive(Debug, Clone)]
pub(crate) struct Lines {
    within: Regex,
    header: Regex,
    body: Regex,
    edge: Regex,
    body_start: Regex,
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
        let mut closed = self.edges(line);
        // Each key before the last end has an end, and none after it has.
        let last_end = closed.iter().rposition(|edge| !edge.begins);
        let unclosed = closed.split_off(last_end.map_or(0, |end| end.saturating_add(1)));
        let mut found = Vec::new();
        let mut closed = closed.into_iter();
        while let Some(edge) = closed.next() {
            if edge.begins
                && let Some(end) = closed.find(|edge| !edge.begins)
            {
                found.push(edge.range.start..end.range.end);
            }
        }
        let mut open = None;
        // How far the key before goes. A key never goes on into the edge of
        // the next, as no part of it takes five dashes.
        let mut reached = 0;
        for edge in &unclosed {
            // A body the key before it goes on into is of that key. One it
            // stops short of is a key of its own, which goes on as far as it
            // reads as one.
            if edge.bare && edge.range.start < reached {
                continue;
            }
            let range = &edge.range;
            let rest = line.get(range.end..).unwrap_or_default();
            let end = range
                .end
                .saturating_add(self.within.find(rest).map_or(0, |found| found.end()));
            let before = line.get(..range.start).unwrap_or_default();
            open = (end == line.len()).then(|| Open(Some(count(before))));
            found.push(range.start..end);
            reached = end;
        }
        (found, open)
    }

    /// Where keys begin and end in `text`, with the dashes after each, and
    /// where a body begins that no line before it said would.
    fn edges(&self, text: &[u8]) -> Vec<Edge> {
        // Most lines hold neither, which is told without room for their groups.
        let (edge, body) = (self.edge.is_match(text), self.body_start.is_match(text));
        if !edge && !body {
            return Vec::new();
        }
        let said = self.edge.captures_iter(text).filter_map(|edge| {
            let range = edge.get(0)?.range();
            let rest = text.get(range.end..)?;
            let rest = rest.strip_prefix(b" BLOCK").unwrap_or(rest);
            let rest = rest.strip_prefix(b"-----").unwrap_or(rest);
            Some(Edge {
                range: range.start..text.len().saturating_sub(rest.len()),
                begins: edge.get(1)?.as_bytes() == b"BEGIN",
                bare: false,
            })
        });
        let bare = self.body_start.captures_iter(text).filter_map(|body| {
            Some(Edge {
                range: body.get(1)?.range(),
                begins: true,
                bare: true,
            })
        });
        let mut edges: Vec<Edge> = said.chain(bare).collect();
        edges.sort_by_key(|edge| edge.range.start);
        edges
    }

    /// Where the end of a key is in `line`, where it is the first edge there:
    /// a key that began on a line above, or none did.
    pub(crate) fn first_end(&self, line: &[u8]) -> Option<Range<usize>> {
        let first = self.edges(line).into_iter().next()?;
        (!first.begins).then_some(first.range)
    }

    /// Where the last word of `line` is, where the line can be one of a key's
    /// body with `before` words in front of it, as in a log, or none.
    pub(crate) fn body(&self, line: &[u8], before: usize) -> Option<Range<usize>> {
        let count = count(line);
        let end = (line.iter().rposition(|byte| !is_space(*byte))?).saturating_add(1);
        let start = line
            .get(..end)?
            .iter()
            .rposition(|byte| is_space(*byte))
            .map_or(0, |space| space.saturating_add(1));
        let word = line.get(start..end)?;
        ((count == 1 || count == before.saturating_add(1)) && self.body.is_match(word))
            .then_some(start..end)
    }

    /// The key that is open after `text`, the end of a line that is too long to
    /// be read, where `open` was before it.
    ///
    /// All that can be asked of such a line is whether a key began in it last or
    /// ended in it last. Asking again of what is kept of it answers the same.
    ///
    /// Where the line is `cut`, it began before `text`, and an edge at its
    /// first byte is passed over: a body begins a word, and the start of
    /// `text` would begin one that the line does not. An edge there was found
    /// whole when more of the line was held, as no edge is longer than what is
    /// kept of it.
    pub(crate) fn passed(&self, text: &[u8], cut: bool, open: Option<Open>) -> Option<Open> {
        let edges = self.edges(text);
        match edges.iter().rfind(|edge| !cut || edge.range.start > 0) {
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
        (last.len() >= FULL && self.body.is_match(last)).then(|| count(line).saturating_sub(1))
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
        let body = (count == 1 || count == before.saturating_add(1))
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

/// Where the longest end of the last word of `line` is that a line of a key's
/// body may be, or nothing where none is. The whole word is, where the line
/// can be one of a body as it stands. Less of it is one once a rule takes what
/// is before that, as a body may begin right after a marker.
///
/// It may be more than [`BODY`] takes, as every sign that may stand after a
/// body is passed over here in any order, and never less.
pub(crate) fn body_end(line: &[u8]) -> Option<Range<usize>> {
    let before = |at: usize| line.get(..at).unwrap_or_default();
    let end = back(line, is_space);
    let mut last = back(before(end), is_after_body);
    let mut start = back(before(last), is_of_body);
    // A break a string writes as `\n` or `\r` ends in a letter that a body
    // has too.
    while before(start).ends_with(b"\\") && matches!(line.get(start..last), Some(b"n" | b"r")) {
        last = back(before(start), is_after_body);
        start = back(before(last), is_of_body);
    }
    if start == last {
        return None;
    }
    let quoted = before(start).ends_with(b"\"") || before(start).ends_with(b"'");
    Some(start.saturating_sub(usize::from(quoted))..end)
}

/// Whether `byte` is a sign of Base64, which a key's body is written in.
fn is_of_body(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
}

/// Whether `byte` may stand after a line of a body in source code.
fn is_after_body(byte: u8) -> bool {
    matches!(byte, b'"' | b'\'' | b',' | b';' | b'\\')
}

/// How many words `line` has.
pub(crate) fn count(line: &[u8]) -> usize {
    words(line).count()
}

fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|byte| is_space(*byte))
        .filter(|word| !word.is_empty())
}

/// Where a key begins or ends.
struct Edge {
    range: Range<usize>,
    begins: bool,
    /// Whether it is a body that begins with no line that says so.
    bare: bool,
}

#[cfg(test)]
mod tests;
