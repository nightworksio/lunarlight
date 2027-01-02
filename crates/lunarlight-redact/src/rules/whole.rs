//! What is taken whole: a line, a line without the spaces it ends with, and
//! a marker.

use std::ops::Range;

use super::{MARKER, Span, lines, start};

/// The lines of `text` in which one of `spans` starts, and the markers of the
/// others.
pub(super) fn whole_lines(text: &[u8], mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(start);
    let mut spans = spans.into_iter().peekable();
    let mut whole = Vec::new();
    for line in lines(text) {
        let mut found = Vec::new();
        while let Some(span) = spans.next_if(|span| span.range.start <= line.end) {
            found.push(span);
        }
        match found.iter().find(|span| span.order != MARKER) {
            Some(span) => whole.push(Span::new(line, span.order)),
            None => whole.extend(found),
        }
    }
    whole
}

/// `line` without the spaces it ends with.
pub(super) fn trimmed(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .map_or(0, |last| last.saturating_add(1));
    line.get(..end).unwrap_or_default()
}

/// Whether `at` is in one of `lines`, which are in order and apart.
pub(super) fn within(lines: &[Range<usize>], at: usize) -> bool {
    lines
        .get(lines.partition_point(|line| line.end <= at))
        .is_some_and(|line| line.contains(&at))
}

/// Whether `range` holds whole each of `markers`, which are in order and
/// apart, that it shares text with, and is none of them. It is written as
/// one marker with those it holds, in which no reading after finds it again;
/// one that is a marker itself would be found by every reading.
pub(super) fn holds_whole(markers: &[Span], range: &Range<usize>) -> bool {
    let next = markers.partition_point(|marker| marker.range.end <= range.start);
    markers
        .get(next..)
        .unwrap_or_default()
        .iter()
        .take_while(|marker| marker.range.start < range.end)
        .all(|marker| {
            range.start <= marker.range.start
                && marker.range.end <= range.end
                && marker.range != *range
        })
}
