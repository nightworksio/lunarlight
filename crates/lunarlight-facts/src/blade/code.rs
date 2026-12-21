//! Where the PHP in a template ends.
//!
//! The arguments of a directive are PHP, and so is what says where they end:
//! a bracket or a quote in a string or in a comment is text. PHP's own tokens
//! tell the two apart, as they do for Blade.

use php_lexer::{Lexer, TokenKind};

/// The byte of the `)` that closes the `(` at `open`.
pub(super) fn closing(source: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    tokens(source, open)
        .find(|(kind, _)| match kind {
            TokenKind::LeftParen => {
                depth = depth.saturating_add(1);
                false
            }
            TokenKind::RightParen => {
                depth = depth.saturating_sub(1);
                depth == 0
            }
            _ => false,
        })
        .map(|(_, at)| at)
}

/// Where the `as` is in the `list as item` of a loop, which starts at `from`
/// and runs to the end of `source`. A property or a constant may have its
/// name, and one in brackets is another loop's.
pub(super) fn each(source: &str, from: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut named = false;
    tokens(source, from)
        .find(|(kind, _)| {
            let member = std::mem::replace(
                &mut named,
                matches!(
                    kind,
                    TokenKind::Arrow | TokenKind::NullsafeArrow | TokenKind::DoubleColon
                ),
            );
            match kind {
                TokenKind::LeftParen | TokenKind::LeftBracket | TokenKind::HashBracket => {
                    depth = depth.saturating_add(1);
                }
                TokenKind::RightParen | TokenKind::RightBracket => {
                    depth = depth.saturating_sub(1);
                }
                _ => {}
            }
            *kind == TokenKind::As && depth == 0 && !member
        })
        .map(|(_, at)| at)
}

/// The tokens of the PHP that starts at `from`, each with where it starts,
/// and no comment.
///
/// `?>` ends a line comment and is read over: Blade writes arguments between
/// tags of its own, so what follows one in them is still PHP to a reader that
/// looks for their end.
fn tokens(source: &str, from: usize) -> impl Iterator<Item = (TokenKind, usize)> {
    let mut lexer = Lexer::new_at(source, from);
    std::iter::from_fn(move || {
        loop {
            let token = lexer.next_token();
            match token.kind {
                TokenKind::Eof => return None,
                TokenKind::CloseTag => {
                    lexer = Lexer::new_at(source, token.span.end as usize);
                }
                kind if kind.is_comment() => {}
                kind => return Some((kind, token.span.start as usize)),
            }
        }
    })
}
