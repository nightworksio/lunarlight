//! Reading past an error.
//!
//! The parser gets over some errors, and others leave it no tree at all. Then
//! the source is read in parts, each of which starts at a line that is not
//! indented. What is in a part that has no tree either is read the same way,
//! one step further in.

use std::ops::Range;

use oxc_span::SourceType;

use super::Reader;
use crate::Error;

/// How many steps an error is followed in. Each one reads what is in it again.
const FOLLOWED: usize = 8;

/// What closes something.
const CLOSING: [char; 3] = ['}', ')', ']'];

impl Reader<'_, '_> {
    /// Reads the script at `bytes`, with whatever errors it has.
    pub(super) fn script(&mut self, bytes: Range<usize>, kind: SourceType) {
        let (mut errors, read) = self.part(bytes.clone(), kind);
        if !read {
            let found = self.parts(&bytes, kind, FOLLOWED);
            // The parts say better what is wrong, unless each is right.
            if !found.is_empty() {
                errors = found;
            }
        }
        self.facts.errors.extend(errors);
    }

    /// Reads the parts of `bytes`, and answers the errors of those.
    fn parts(&mut self, bytes: &Range<usize>, kind: SourceType, more: usize) -> Vec<Error> {
        let mut errors = Vec::new();
        for part in parts(self.source, bytes) {
            // One part is what has just been read.
            let (found, read) = self.part(part.clone(), kind);
            errors.extend(found);
            if !read && more > 0 {
                // A part of a class or an object is no statement, so what is
                // wrong with it says nothing.
                let inside = inside(self.source, &part);
                self.parts(&inside, kind, more.saturating_sub(1));
            }
        }
        errors
    }
}

/// What is in the part of the source at `bytes`, between the line that opens it
/// and the one that closes it.
fn inside(source: &str, bytes: &Range<usize>) -> Range<usize> {
    let text = source.get(bytes.clone()).unwrap_or_default().trim_end();
    let first = text
        .find('\n')
        .map_or(text.len(), |line| line.saturating_add(1));
    let last = text
        .rfind('\n')
        .map_or(first, |line| line.saturating_add(1))
        .max(first);
    let closes = text
        .get(last..)
        .is_some_and(|line| line.trim_start().starts_with(CLOSING));
    let end = if closes { last } else { text.len() };
    bytes.start.saturating_add(first)..bytes.start.saturating_add(end)
}

/// The parts of the source at `bytes`. A part starts at a line that is indented
/// as little as any, and does not close something.
fn parts(source: &str, bytes: &Range<usize>) -> Vec<Range<usize>> {
    let text = source.get(bytes.clone()).unwrap_or_default();
    let indent = |line: &str| line.len().saturating_sub(line.trim_start().len());
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    let least = lines.map(indent).min().unwrap_or_default();

    let mut parts = Vec::new();
    let mut start = bytes.start;
    let mut at = bytes.start;
    let mut decorated = false;
    for line in text.split_inclusive('\n') {
        let code = line.trim();
        let begins = !code.is_empty()
            && indent(line) == least
            && !code.starts_with(CLOSING)
            && !code.starts_with(['.', '<', '`']);
        if begins && !decorated && !(start..at).is_empty() {
            parts.push(start..at);
            start = at;
        }
        // A decorator stands on the lines before what it is on.
        if begins {
            decorated = code.starts_with('@');
        }
        at = at.saturating_add(line.len());
    }
    // The last part runs to the end. Of an empty text it is empty, which
    // reads as nothing.
    parts.push(start..at);
    parts
}
