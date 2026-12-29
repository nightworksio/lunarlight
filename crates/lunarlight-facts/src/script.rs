//! Reading TypeScript, JavaScript and Vue.
//!
//! Of a component of Vue, the scripts and the template are read. An attribute
//! that is an expression has the name of what it sets, without modifiers:
//! `:title` is `title`, `v-on:click.prevent` is `@click` and `v-slot:head` is
//! `#head`. Not read are:
//!
//! - the names that `v-for` and a slot give a value, with their defaults;
//! - the name inside `:[name]`, which is kept as it is written;
//! - what HTML escapes in an attribute that is an expression, such as `&quot;`;
//! - `v-pre`, so an expression beneath it is read as one;
//! - a template or a script in another language, which is an error;
//! - styles and other blocks, which [`blocks`] finds.

mod binding;
mod blocks;
mod declaration;
mod element;
mod expression;
mod nesting;
mod parameters;
mod recovery;
#[cfg(test)]
mod tests;
mod text;
mod vue;

use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_ast::ast::{CommentKind, Program};
use oxc_ast_visit::Visit;
use oxc_parser::{ParseOptions, Parser, ParserReturn};
use oxc_span::{SourceType, Span};

use crate::place::Place;
use crate::scope::Scopes;
use crate::{CommentKind as Kept, DeclarationKind, Error, Facts, Lines, Location, Reason, Text};

pub use self::blocks::{Block, blocks};
/// The syntax tree, for a caller of [`read_with`] to name its types. Another
/// version of it is a breaking change here.
pub use oxc_ast;

/// The language a source is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Dialect {
    /// JavaScript, with or without elements in it.
    JavaScript,
    /// TypeScript.
    TypeScript,
    /// TypeScript with elements in it, where a `<` in front of an expression
    /// opens one.
    Tsx,
    /// What a module of TypeScript declares, without what it does.
    Declarations,
    /// A component of Vue, in a file of its own.
    Vue,
}

impl Dialect {
    /// The language of the file called `name`, by how its name ends.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        let (name, extension) = name.rsplit_once('.')?;
        Some(match extension {
            "js" | "jsx" | "mjs" | "cjs" => Self::JavaScript,
            // `.d` before it, so that a module called `d.ts` is no declaration.
            "ts" | "mts" | "cts" if matches!(name.rsplit_once('.'), Some((_, "d"))) => {
                Self::Declarations
            }
            "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "vue" => Self::Vue,
            _ => return None,
        })
    }

    /// What the parser is told. A source is a module where it imports or
    /// exports something, and a script where it does not.
    fn kind(self) -> SourceType {
        match self {
            Self::TypeScript => SourceType::ts(),
            Self::Tsx => SourceType::tsx(),
            Self::Declarations => SourceType::d_ts(),
            Self::JavaScript | Self::Vue => SourceType::jsx(),
        }
        .with_unambiguous(true)
    }
}

/// The facts of a source.
///
/// A file with syntax errors answers with what could be read and the errors.
/// It is then read in parts, by how its lines are indented.
///
/// An element is a call, of what it names and with its attributes. What a
/// module exports as its default is what it returns. Types hold no facts.
///
/// ```
/// use lunarlight_facts::{Position, script};
/// use script::Dialect;
///
/// let source = "<template>\n  <button :title=\"t('cart.pay')\">Pay</button>\n</template>";
/// let facts = script::read(source, Dialect::Vue);
///
/// assert_eq!(facts.calls[1].name.as_deref(), Some("t"));
/// assert_eq!(facts.calls[1].at.text(source), Some("t('cart.pay')"));
///
/// let shown = facts.strings.iter().find(|text| text.position == Position::Output);
/// assert_eq!(shown.and_then(|text| text.text.value()), Some("Pay"));
/// ```
#[must_use]
pub fn read(source: &str, dialect: Dialect) -> Facts {
    read_with(source, dialect, |_, _| ())
}

