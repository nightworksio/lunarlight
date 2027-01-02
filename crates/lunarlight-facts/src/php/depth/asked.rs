//! Whether the parser takes a piece of a source, read by itself.
//!
//! The parser says something of every source that PHP refuses, and whether it
//! had to guess how to go on, so a piece it made no guess in is right. What is
//! in a method may name its class, yield and return, so a piece is read in
//! one, but for what stands outside them all. Every token of a piece has been
//! weighed by then, so a piece nests no deeper than a source may, but for the
//! few levels of what it is put in.

use php_lexer::TokenKind;
use php_rs_parser::diagnostics::ParseError;
use php_rs_parser::{ParseOptions, bumpalo::Bump, parse_arena_with};

use super::head::{Start, declares_class};

/// What a word that may be a name is in.
#[derive(Clone, Copy)]
pub(super) enum Around {
    Statement,
    /// The `case` or the `default` of a `switch`.
    Case,
    /// The names that a `use` brings in.
    Import,
    Attribute,
    /// The arms of a `match`.
    Arms,
    /// The members of a class.
    Members,
    /// What a class takes of its traits.
    Traits,
    /// The hooks of a property.
    Hooks,
}

/// Whether `code` is right. What PHP reads and then refuses, as a second
/// parameter of one name, is right here: the parser goes on after it as if it
/// had said nothing, and a piece may be refused for what it is put in.
///
/// The parser keeps the first hundred things it has to say. Where it had more,
/// the one that matters may be lost, so such a piece is not taken for right,
/// even if none of them mattered. That only weighs more.
fn right(code: &str) -> bool {
    let arena = Bump::new();
    let options = ParseOptions::default().source_map(false);
    let source = format!("<?php {code}");
    let read = parse_arena_with(&arena, &source, &options);
    let mut errors = read.errors.iter();
    !read.errors_truncated && !errors.any(ParseError::leaves_ast_incomplete)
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

/// Whether the last word of `code`, which is `around` it, is a name there,
/// where `ends` closes what is open. At most the bytes that are `left` are
/// read for that, and are taken from it.
pub(super) fn name(code: [&str; 2], ends: &str, around: Around, left: &mut usize) -> bool {
    let [code, after] = code;
    // Each way to go on after the word, with each of these at the end. A
    // piece is not put together before its length is taken from what is left.
    let mut any = |ways: &[&str], tails: &[&str], reads: fn(&str) -> bool| {
        ways.iter().any(|way| {
            let mut tails = tails.iter();
            tails.any(|tail| {
                let parts = [code, after, way, ends, tail];
                let length: usize = parts.iter().map(|part| part.len()).sum();
                let Some(rest) = left.checked_sub(length) else {
                    return false;
                };
                *left = rest;
                reads(&parts.concat())
            })
        })
    };
    match around {
        Around::Import => any(&[""], &[";"], right),
        Around::Statement => {
            any(&[""], &[";", " {}"], right)
                || any(
                    &["", " $a", " as $a", ";;"],
                    &[";", " {}", " {};", " => 1;", " = 1;"],
                    right_in_a_method,
                )
        }
        Around::Case => any(&[""], &[":"], |code| {
            right_in_a_method(&format!("switch (1) {{ {code} }}"))
        }),
        Around::Attribute => any(&[""], &[" function a() {}"], right_in_a_method),
        Around::Arms => any(&[""], &["", " => 1"], |code| {
            right_in_a_method(&format!("$a = match (1) {{ {code} }};"))
        }),
        Around::Members => {
            any(&["", " $a"], &[";", " = A;", " {}"], |code| {
                right(&format!("class A extends B {{ {code} }}"))
            }) || any(&[""], &[";", " as a;"], |code| {
                right(&format!("class A {{ use B {{ {code} }} }}"))
            }) || any(&[""], &[";", " = A;"], |code| {
                right(&format!("enum A: int {{ {code} }}"))
            })
        }
        Around::Traits => any(&[""], &[""], |code| right(&format!("class A {{ {code} }}"))),
        Around::Hooks => any(&[""], &[";", " {}"], |code| {
            right(&format!("class A {{ public $a {{ {code} }} }}"))
        }),
    }
}
