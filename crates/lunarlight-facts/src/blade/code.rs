//! Where the PHP in a template ends.
//!
//! The arguments of a directive are PHP, and so is what says where they end:
//! a bracket or a quote in a string or in a comment is text. PHP's own tokens
//! tell the two apart, as they do for Blade, and so do they in a block of PHP.

use std::ops::Range;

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

/// Whether a block of PHP starts at the head of `rest`, as PHP finds one:
/// `<?=`, or `<?php` in any case with a blank or nothing after it.
///
/// `<?` alone is one only where the server's `short_open_tag` says so, which
/// no template tells, so it is text.
pub(super) fn opens(rest: &str) -> bool {
    let named = rest.get(..5);
    let after = rest.as_bytes().get(5);
    rest.starts_with("<?=")
        || (named.is_some_and(|named| named.eq_ignore_ascii_case("<?php"))
            && after.is_none_or(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')))
}

/// The byte after the `?>` that closes the block of PHP at `at`. One in a
/// string or in `/* … */` closes nothing.
pub(super) fn closed(source: &str, at: usize) -> Option<usize> {
    let echoes = source.get(at..).is_some_and(|rest| rest.starts_with("<?="));
    let start = at.saturating_add(if echoes { 3 } else { 5 });
    let mut lexer = Lexer::new_at(source, start);
    // A token is a byte at least, so there are no more of them than bytes.
    let close = (start..source.len())
        .map_while(|_| Some(lexer.next_token()).filter(|token| token.kind != TokenKind::Eof))
        .find(|token| token.kind == TokenKind::CloseTag)?;
    // The line end after it is in the token too.
    Some((close.span.start as usize).saturating_add(2))
}

/// The code between the tags of the block of PHP at `block`, and how PHP writes
/// it without the tag it has: what `<?=` opens is an `echo`.
pub(super) fn inside(source: &str, block: Range<usize>) -> (Range<usize>, &'static str) {
    let echoes = source.get(block.clone());
    let (open, written) = if echoes.is_some_and(|block| block.starts_with("<?=")) {
        ("<?=".len(), "echo ")
    } else {
        ("<?php".len(), "")
    };
    let close = if closed(source, block.start).is_some() {
        2
    } else {
        0
    };
    let start = block.start.saturating_add(open);
    (start..block.end.saturating_sub(close).max(start), written)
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
pub(super) fn tokens(source: &str, from: usize) -> impl Iterator<Item = (TokenKind, usize)> {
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