/// The facts of a source. Each syntax tree it has is handed to `more`, with
/// the byte of the source that the tree counts from.
///
/// The trees are for what the facts leave out. A component of Vue has one for
/// each script, and for each handler that holds statements. [`Lines`] turns bytes into locations.
pub fn read_with(
    source: &str,
    dialect: Dialect,
    mut more: impl FnMut(&Program<'_>, usize),
) -> Facts {
    let mut reader = Reader {
        source,
        lines: Lines::new(source),
        facts: Facts::default(),
        within: None,
        scopes: Scopes::default(),
        base: 0,
        more: &mut more,
    };
    match dialect {
        Dialect::Vue => reader.component(),
        dialect => {
            // The parser reads a `#!` line only where it is the first.
            let start = if source.starts_with('\u{feff}') { 3 } else { 0 };
            reader.script(start..source.len(), dialect.kind());
        }
    }
    reader.facts.place_comments();
    reader.facts
}

/// What the comment `whole` of the parser's `kind` is, and the marks
/// around its text. A comment of HTML is one to the end of its line in a
/// script. One that documents opens with two stars and no more, as `JSDoc`
/// reads it.
pub(crate) fn kept(kind: CommentKind, whole: &str) -> (Kept, (&'static str, &'static str)) {
    match kind {
        CommentKind::Line => (Kept::Line, ("//", "")),
        CommentKind::HtmlOpen => (Kept::Line, ("<!--", "")),
        CommentKind::HtmlClose => (Kept::Line, ("-->", "")),
        _ if whole.starts_with("/**") && !whole.starts_with("/***") && whole != "/**/" => {
            (Kept::Doc, ("/**", "*/"))
        }
        _ => (Kept::Block, ("/*", "*/")),
    }
}

/// The code of a source that nests too deep.
const DEPTH: &str = "nesting-too-deep";
/// The code of any other error.
const SYNTAX: &str = "syntax";

/// What has been read so far, and where the reading is.
struct Reader<'source, 'more> {
    source: &'source str,
    lines: Lines<'source>,
    facts: Facts,
    /// The declaration that is being read.
    within: Option<usize>,
    /// Which names are parameters where the reading is.
    scopes: Scopes,
    /// The byte that the tree counts from.
    base: usize,
    more: &'more mut dyn FnMut(&Program<'_>, usize),
}

impl Reader<'_, '_> {
    /// Reads the part of the source at `bytes`, if it nests no deeper than the
    /// parser may read and the parser makes a tree of it. Answers what is
    /// wrong with it.
    fn part(&mut self, bytes: Range<usize>, kind: SourceType) -> (Vec<Error>, bool) {
        let source = self.source.get(bytes.clone()).unwrap_or_default();
        let safe = match self.safe(source, bytes.start, kind) {
            Ok(safe) => safe,
            Err(error) => return (vec![error], false),
        };
        let arena = Allocator::default();
        let options = ParseOptions {
            allow_return_outside_function: true,
            ..ParseOptions::default()
        };
        let parser = Parser::new(&arena, safe, kind).with_options(options);
        let ParserReturn {
            program,
            diagnostics,
            fatal_error,
            ..
        } = parser.parse();
        self.base = bytes.start;
        let read = !fatal_error && safe == source;
        if read {
            (self.more)(&program, bytes.start);
            self.visit_program(&program);
            self.comments(&program);
        }
        let wrong = diagnostics.iter().map(|error| {
            let place = error.labels.first();
            let place = place.map_or(0..0, |place| {
                let start = place.offset() as usize;
                start..start.saturating_add(place.len() as usize)
            });
            Error {
                code: SYNTAX,
                reason: Reason::Parser(error.to_string()),
                at: self.lines.locate(
                    bytes.start.saturating_add(place.start)..bytes.start.saturating_add(place.end),
                ),
            }
        });
        (wrong.collect(), read)
    }

    /// What the parser may read of `source`, which starts at `base`. That is all
    /// of it, unless something in it ends the parse.
    fn safe<'part>(
        &self,
        source: &'part str,
        base: usize,
        kind: SourceType,
    ) -> Result<&'part str, Error> {
        let (jsx, types) = (kind.is_jsx(), kind.is_typescript());
        match nesting::safe(source, jsx, types, nesting::MOST) {
            Ok(end) => Ok(source.get(..end).unwrap_or(source)),
            Err(at) => Err(Error {
                code: DEPTH,
                reason: Reason::TooDeep,
                at: self
                    .lines
                    .locate(base.saturating_add(at)..base.saturating_add(at)),
            }),
        }
    }

    /// Keeps the comments of `program`, a part read from the base.
    fn comments(&mut self, program: &Program<'_>) {
        for comment in &program.comments {
            let at = self.at(comment.span);
            let source = self.source;
            let whole = at.text(source).unwrap_or_default();
            let (kind, marks) = kept(comment.kind, whole);
            self.facts.comment(kind, whole, marks, at);
        }
    }

    /// The location of `span`.
    fn at(&self, span: Span) -> Location {
        let (start, end) = (span.start as usize, span.end as usize);
        self.lines
            .locate(self.base.saturating_add(start)..self.base.saturating_add(end))
    }

    /// The source at `span`.
    fn written(&self, span: Span) -> &str {
        self.at(span).text(self.source).unwrap_or_default()
    }

    /// Reads what is inside a declaration, and keeps it.
    fn declare(
        &mut self,
        kind: DeclarationKind,
        name: Option<String>,
        span: Span,
        inside: impl FnOnce(&mut Self),
    ) -> usize {
        let at = self.at(span);
        let place = self.facts.declare(kind, name, at, self.within);
        let outer = self.within.replace(place);
        inside(self);
        self.within = outer;
        place
    }

    /// Keeps a string literal.
    fn literal(&mut self, text: Text, place: Place, at: Location) {
        self.facts
            .strings
            .push(place.literal(text, at, self.within));
    }
}
