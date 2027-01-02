//! The code inside a string, which is a source of its own to the parser.

use php_lexer::lexer::interpolation_end;
use php_lexer::{Lexer, TokenKind};

use super::{Depth, INSERTED, MOST_BRACKETS};

impl Depth<'_> {
    /// Whether the code inside a string, which is a source of its own to the
    /// parser, nests no deeper than it may.
    pub(super) fn inserted(&mut self, kind: TokenKind, written: &str) -> bool {
        if !matches!(
            kind,
            TokenKind::DoubleQuotedString | TokenKind::BacktickString | TokenKind::Heredoc
        ) {
            return true;
        }
        let outer = self.weight().saturating_add(INSERTED);
        let mut from = 0;
        while let Some(start) = code(written.as_bytes(), from) {
            let end = interpolation_end(written.as_bytes(), start, true);
            let end = end.map_or(written.len(), |after| after.saturating_sub(1));
            let inner = written.get(..end).unwrap_or_default();
            let Some(left) = fits(inner, start.saturating_add(1), outer, self.left) else {
                return false;
            };
            self.left = left;
            from = end;
        }
        true
    }
}

/// Reads `source` as PHP from `start` on, inside what weighs `outer`. Answers
/// how many bytes the parser may be asked to read after it, of those that are
/// `left`, or nothing where it nests deeper than it may.
pub(super) fn fits(source: &str, start: usize, outer: usize, left: usize) -> Option<usize> {
    // Before the tokens, as a string among them makes this call itself.
    if outer > MOST_BRACKETS {
        return None;
    }
    let mut depth = Depth::within(source, outer, left);
    let mut lexer = Lexer::new_at(source, start);
    loop {
        let token = lexer.next_token();
        if token.kind == TokenKind::Eof {
            return Some(depth.left);
        }
        let bytes = token.span.start as usize..token.span.end as usize;
        if !token.kind.is_comment() && !depth.take(token.kind, bytes) {
            return None;
        }
    }
}

/// Where the next brace from `from` on is that opens code inside a string:
/// that of `{$` or of `${`.
fn code(written: &[u8], from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        at = match written.get(at..)? {
            [] => return None,
            [b'{', b'$', ..] => return Some(at),
            [b'$', b'{', ..] => return Some(at.saturating_add(1)),
            [b'\\', ..] => at.saturating_add(2),
            _ => at.saturating_add(1),
        };
    }
}
