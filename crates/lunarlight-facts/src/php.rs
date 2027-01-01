//! Reading PHP.

mod binding;
mod depth;
mod expression;
mod markup;
mod parameters;
mod statement;
#[cfg(test)]
mod tests;
mod text;
mod tokens;

use std::ops::{ControlFlow, Range};

use php_ast::visitor::{Visitor, walk_program};
use php_ast::{Expr, Name, Span};
use php_rs_parser::diagnostics::Phase;
use php_rs_parser::{ArenaParseResult, ParseOptions, bumpalo::Bump};

use self::tokens::Tokens;
use crate::place::{ANYWHERE, Place};
use crate::scope::Scopes;
use crate::{DeclarationKind, Error, ErrorKind, Facts, Lines, Location, Reason, Text, Value};

/// The parser and its syntax tree, for a caller of [`read_with`] to name
/// their types. Another version of them is a breaking change here.
pub use {php_ast, php_rs_parser};

/// The facts of a PHP source.
///
/// A file with syntax errors answers with what could be read and the errors.
/// Every version of PHP up to the newest is read the same. The HTML outside
/// the PHP is read too, as a template's is: its elements, its comments and
/// the text between its tags.
///
/// ```
/// use lunarlight_facts::{Kind, php};
///
/// let source = "<?php return [\n    'save' => 'Save', // the button\n];";
/// let facts = php::read(source);
///
/// // What a file returns is what is returned outside of any function.
/// let returned = facts.exits.iter().find(|exit| exit.within.is_none());
/// let Some(Kind::Array(elements)) = returned.and_then(|exit| exit.value.as_ref()).map(|value| &value.kind)
/// else { panic!("not an array") };
///
/// // Replacing the bytes of one value leaves every other byte as it was.
/// let mut edited = source.to_owned();
/// edited.replace_range(elements[0].value.at.range(), "'Keep'");
/// assert_eq!(edited, "<?php return [\n    'save' => 'Keep', // the button\n];");
/// ```
#[must_use]
pub fn read(source: &str) -> Facts {
    read_with(source, |_| ()).0
}

/// The facts of a PHP source, and what `more` finds in its syntax tree.
///
/// The tree is for what the facts leave out. Its nodes know their bytes, and
/// [`Lines`] turns those into locations.
pub fn read_with<More>(
    source: &str,
    more: impl FnOnce(&ArenaParseResult<'_, '_>) -> More,
) -> (Facts, More) {
    let lines = Lines::new(source);
    let tokens = Tokens::of(source);
    let arena = Bump::new();
    // The lines are counted once, by `lines`.
    let options = ParseOptions::default().source_map(false);
    let parsed = php_rs_parser::parse_arena_with(&arena, tokens.readable, &options);

    let mut reader = Reader {
        tokens,
        lines,
        facts: Facts::default(),
        within: None,
        scopes: Scopes::default(),
        html: Vec::new(),
        echoes: Vec::new(),
    };
    reader.errors(&parsed, source.len());
    let ControlFlow::Continue(()) = walk_program(&mut reader, &parsed.program);
    reader.markup();
    reader.comments();
    (reader.facts, more(&parsed))
}

/// What has been read so far, and where the reading is.
struct Reader<'source> {
    tokens: Tokens<'source>,
    lines: Lines<'source>,
    facts: Facts,
    /// The declaration that is being read.
    within: Option<usize>,
    /// Which names are parameters where the reading is.
    scopes: Scopes,
    /// Where the HTML outside the PHP is, in order.
    html: Vec<markup::Html>,
    /// Where each `echo` of one value is, and what it echoes.
    echoes: Vec<(Range<usize>, Value)>,
}

impl Reader<'_> {
    /// Keeps what the parser could not read, of a source that is `whole`
    /// bytes long.
    fn errors(&mut self, parsed: &ArenaParseResult<'_, '_>, whole: usize) {
        for error in &parsed.errors {
            // The parser places what is wrong with an escape a byte too early
            // in a string that nothing closes, so an end may be within a
            // character. The error is at the whole of each it touches.
            let (span, source) = (error.span(), self.tokens.readable);
            let start = source.floor_char_boundary(span.start as usize);
            let end = source.ceil_char_boundary(span.end as usize);
            let at = self.lines.locate(start..end);
            // What PHP reads and then refuses is no fault of the syntax.
            let kind = match error.phase() {
                Phase::Compile => ErrorKind::Refused,
                Phase::Parse => ErrorKind::Syntax,
            };
            self.facts.errors.push(Error {
                parser: Some(error.code()),
                ..Error::new(kind, Reason::parser(error), at)
            });
        }
        let read = self.tokens.readable.len();
        if read < whole {
            let at = self.lines.locate(read..whole);
            let error = Error::new(ErrorKind::NestingTooDeep, Reason::TooDeepFromHere, at);
            self.facts.errors.push(error);
        }
    }

    /// Keeps the comments of the source, each in the declaration whose
    /// bytes hold it.
    fn comments(&mut self) {
        for (kind, marks, bytes) in &self.tokens.comments {
            let whole = self.tokens.readable.get(bytes.clone()).unwrap_or_default();
            let at = self.lines.locate(bytes.clone());
            self.facts.comment(*kind, whole, *marks, at);
        }
        self.facts.place_comments();
    }

    /// The location of `span`.
    fn at(&self, span: Span) -> Location {
        self.lines.locate(span.start as usize..span.end as usize)
    }

    /// The source at `span`.
    fn written(&self, span: Span) -> &str {
        self.tokens
            .readable
            .get(span.start as usize..span.end as usize)
            .unwrap_or_default()
    }

    /// `name`, as the source writes it.
    fn named(&self, name: &Name<'_, '_>) -> String {
        self.written(name.span()).to_owned()
    }

    /// Keeps a declaration and answers its place.
    fn declare(&mut self, kind: DeclarationKind, name: Option<String>, span: Span) -> usize {
        let at = self.at(span);
        self.facts.declare(kind, name, at, self.within)
    }

    /// Reads what is inside the declaration at `place`.
    fn inside(&mut self, place: usize, read: impl FnOnce(&mut Self)) {
        let outer = self.within.replace(place);
        read(self);
        self.within = outer;
    }

    /// Keeps a string literal.
    fn literal(&mut self, text: Text, place: Place, span: Span) {
        let at = self.at(span);
        self.facts
            .strings
            .push(place.literal(text, at, self.within));
    }
}

/// What the parser's own walk hands over as it comes past it, for every part
/// of the tree that is not read by name in the modules below this one.
impl<'arena, 'source> Visitor<'arena, 'source> for Reader<'_> {
    type Break = std::convert::Infallible;

    fn visit_stmt(
        &mut self,
        statement: &php_ast::Stmt<'arena, 'source>,
    ) -> ControlFlow<Self::Break> {
        self.statement(statement);
        ControlFlow::Continue(())
    }

    fn visit_expr(&mut self, expression: &Expr<'arena, 'source>) -> ControlFlow<Self::Break> {
        self.expression(expression, ANYWHERE);
        ControlFlow::Continue(())
    }
}
