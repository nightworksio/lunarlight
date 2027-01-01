//! The parts a component of Vue is a row of, and those of its template.
//!
//! The reader of a component and [`blocks`](super::blocks) both ask where a
//! block ends, and the answer is here alone. Every walk is a loop, and each
//! part ends past where it starts.

use std::ops::Range;

use crate::location::next;
use crate::markup::{Tag, comment_end, opening};

/// Something in a component or in a template.
pub(super) struct Part<What> {
    /// From its first byte to the one after its last. What is never closed
    /// runs to the end of the source.
    pub(super) bytes: Range<usize>,
    /// Whether it ends before the source does.
    pub(super) closed: bool,
    pub(super) what: What,
}

/// What stands at the top of a component.
pub(super) enum Top<'source> {
    Comment,
    /// A block, by its opening tag.
    Block {
        tag: Tag<'source>,
        /// The language its tag names.
        language: Option<&'source str>,
        /// What is between its tags.
        inside: Range<usize>,
        /// Whether a tag closes it, or its own does.
        closed: bool,
    },
}

/// What stands in a template that is not its text.
pub(super) enum Within<'source> {
    Comment,
    /// `{{ … }}`, with its braces.
    Echo,
    /// A closing tag.
    Closing,
    Element(Tag<'source>),
    /// The `</template` that closes the template itself.
    End,
}

/// The comments and the blocks at the top of a component.
pub(super) struct Component<'source> {
    pub(super) source: &'source str,
    /// Where the next one is looked for.
    pub(super) at: usize,
}

impl<'source> Iterator for Component<'source> {
    type Item = Part<Top<'source>>;

    fn next(&mut self) -> Option<Self::Item> {
        let source = self.source;
        loop {
            let open = next(source, self.at, "<")?;
            let part = if follows(source, open, "<!--") {
                let end = comment_end(source, open);
                Part {
                    bytes: open..end.unwrap_or(source.len()),
                    closed: end.is_some(),
                    what: Top::Comment,
                }
            } else if let Some(tag) = opening(source, open) {
                block(source, open, tag)
            } else {
                self.at = open.saturating_add(1);
                continue;
            };
            self.at = part.bytes.end;
            return Some(part);
        }
    }
}

/// The block whose opening tag `tag` is at `open`. An HTML template ends at the
/// `</template>` that matches it, and every other block at the first tag that
/// closes it.
fn block<'source>(source: &'source str, open: usize, tag: Tag<'source>) -> Part<Top<'source>> {
    let start = tag.end;
    let mut attributes = tag.attributes.iter();
    let language = attributes.find(|held| held.name(source) == "lang");
    let language = language.and_then(|held| held.value.clone());
    let language = language.and_then(|value| source.get(unquoted(source, value)));
    let stop = if tag.empty {
        Some(start)
    } else if tag.name == "template" && language.is_none_or(|language| language == "html") {
        let mut parts = Template::new(source, start);
        let end = parts.find(|part| matches!(part.what, Within::End));
        end.map(|end| end.bytes.start)
    } else {
        next(source, start, &format!("</{}", tag.name))
    };
    let inside = start..stop.unwrap_or(source.len());
    let end = if tag.empty {
        start
    } else {
        past(source, inside.end, ">").unwrap_or(source.len())
    };
    Part {
        bytes: open..end,
        closed: tag.closed,
        what: Top::Block {
            tag,
            language,
            inside,
            closed: stop.is_some(),
        },
    }
}

/// What stands in a template, in its order, up to the `</template` that closes
/// it. A `<` or a `{` that opens nothing is text, and a tag in a comment or in
/// an echo is none.
pub(super) struct Template<'source> {
    source: &'source str,
    at: usize,
    /// How many templates inside it are open.
    inner: usize,
}

impl<'source> Template<'source> {
    /// The template whose inside starts at `at`.
    pub(super) const fn new(source: &'source str, at: usize) -> Self {
        Self {
            source,
            at,
            inner: 0,
        }
    }
}

impl<'source> Iterator for Template<'source> {
    type Item = Part<Within<'source>>;

    fn next(&mut self) -> Option<Self::Item> {
        let source = self.source;
        loop {
            let found = source.get(self.at..)?.find(['<', '{'])?;
            let start = self.at.saturating_add(found);
            let inside = start.saturating_add(2);
            let (what, end) = if follows(source, start, "{{") {
                (Within::Echo, past(source, inside, "}}"))
            } else if follows(source, start, "<!--") {
                (Within::Comment, comment_end(source, start))
            } else if follows(source, start, "</template") && self.inner == 0 {
                (Within::End, Some(source.len()))
            } else if follows(source, start, "</") {
                if follows(source, start, "</template") {
                    self.inner = self.inner.saturating_sub(1);
                }
                (Within::Closing, past(source, inside, ">"))
            } else if let Some(tag) = opening(source, start) {
                if tag.name == "template" && !tag.empty {
                    self.inner = self.inner.saturating_add(1);
                }
                let end = tag.closed.then_some(tag.end);
                (Within::Element(tag), end)
            } else {
                self.at = start.saturating_add(1);
                continue;
            };
            self.at = end.unwrap_or(source.len());
            return Some(Part {
                bytes: start..self.at,
                closed: end.is_some(),
                what,
            });
        }
    }
}

/// The bytes of the value at `value` without its quotes.
pub(super) fn unquoted(source: &str, value: Range<usize>) -> Range<usize> {
    match source.as_bytes().get(value.start) {
        Some(b'"' | b'\'') => {
            let start = value.start.saturating_add(1);
            start..value.end.saturating_sub(1).max(start)
        }
        _ => value,
    }
}

/// Whether `text` is at `at`.
fn follows(source: &str, at: usize, text: &str) -> bool {
    source.get(at..).is_some_and(|rest| rest.starts_with(text))
}

/// The byte after the next `text` from `at`.
fn past(source: &str, at: usize, text: &str) -> Option<usize> {
    next(source, at, text).map(|found| found.saturating_add(text.len()))
}
