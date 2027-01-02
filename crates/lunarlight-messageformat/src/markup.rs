//! The marks in what a message says: its markup, and the tags in its text.

use std::ops::Range;

use crate::tree::{MarkupKind, Part, Span, Text};

/// Tags that nothing closes.
const VOID: [&str; 5] = ["br", "hr", "img", "input", "wbr"];

/// A markup, or a tag such as `<b>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark<'m> {
    pub(crate) kind: MarkupKind,
    pub(crate) name: &'m str,
    pub(crate) span: Span,
}

/// The marks of a pattern, without those of the variants within it.
pub(crate) fn marks(pattern: &[Part]) -> Vec<Mark<'_>> {
    let mut marks = Marks::default();
    for part in pattern {
        match part {
            Part::Text(text) => marks.text(text),
            Part::Markup(markup) => marks.found.push(Mark {
                kind: markup.kind,
                name: &markup.name,
                span: markup.span.clone(),
            }),
            Part::Expression(_) | Part::Select(_) => {}
        }
    }
    marks.found
}

/// Where the tags of a pattern are in its texts: the place of a part in the
/// pattern, and the bytes of its text, as it is read, that are of a tag.
///
/// They are the tags [`marks`] finds, each from its `<` to its `>`, so a tag
/// with a value in it, as `<a href="{url}">`, is in the text before the
/// value and in the one after it. A `<` that starts no tag, and a tag no
/// `>` of the pattern ends, are text like any other.
pub(crate) fn tagged(pattern: &[Part]) -> Vec<(usize, Range<usize>)> {
    let mut found = Vec::new();
    // What the tag whose `>` is still to come has in the texts before the
    // one that is read.
    let mut open: Option<Vec<(usize, Range<usize>)>> = None;
    for (at, part) in pattern.iter().enumerate() {
        let Part::Text(words) = part else { continue };
        let text = words.text.as_str();
        // Where the open tag starts in this text, and where it is read from.
        let (mut start, mut from) = (0, 0);
        loop {
            let rest = text.get(from..).unwrap_or_default();
            if let Some(mut parts) = open.take() {
                let Some(close) = rest.find('>') else {
                    parts.push((at, start..text.len()));
                    open = Some(parts);
                    break;
                };
                from = from.saturating_add(close).saturating_add(1);
                parts.push((at, start..from));
                found.append(&mut parts);
                continue;
            }
            let Some(less) = rest.find('<') else { break };
            start = from.saturating_add(less);
            from = start.saturating_add(1);
            let after = text.get(from..).unwrap_or_default();
            open = tag(after, &words.span).map(|_| Vec::new());
        }
    }
    found
}

/// The marks that open something nothing closes, or close what is not open.
pub(crate) fn unpaired<'m>(marks: &[Mark<'m>]) -> Vec<Mark<'m>> {
    let mut open: Vec<&Mark> = Vec::new();
    let mut unpaired = Vec::new();
    for mark in marks {
        match mark.kind {
            MarkupKind::Open => open.push(mark),
            MarkupKind::Close => {
                if open.pop_if(|last| last.name == mark.name).is_none() {
                    unpaired.push(mark.clone());
                }
            }
            MarkupKind::Standalone => {}
        }
    }
    unpaired.extend(open.into_iter().cloned());
    unpaired
}

#[derive(Default)]
struct Marks<'m> {
    found: Vec<Mark<'m>>,
    /// The tag whose `>` is still to come: its attributes may have values in
    /// them, as in `<a href="{url}">`.
    within: Option<Mark<'m>>,
}

impl<'m> Marks<'m> {
    fn text(&mut self, text: &'m Text) {
        let mut rest = text.text.as_str();
        loop {
            if let Some(mark) = self.within.take() {
                let Some((inside, after)) = rest.split_once('>') else {
                    self.within = Some(mark);
                    return;
                };
                let alone = inside.ends_with('/') || VOID.contains(&mark.name);
                let kind = if alone {
                    MarkupKind::Standalone
                } else {
                    mark.kind
                };
                self.found.push(Mark { kind, ..mark });
                rest = after;
            }
            let Some((_, after)) = rest.split_once('<') else {
                return;
            };
            rest = after;
            self.within = tag(after, &text.span);
        }
    }
}

/// The name of the tag whose `<`, or whose `</`, is before `text`, and what
/// follows the name: the one way a tag's name is read.
///
/// It is a letter and then letters, digits, `-`, `_`, `.` and `:`, as HTML's
/// custom elements and XML's prefixes write one, or, where `numbered`, digits
/// alone, as i18next numbers the elements of a translation. White space, a
/// `/`, a `>` or the end of the text is after it, and what has anything else
/// there is no tag: `<ann@example.org>` is an address in brackets.
pub(crate) fn tag_name(text: &str, numbered: bool) -> Option<(&str, &str)> {
    let first = text.chars().next()?;
    let digits = numbered && first.is_ascii_digit();
    if !digits && !first.is_ascii_alphabetic() {
        return None;
    }
    let past = |next: char| {
        let sign = matches!(next, '-' | '_' | '.' | ':') || next.is_ascii_alphabetic();
        !next.is_ascii_digit() && (digits || !sign)
    };
    let (name, rest) = text.split_at_checked(text.find(past).unwrap_or(text.len()))?;
    let ends = |next: char| next.is_ascii_whitespace() || matches!(next, '/' | '>');
    (rest.is_empty() || rest.starts_with(ends)).then_some((name, rest))
}

/// The tag whose `<` is before `text`, if it is one.
fn tag<'m>(text: &'m str, span: &Span) -> Option<Mark<'m>> {
    let (kind, text) = match text.strip_prefix('/') {
        Some(text) => (MarkupKind::Close, text),
        None => (MarkupKind::Open, text),
    };
    let (name, _) = tag_name(text, false)?;
    Some(Mark {
        kind,
        name,
        span: span.clone(),
    })
}
