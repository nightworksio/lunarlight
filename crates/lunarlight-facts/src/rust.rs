//! Reading Rust.

mod binding;
mod comments;
mod declaration;
mod depth;
mod expression;
mod format;
mod parameters;
mod recovery;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use proc_macro2::{Span, TokenStream};

use crate::place::Place;
use crate::scope::Scopes;
use crate::{DeclarationKind, Error, Facts, Lines, Location, Reason, Text};

/// The tree and its tokens, for a caller of [`tree`] to name their types.
/// Another version of them is a breaking change here.
pub use {proc_macro2, syn};

/// The facts of a Rust source.
///
/// A file with syntax errors answers with what could be read and the errors.
/// What a macro is given is read where it is a list of expressions, and gives
/// its string literals where it is not. Rust throws nothing.
///
/// The parser keeps the text of every source it reads, for as long as the
/// thread lives. A program that reads without end, such as a daemon or a
/// language server, calls [`forget`] now and then.
#[must_use]
pub fn read(source: &str) -> Facts {
    let text = plain(source);
    let mut reader = Reader {
        source: &text,
        lines: Lines::new(source),
        facts: Facts::default(),
        within: None,
        scopes: Scopes::default(),
        base: 0,
        given: 0,
    };
    reader.recovered();
    for comment in comments::comments(&text) {
        let whole = text.get(comment.bytes.clone()).unwrap_or_default();
        let at = reader.lines.locate(comment.bytes);
        reader.facts.comment(comment.kind, whole, comment.marks, at);
    }
    reader.facts.place_comments();
    reader.facts
}

/// Lets go of the text of every source read on this thread.
///
/// The parser keeps it so that a token can point into it, and [`read`]
/// answers with byte offsets alone, so nothing it answered points there.
/// A [`tree`] does: the places of the tokens of one made on this thread
/// before the call are lost, and asking for them answers wrong or panics,
/// so a program calls this when it holds no tree. That is why `read` does
/// not call it itself.
///
/// # Panics
///
/// Inside a procedural macro, where the compiler keeps the text and the
/// parser cannot let it go.
pub fn forget() {
    proc_macro2::extra::invalidate_current_thread_spans();
}

/// The syntax tree of a Rust source, for what the facts leave out.
///
/// # Errors
///
/// Where the source has a syntax error, or nests too deep to be read.
pub fn tree(source: &str) -> Result<syn::File, Error> {
    let lines = Lines::new(source);
    let wrong = |code, reason, span: Span| Error {
        code,
        reason,
        at: lines.locate(span.byte_range()),
    };
    let tokens: TokenStream = plain(source)
        .parse()
        .map_err(|error: proc_macro2::LexError| {
            wrong(TOKEN, Reason::parser(&error), error.span())
        })?;
    if let Some(span) = depth::too_deep(tokens.clone(), depth::MOST) {
        return Err(wrong(DEPTH, Reason::TooDeep, span));
    }
    syn::parse2(tokens).map_err(|error| wrong(SYNTAX, Reason::parser(&error), error.span()))
}

/// The code of a source that is not made of tokens.
const TOKEN: &str = "unreadable-token";
/// The code of a source that nests too deep.
const DEPTH: &str = "nesting-too-deep";
/// The code of any other error.
const SYNTAX: &str = "syntax";

/// `source` with spaces for what may stand before its first token, so that
/// every token is where it is. `syn` takes a byte order mark away, and then
/// every place is three bytes off; a line that names an interpreter is no Rust
/// at all.
fn plain(source: &str) -> Cow<'_, str> {
    let code = source.trim_start_matches('\u{feff}');
    let code = match code.strip_prefix("#!") {
        Some(line) if !line.trim_start().starts_with('[') => line
            .find('\n')
            .and_then(|end| line.get(end..))
            .unwrap_or_default(),
        _ => code,
    };
    match source.len().saturating_sub(code.len()) {
        0 => source.into(),
        before => format!("{:before$}{code}", "").into(),
    }
}

/// What has been read so far, and where the reading is.
struct Reader<'source> {
    source: &'source str,
    lines: Lines<'source>,
    facts: Facts,
    /// The declaration that is being read.
    within: Option<usize>,
    /// Which names are parameters where the reading is.
    scopes: Scopes,
    /// Where the part starts that is being read, when the source is read in
    /// parts.
    base: usize,
    /// How many macros the reading is inside.
    given: u32,
}

impl Reader<'_> {
    /// The location of `span`.
    fn at(&self, span: Span) -> Location {
        let bytes = span.byte_range();
        self.lines
            .locate(self.base.saturating_add(bytes.start)..self.base.saturating_add(bytes.end))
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
    fn literal(&mut self, text: Text, place: Place, span: Span) {
        let at = self.at(span);
        self.facts
            .strings
            .push(place.literal(text, at, self.within));
    }
}
