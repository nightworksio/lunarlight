//! The string literals of PHP.

use php_ast::{Expr, ExprKind, StringPart as Part};

use super::Reader;
use crate::{Piece, Quote, Text};

impl Reader<'_> {
    /// The text `expression` is, where it is a string literal.
    pub(super) fn text(&self, expression: &Expr<'_, '_>) -> Option<Text> {
        let (quote, pieces) = match &expression.kind {
            ExprKind::String(value) => {
                let quote = quote(self.written(expression.span));
                (quote, Piece::some(value.as_bytes()))
            }
            ExprKind::Nowdoc { value, .. } => (Quote::Nowdoc, Piece::some(value.as_bytes())),
            ExprKind::Heredoc { parts, .. } => (Quote::Heredoc, self.pieces(parts)),
            ExprKind::InterpolatedString(parts) => (Quote::Double, self.pieces(parts)),
            ExprKind::ShellExec(parts) => (Quote::Backtick, self.pieces(parts)),
            _ => return None,
        };
        Some(Text { quote, pieces })
    }

    /// The pieces of a literal that may hold expressions.
    fn pieces(&self, parts: &[Part<'_, '_>]) -> Vec<Piece> {
        let pieces = |part| match part {
            &Part::Literal(text) => Piece::some(text.as_bytes()),
            part => self.inserted(part).into_iter().collect(),
        };
        parts.iter().flat_map(pieces).collect()
    }

    /// The piece that stands for the expression `part` is.
    fn inserted(&self, part: &Part<'_, '_>) -> Option<Piece> {
        let Part::Expr(inner) = part else { return None };
        Some(Piece::Expression(self.at(inner.span)))
    }
}

/// The quotes of a literal that holds no expression, as it is `written`: with
/// the `b` before it that PHP reads and ignores, or with none, as the key in
/// `"$row[name]"` is.
fn quote(written: &str) -> Quote {
    match written.trim_start_matches(['b', 'B']).chars().next() {
        Some('\'') => Quote::Single,
        Some('"') => Quote::Double,
        _ => Quote::Bare,
    }
}
