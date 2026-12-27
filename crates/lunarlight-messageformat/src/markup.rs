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

/// The tag whose `<` is before `text`, if it is one. What holds an `@` before
/// it ends or has an attribute is an address in brackets, as in
/// `Ann <ann@example.org>`, and none.
fn tag<'m>(text: &'m str, span: &Span) -> Option<Mark<'m>> {
    let (kind, text) = match text.strip_prefix('/') {
        Some(text) => (MarkupKind::Close, text),
        None => (MarkupKind::Open, text),
    };
    let ends = |next: char| next.is_ascii_whitespace() || matches!(next, '/' | '>');
    if text.split(ends).next()?.contains('@') {
        return None;
    }
    let name = text.split(|next: char| !next.is_ascii_alphanumeric() && next != '-');
    let name = name.into_iter().next()?;
    name.starts_with(|first: char| first.is_ascii_alphabetic())
        .then(|| Mark {
            kind,
            name,
            span: span.clone(),
        })
}
