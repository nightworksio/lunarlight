//! The comments of a source, which say nothing the code does and are where
//! a person explains it, or tells a tool to leave a part of it alone.

use std::fmt;

use crate::{Facts, Location};

/// A comment, and where it is.
///
/// Its [`text`](Self::text) is what is between its marks, as the source
/// writes it: ` it's {{ a() }} ` of `{{-- it's {{ a() }} --}}`. A line
/// comment ends before its line end. A block that is never closed runs to
/// the end of the source, as a language's own reader reads one.
///
/// Its `Debug` writes how long its text is and never what it says: a
/// comment may hold a password that was taken out of the code.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Comment {
    /// Which kind of comment it is.
    pub kind: CommentKind,
    /// What is between its marks.
    pub text: String,
    /// The whole comment, its marks too.
    pub at: Location,
    /// The innermost declaration whose bytes hold it. A declaration's bytes
    /// hold what the language counts as its own: Rust's hold the comments
    /// that document it, which are its attributes.
    pub within: Option<usize>,
}

impl fmt::Debug for Comment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Comment")
            .field("kind", &self.kind)
            .field("text", &format_args!("{} bytes", self.text.len()))
            .field("at", &self.at)
            .field("within", &self.within)
            .finish()
    }
}

/// What a [`Comment`] is, by how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommentKind {
    /// A comment to the end of its line: `// …`, and PHP's `# …`.
    Line,
    /// A comment between two marks in code: `/* … */`.
    Block,
    /// A comment that documents what follows it, or what holds it: `/** … */`
    /// in PHP, TypeScript and JavaScript, and `///`, `//!`, `/** … */` and
    /// `/*! … */` in Rust. Each language's own tools say which these are:
    /// `/*** … */` documents in PHP and not in a script or in Rust, and
    /// `////` and `/**/` document nowhere.
    Doc,
    /// A comment in a template's markup: HTML's `<!-- … -->` in a Vue
    /// component, a Blade template and a PHP file, and `{{-- … --}}` in
    /// Blade.
    Markup,
}

impl CommentKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Block => "block",
            Self::Doc => "doc",
            Self::Markup => "markup",
        }
    }
}

impl Facts {
    /// Keeps the comment at `at`, written as `whole`, which opens with
    /// `open` and closes with `close` where it is closed. A line comment,
    /// which `close` is empty for, keeps no `\r` of the line end after it.
    #[cfg(any(feature = "php", feature = "rust", feature = "script"))]
    pub(crate) fn comment(
        &mut self,
        kind: CommentKind,
        whole: &str,
        (open, close): (&str, &str),
        mut at: Location,
    ) {
        let mut text = whole.strip_prefix(open).unwrap_or(whole);
        if close.is_empty() {
            if let Some(kept) = text.strip_suffix('\r') {
                text = kept;
                at.end = at.end.saturating_sub(1);
            }
        } else if whole.ends_with(close) {
            // What is between the marks: nothing where they overlap, as
            // `<!-->`'s do.
            let end = whole.len().saturating_sub(close.len());
            text = whole.get(open.len()..end).unwrap_or_default();
        }
        self.comments.push(Comment {
            kind,
            text: text.to_owned(),
            at,
            within: None,
        });
    }

    /// Puts the comments in the order of the source, each in the innermost
    /// declaration whose bytes hold it.
    ///
    /// The declarations are in the order of the source, each before those
    /// inside it, so each is open from its start until a comment past its
    /// end: one walk over both lists, after the comments are sorted.
    #[cfg(any(feature = "php", feature = "rust", feature = "script"))]
    pub(crate) fn place_comments(&mut self) {
        self.comments.sort_by_key(|comment| comment.at.start);
        let mut declarations = self.declarations.iter().enumerate().peekable();
        let mut open: Vec<(usize, &Location)> = Vec::new();
        for comment in &mut self.comments {
            let at = &comment.at;
            while let Some((place, declaration)) =
                declarations.next_if(|(_, declaration)| declaration.at.start <= at.start)
            {
                open.push((place, &declaration.at));
            }
            // A comment past the end of the innermost is past those that
            // closed before it, and no later comment is in it either:
            // comments do not overlap.
            while open
                .last()
                .is_some_and(|(_, declaration)| declaration.end < at.end)
            {
                open.pop();
            }
            comment.within = open.last().map(|(place, _)| *place);
        }
    }
}

#[cfg(test)]
mod tests;
