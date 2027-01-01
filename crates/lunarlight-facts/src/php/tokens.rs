//! What is read from the tokens of a source, before the parser reads it.

use std::ops::Range;

use php_lexer::{Lexer, TokenKind};

use super::depth::Depth;
use crate::CommentKind;

/// What the tokens of a source say.
pub(super) struct Tokens<'source> {
    /// As much of the source as does not nest too deep: all of it, or what is
    /// before the first token that is one level too many. The parser reads a
    /// source that stops halfway, so what is before it is not lost.
    pub(super) readable: &'source str,
    /// Where the `class` of each class with modifiers starts, and where the
    /// first modifier does. The parser counts `abstract` and `final` as part
    /// of a class only where an attribute is before them.
    classes: Vec<(u32, u32)>,
    /// The comments of what is readable, in order: what each is, the marks
    /// around its text, and its bytes. They are taken from the tokens and
    /// not from the parser, which gives a comment that documents a
    /// declaration to the declaration and not to its list.
    pub(super) comments: Vec<(CommentKind, (&'static str, &'static str), Range<usize>)>,
}

impl<'source> Tokens<'source> {
    /// Reads the tokens of `source`.
    pub(super) fn of(source: &'source str) -> Self {
        let mut readable = source;
        let mut classes = Vec::new();
        let mut comments = Vec::new();
        let mut modifier = None;
        let mut depth = Depth::new(0);
        let mut lexer = Lexer::new(source);
        loop {
            let token = lexer.next_token();
            let start = token.span.start;
            let bytes = start as usize..token.span.end as usize;
            let written = source.get(bytes.clone()).unwrap_or_default();
            if !token.kind.is_comment() && !depth.take(token.kind, written) {
                readable = source.get(..bytes.start).unwrap_or_default();
                break;
            }
            let before = modifier.take();
            match token.kind {
                TokenKind::Eof => break,
                TokenKind::Abstract | TokenKind::Final | TokenKind::Readonly => {
                    modifier = before.or(Some(start));
                }
                TokenKind::Class => classes.extend(before.map(|first| (start, first))),
                kind if kind.is_comment() => {
                    modifier = before;
                    let (kind, marks) = match kind {
                        TokenKind::LineComment => (CommentKind::Line, ("//", "")),
                        TokenKind::HashComment => (CommentKind::Line, ("#", "")),
                        TokenKind::DocComment => (CommentKind::Doc, ("/**", "*/")),
                        _ => (CommentKind::Block, ("/*", "*/")),
                    };
                    comments.push((kind, marks, bytes));
                }
                _ => {}
            }
        }
        Self {
            readable,
            classes,
            comments,
        }
    }

    /// Where the class starts that the parser says starts at `start`.
    pub(super) fn class(&self, start: u32) -> u32 {
        let found = self
            .classes
            .binary_search_by_key(&start, |(class, _)| *class);
        let known = found.ok().and_then(|place| self.classes.get(place));
        known.map_or(start, |(_, first)| *first)
    }
}
