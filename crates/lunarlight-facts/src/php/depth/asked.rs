//! Whether the parser takes a piece of a source, read by itself.
//!
//! The parser says something of every source that PHP refuses, so a piece it
//! says nothing of is right. What is in a method may name its class, yield
//! and return, so a piece is read in one, but for what stands outside them
//! all. Nothing here nests deeper than its tokens were weighed.

use php_lexer::TokenKind;
use php_rs_parser::{ParseOptions, bumpalo::Bump, parse_arena_with};

use super::head::{Start, declares_class};

/// What a word that may be a name is in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Around {
    Statement,
    Attribute,
    /// The arms of a `match`.
    Arms,
}

/// Whether `code` is right.
fn right(code: &str) -> bool {
    let arena = Bump::new();
    let options = ParseOptions::default().source_map(false);
    let source = format!("<?php {code}");
    parse_arena_with(&arena, &source, &options)
        .errors
        .is_empty()
}

/// Whether `code` is right in a method.
fn right_in_a_method(code: &str) -> bool {
    right(&format!(
        "class A extends B {{ function c() {{ {code} }} }}"
    ))
}

/// Whether `head`, which begins as `start` says, comes to its `{`, or to the
/// `:` of a `switch` with no braces where it is `plain`.
pub(super) fn head(start: Start, head: &str, plain: bool) -> bool {
    let code = match start.word {
        TokenKind::Class if !start.declares => format!("new {head} {{}};"),
        word if declares_class(word) => return right(&format!("{head} {{}}")),
        TokenKind::Function if !start.declares => format!("$a = {head} {{}};"),
        TokenKind::Match_ => format!("$a = {head} {{}};"),
        TokenKind::Catch | TokenKind::Finally => format!("try {{}} {head} {{}}"),
        TokenKind::Try => format!("{head} {{}} finally {{}}"),
        _ if plain => format!("{head}: endswitch;"),
        _ => format!("{head} {{}}"),
    };
    right_in_a_method(&code)
}

/// Whether the last word of `code`, which is `around` it, is a name there.
/// What is open in `code` is closed again, and the word may be the first part
/// of a name that is `parted`.
pub(super) fn name(code: &str, around: Around, parted: bool) -> bool {
    match around {
        Around::Statement => {
            let statement = format!("{code};");
            right(&statement)
                || right_in_a_method(&statement)
                || (parted && right(&format!("{code} {{}}")))
        }
        Around::Attribute => right_in_a_method(&format!("{code} function a() {{}}")),
        Around::Arms => ["", " => 1"]
            .iter()
            .any(|rest| right_in_a_method(&format!("$a = match (1) {{ {code}{rest} }};"))),
    }
}
