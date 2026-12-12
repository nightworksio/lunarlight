//! A header that carries a credential is written from a `Credential`.
//!
//! `http`'s `Credential` is the one way a token or a key reaches a header:
//! it is checked when it is given, so no request carries one that a client
//! would cut at a line end, send with a second header after it, or trim.
//! A crate that builds such a header's value from the raw secret itself
//! skips that check, and the header goes out as each client happens to
//! send it. So in every core crate and adapter but `http`, whose
//! `Credential` and Basic header are the ways, a header named as one that
//! carries a credential is not given a value built there from a raw
//! secret.
//!
//! A header carries a credential where its name holds a credential's word
//! as the leak rule of [`crate::source`] reads one, its words parted at
//! each `-` too: `Authorization`, `Proxy-Authorization`, `X-Api-Key`,
//! `X-Postmark-Server-Token`, `JOB-TOKEN`. It is written where that name
//! is the first of the arguments of a call to `header`, `replacing`, `add`
//! or `set`, or the first of a tuple, as a list of headers holds it. Its
//! value is built from a raw secret where it holds `SecretText::secret`,
//! `then_secret`, `Secret::new`, `Secret::named` or `Secret::from`, a call
//! of an `expose…` method, or `format!`, outside what a
//! `Credential::<function>(…)` is handed to check, or is a name a `let`
//! before it in the same body bound to such a value.
//!
//! Not seen: a header named by a constant or a variable, a value built
//! from a secret in another function and handed in, a binding made by a
//! pattern rather than a `let`, and a value that a macro writes. A value
//! a crate's own signing writes, such as a signature's `Authorization`, is
//! built in a function of its own and handed in, and passes.

use proc_macro2::{Delimiter, Spacing, TokenTree};

use super::Item;
use crate::source::{Finding, Rule, credential, is_ident, is_punct, line, trees};

/// The calls that write a header, given its name and then its value.
const WRITES: &[&str] = &["header", "replacing", "add", "set"];

/// A name a `let` bound, and what it was bound to.
type Bound = (String, Vec<TokenTree>);

/// Where one crate's shipped items write a header that carries a
/// credential from a raw secret, each once.
pub(super) fn findings(all: &[Item]) -> Vec<Finding> {
    let mut found = Vec::new();
    // An inline module's items are each an item of their own, so the
    // module is not read again through its body.
    for item in all.iter().filter(|item| item.keyword != "mod") {
        let mut lines = Vec::new();
        walk(&item.tokens, false, &[], &mut lines);
        found.extend(lines.into_iter().map(|(line, name)| {
            item.finding_at(line, Rule::Carried, format!(
                "`{name}` carries a credential, and its value is built here from a raw secret; write it from a `lunarlight_http::Credential`, checked when it was given, as `value()` or `under(…)`"
            ))
        }));
    }
    found.sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
    found.dedup();
    found
}

/// Reads one level of tokens. `writes` says whether the level is the
/// arguments of a call that writes a header, or a tuple; `outer` holds
/// what each `let` of the levels around it bound before it.
fn walk(tokens: &[TokenTree], writes: bool, outer: &[Bound], lines: &mut Vec<(usize, String)>) {
    if writes
        && let Some(first) = tokens.first()
        && let Some(name) = header(first)
        && is_punct(tokens.get(1), ',')
        && raw(value(tokens.get(2..).unwrap_or_default()), outer)
    {
        lines.push((line(first), name));
    }
    let mut bound = outer.to_vec();
    for (at, tree) in tokens.iter().enumerate() {
        if is_ident(Some(tree), "let")
            && let Some(binding) = binding(tokens.get(at + 1..).unwrap_or_default())
        {
            bound.push(binding);
        }
        if let TokenTree::Group(inner) = tree {
            let before = at.checked_sub(1).and_then(|before| tokens.get(before));
            let called = matches!(before, Some(TokenTree::Ident(_)));
            let written = inner.delimiter() == Delimiter::Parenthesis
                && (!called || WRITES.iter().any(|name| is_ident(before, name)));
            walk(&trees(inner.stream()), written, &bound, lines);
        }
    }
}

/// The header `tree` names, where it is a string that names one that
/// carries a credential.
fn header(tree: &TokenTree) -> Option<String> {
    let TokenTree::Literal(literal) = tree else {
        return None;
    };
    let written = literal.to_string();
    let name = written.strip_prefix('"')?.strip_suffix('"')?;
    let token = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    (token && credential(&name.replace('-', "_"))).then(|| name.to_owned())
}

/// The tokens of the value that starts `tokens`: up to the comma that ends
/// it, or the end.
fn value(tokens: &[TokenTree]) -> &[TokenTree] {
    let end = tokens
        .iter()
        .position(|tree| is_punct(Some(tree), ','))
        .unwrap_or(tokens.len());
    tokens.get(..end).unwrap_or_default()
}

/// What follows a `let`: the name it binds and what it binds it to, from
/// its `=` to the `;`, where it binds one name, `mut` or not. One that is
/// given no value binds nothing, so a name it shadows is not read either.
fn binding(tokens: &[TokenTree]) -> Option<Bound> {
    let start = usize::from(is_ident(tokens.first(), "mut"));
    let TokenTree::Ident(name) = tokens.get(start)? else {
        return None;
    };
    let bound = tokens
        .iter()
        .take_while(|tree| !is_punct(Some(tree), ';'))
        .skip_while(|tree| {
            !matches!(tree, TokenTree::Punct(punct) if punct.as_char() == '=' && punct.spacing() == Spacing::Alone)
        })
        .skip(1)
        .cloned()
        .collect();
    Some((name.to_string(), bound))
}

/// Whether `value` is built from a raw secret, itself or through the last
/// binding of the one name it is.
fn raw(value: &[TokenTree], bound: &[Bound]) -> bool {
    if let [TokenTree::Ident(name)] = value
        && let Some((_, binding)) = bound.iter().rev().find(|(bound, _)| name == bound)
    {
        return builds(binding);
    }
    builds(value)
}

/// Whether `tokens`, however deep, build a value from a raw secret.
fn builds(tokens: &[TokenTree]) -> bool {
    tokens.iter().enumerate().any(|(at, tree)| match tree {
        TokenTree::Ident(ident) => {
            let name = ident.to_string();
            let path = |owner: &str, items: &[&str]| {
                name == owner
                    && is_punct(tokens.get(at + 1), ':')
                    && is_punct(tokens.get(at + 2), ':')
                    && items.iter().any(|item| is_ident(tokens.get(at + 3), item))
            };
            name == "then_secret"
                || name.starts_with("expose")
                || (name == "format" && is_punct(tokens.get(at + 1), '!'))
                || path("SecretText", &["secret"])
                || path("Secret", &["new", "named", "from"])
        }
        TokenTree::Group(inner) => !checked(tokens, at) && builds(&trees(inner.stream())),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// Whether the group at `at` is what a `Credential::<function>(…)` is
/// handed: a secret it checks, which is no raw one once it is a
/// credential.
fn checked(tokens: &[TokenTree], at: usize) -> bool {
    at.checked_sub(4).is_some_and(|from| {
        is_ident(tokens.get(from), "Credential")
            && is_punct(tokens.get(from + 1), ':')
            && is_punct(tokens.get(from + 2), ':')
    })
}

#[cfg(test)]
mod tests;
