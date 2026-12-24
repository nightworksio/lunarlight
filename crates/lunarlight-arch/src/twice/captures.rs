//! The names a format string captures, which are names of the function it
//! is written in as much as those of the code around it.

use proc_macro2::TokenTree;

use super::Names;
use crate::source::{is_ident, is_punct};

/// The macros whose format string is read for the names it captures, each
/// with how many arguments stand before the format string: none in
/// `format!("{a}")`, the writer in `write!(to, "{a}")`, the condition in
/// `assert!(held, "{a}")` and both sides in `assert_eq!(one, other, "{a}")`.
///
/// The format string is the first string literal that is an argument
/// whole with at least so many commas before it. A comma of a turbofish,
/// `collect::<Map<_, _>>()`, counts as one of the macro's, which the
/// tokens do not tell apart: `assert_eq!(a::<B, C>(), "{b}")` reads its
/// second side as a format string. The names captured there are then
/// written as places, and two functions that differ in nothing but such a
/// name are taken for copies, which they all but are.
pub const FORMATS: &[(&str, usize)] = &[
    ("format", 0),
    ("format_args", 0),
    ("print", 0),
    ("println", 0),
    ("eprint", 0),
    ("eprintln", 0),
    ("panic", 0),
    ("unreachable", 0),
    ("todo", 0),
    ("unimplemented", 0),
    ("write", 1),
    ("writeln", 1),
    ("assert", 1),
    ("debug_assert", 1),
    ("assert_eq", 2),
    ("assert_ne", 2),
    ("debug_assert_eq", 2),
    ("debug_assert_ne", 2),
];

/// Where the format string is among `arguments`, the tokens of the group
/// at `tokens[at]`, if a macro of [`FORMATS`] is handed them: the first
/// string literal that is an argument whole, with as many commas ahead of
/// it as the macro has arguments before its format string, or more.
pub(super) fn format_string(
    tokens: &[TokenTree],
    at: usize,
    arguments: &[TokenTree],
) -> Option<usize> {
    let before = formats(tokens, at)?;
    let mut commas = 0_usize;
    arguments.iter().enumerate().position(|(here, tree)| {
        if is_punct(Some(tree), ',') {
            commas = commas.saturating_add(1);
        }
        // A raw string begins with `r`, and no other literal does.
        let string =
            matches!(tree, TokenTree::Literal(_)) && tree.to_string().starts_with(['"', 'r']);
        let first = here
            .checked_sub(1)
            .is_none_or(|ahead| is_punct(arguments.get(ahead), ','));
        let last = arguments
            .get(here.saturating_add(1))
            .is_none_or(|after| is_punct(Some(after), ','));
        string && first && last && commas >= before
    })
}

/// How many arguments the macro called at `tokens[at]`, the group of what
/// it is handed, has before its format string, if it is one of
/// [`FORMATS`]: `format ! ( … )`, by whatever path it is named.
fn formats(tokens: &[TokenTree], at: usize) -> Option<usize> {
    let bang = at.checked_sub(1)?;
    let name = tokens.get(bang.checked_sub(1)?)?;
    if !is_punct(tokens.get(bang), '!') {
        return None;
    }
    FORMATS
        .iter()
        .find(|(known, _)| is_ident(Some(name), known))
        .map(|(_, before)| *before)
}

/// A format string as it is written, with each name it captures that the
/// function binds written as its place. `{{` is a brace and captures
/// nothing, and the brace of an escape, `\u{e9}`, is the escape's own,
/// which a raw string has none of.
pub(super) fn captures(literal: &str, names: &mut Names<'_>) -> String {
    let escapes = !literal.starts_with('r');
    let mut written = String::new();
    let mut characters = literal.chars().peekable();
    while let Some(character) = characters.next() {
        written.push(character);
        match character {
            '\\' if escapes => {
                // What an escape is written with is its own, and so is the
                // brace that opens the digits of `\u{e9}`.
                let escaped = characters.next();
                written.extend(escaped);
                if escaped == Some('u') {
                    written.extend(characters.next());
                }
            }
            '{' if characters.peek() == Some(&'{') => written.extend(characters.next()),
            '{' => {
                let argument: String = characters
                    .by_ref()
                    .take_while(|next| *next != '}')
                    .collect();
                written.push_str(&argument_of(&argument, names));
                written.push('}');
            }
            _ => {}
        }
    }
    written
}

/// What stands between the braces of a format string's argument, `name`
/// or `name:spec`, with the name written as its place where the function
/// binds it, and so each name of the spec that a `$` follows: the width of
/// `{name:>width$}` and the precision of `{name:.digits$}`.
fn argument_of(argument: &str, names: &mut Names<'_>) -> String {
    let Some((name, spec)) = argument.split_once(':') else {
        return names.captured(argument);
    };
    let mut written = names.captured(name);
    written.push(':');
    let mut counts: Vec<&str> = spec.split('$').collect();
    let after = counts.pop().unwrap_or_default();
    for count in counts {
        // A count's name ends at its `$` and begins after the fill, the
        // alignment and the flags, of which `0` is one a name cannot
        // begin with.
        let ahead = count.trim_end_matches(|part: char| part.is_alphanumeric() || part == '_');
        let named = count.strip_prefix(ahead).unwrap_or_default();
        let name = named.trim_start_matches(|part: char| part.is_ascii_digit());
        written.push_str(ahead);
        written.push_str(named.strip_suffix(name).unwrap_or_default());
        written.push_str(&names.captured(name));
        written.push('$');
    }
    written.push_str(after);
    written
}

#[cfg(test)]
mod tests;
