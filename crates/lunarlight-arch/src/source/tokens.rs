//! A source's tokens, as the rules walk them: an attribute, an item and a
//! type, each found where it begins and ends.

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// The keywords an item starts with. `#[cfg(test)]` marks test code only on
/// an item: on an expression or a match arm it does not say where the test
/// code ends, so what follows it is judged as shipped code.
const ITEM_KEYWORDS: &[&str] = &[
    "async",
    "const",
    "enum",
    "extern",
    "fn",
    "impl",
    "macro_rules",
    "mod",
    "static",
    "struct",
    "trait",
    "type",
    "union",
    "unsafe",
    "use",
];

/// The words Rust reserves, which a raw identifier, `r#type`, is written
/// to use as a name. Any other identifier written raw is the plain one.
const KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
    "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// An attribute: `#[…]` or `#![…]`.
pub(crate) struct Attribute {
    /// Whether it is written `#![…]`, and so applies to what encloses it.
    pub(crate) inner: bool,
    /// What is between the brackets.
    pub(crate) body: Vec<TokenTree>,
    /// The index of the token after it.
    pub(crate) next: usize,
    /// The line its `#` is on.
    pub(crate) line: usize,
}

impl Attribute {
    pub(crate) fn at(tokens: &[TokenTree], at: usize) -> Option<Self> {
        let hash = tokens.get(at)?;
        if !is_punct(Some(hash), '#') {
            return None;
        }
        let inner = is_punct(tokens.get(at + 1), '!');
        let bracket = at + 1 + usize::from(inner);
        let body = group(tokens.get(bracket), Delimiter::Bracket)?;
        Some(Self {
            inner,
            body,
            next: bracket + 1,
            line: line(hash),
        })
    }

    /// The test code this attribute of `tokens` marks, and the index
    /// reading goes on at after it: the item it is on, with what else is
    /// written before the item, or all that follows it where it is an
    /// inner one. `None` where it marks none: it is no `cfg` that asks
    /// for `test`, or what it is on is no item, which does not say where
    /// the test code ends.
    ///
    /// Every rule that reads test code apart from shipped code reads it
    /// here, so all of them draw the line at one place.
    pub(crate) fn tested<'a>(&self, tokens: &'a [TokenTree]) -> Option<(&'a [TokenTree], usize)> {
        if !is_cfg_test(&self.body) {
            return None;
        }
        let end = if self.inner {
            tokens.len()
        } else {
            item_end(tokens, self.next)?
        };
        Some((tokens.get(self.next..end).unwrap_or_default(), end))
    }
}

pub(crate) fn trees(stream: TokenStream) -> Vec<TokenTree> {
    stream.into_iter().collect()
}

pub(crate) fn line(tree: &TokenTree) -> usize {
    tree.span().start().line
}

/// Whether `tree` is the identifier `name`, written plain or raw:
/// `r#unwrap` is `unwrap`. A raw identifier is never the keyword it
/// spells, so `r#type` is not `type`.
pub(crate) fn is_ident(tree: Option<&TokenTree>, name: &str) -> bool {
    matches!(tree, Some(TokenTree::Ident(ident)) if identifier(&ident.to_string()) == name)
}

/// The identifier `written` names: `r#name` is `name`, unless `name` is a
/// keyword, which a raw identifier is written to not be.
pub(crate) fn identifier(written: &str) -> &str {
    match written.strip_prefix("r#") {
        Some(name) if !KEYWORDS.contains(&name) => name,
        _ => written,
    }
}

/// Whether the token at `at` starts what a `const` or a `static` item
/// declares, `const NAME: …` or `static NAME: …`, all of which the
/// compiler evaluates as it builds. A `const` parameter, `<const N: usize>`
/// or `, const N: usize`, is no item, nor is the `static` of a lifetime.
pub(super) fn declares_constant(tokens: &[TokenTree], at: usize) -> bool {
    let previous = at.checked_sub(1).and_then(|before| tokens.get(before));
    let keyword = is_ident(tokens.get(at), "const") || is_ident(tokens.get(at), "static");
    let item = !is_punct(previous, '<') && !is_punct(previous, ',') && !is_punct(previous, '\'');
    keyword && item && lone_colon(tokens.get(at + 2))
}

pub(crate) fn is_punct(tree: Option<&TokenTree>, character: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == character)
}

/// A `:` that is not half of a `::`.
pub(super) fn lone_colon(tree: Option<&TokenTree>) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == ':' && punct.spacing() == Spacing::Alone)
}

/// The tokens inside `tree`, when it is a group of the given delimiter.
pub(crate) fn group(tree: Option<&TokenTree>, delimiter: Delimiter) -> Option<Vec<TokenTree>> {
    match tree {
        Some(TokenTree::Group(inner)) if inner.delimiter() == delimiter => {
            Some(trees(inner.stream()))
        }
        _ => None,
    }
}

/// Whether an attribute's body suppresses a lint: `allow(…)`, `expect(…)`,
/// or a `cfg_attr` that applies either.
pub(super) fn suppresses(body: &[TokenTree]) -> bool {
    let first = body.first();
    if is_ident(first, "allow") || is_ident(first, "expect") {
        return true;
    }
    is_ident(first, "cfg_attr")
        && group(body.get(1), Delimiter::Parenthesis).is_some_and(|inner| {
            inner
                .split(|tree| is_punct(Some(tree), ','))
                .skip(1)
                .any(suppresses)
        })
}

/// Whether an attribute's body is a `cfg` that holds in a test build
/// alone: `cfg(test)`, or `cfg(all(…))` with `test` among what it asks.
fn is_cfg_test(body: &[TokenTree]) -> bool {
    body.len() == 2
        && is_ident(body.first(), "cfg")
        && group(body.get(1), Delimiter::Parenthesis).is_some_and(|inner| needs_test(&inner))
}

/// Whether a `cfg` predicate holds only where `test` does: `test` itself,
/// or an `all(…)` one of whose parts does. An `any(…)` or a `not(…)` holds
/// without it.
fn needs_test(predicate: &[TokenTree]) -> bool {
    match predicate {
        [only] => is_ident(Some(only), "test"),
        [all, parts] if is_ident(Some(all), "all") => group(Some(parts), Delimiter::Parenthesis)
            .is_some_and(|parts| {
                parts
                    .split(|tree| is_punct(Some(tree), ','))
                    .any(needs_test)
            }),
        _ => false,
    }
}

/// The names an attribute derives, wherever in it `derive(…)` is written.
pub(super) fn derived(body: &[TokenTree]) -> Vec<String> {
    let mut names = Vec::new();
    for (at, tree) in body.iter().enumerate() {
        let Some(inner) = group(Some(tree), Delimiter::Parenthesis) else {
            continue;
        };
        if is_ident(
            at.checked_sub(1).and_then(|before| body.get(before)),
            "derive",
        ) {
            names.extend(
                inner
                    .iter()
                    .filter(|tree| matches!(tree, TokenTree::Ident(_)))
                    .map(ToString::to_string),
            );
        } else {
            names.extend(derived(&inner));
        }
    }
    names
}

/// The index after an item's further attributes and its visibility. Each
/// attribute is two tokens at least, so the tokens bound the turns, as in
/// `Scanner::level`.
pub(crate) fn after_prelude(tokens: &[TokenTree], from: usize) -> usize {
    let mut at = from;
    for _ in 0..tokens.len() {
        let Some(attribute) = Attribute::at(tokens, at) else {
            break;
        };
        at = attribute.next;
    }
    if is_ident(tokens.get(at), "pub") {
        at += 1;
        if group(tokens.get(at), Delimiter::Parenthesis).is_some() {
            at += 1;
        }
    }
    at
}

/// The index after the item that starts at `from`: after its body, or after
/// the `;` that ends it. `None` when what starts there is not an item.
pub(crate) fn item_end(tokens: &[TokenTree], from: usize) -> Option<usize> {
    let start = after_prelude(tokens, from);
    let keyword = tokens.get(start)?;
    if !ITEM_KEYWORDS
        .iter()
        .any(|word| is_ident(Some(keyword), word))
    {
        return None;
    }
    let rest = tokens.get(start..).unwrap_or_default();
    let length = rest
        .iter()
        .position(|tree| is_punct(Some(tree), ';') || group(Some(tree), Delimiter::Brace).is_some())
        .map_or(rest.len(), |last| last + 1);
    Some(start + length)
}

/// The name of the module an item declares without a body: `mod name;`.
pub(super) fn declared_module(item: &[TokenTree]) -> Option<String> {
    let start = after_prelude(item, 0);
    let declared = is_ident(item.get(start), "mod") && is_punct(item.get(start + 2), ';');
    match item.get(start + 1) {
        Some(TokenTree::Ident(name)) if declared => Some(name.to_string()),
        _ => None,
    }
}

/// A reading of tokens that knows whether it is within `<…>`, which are no
/// group of their own. The `>` of a `->` closes nothing.
#[derive(Debug, Default)]
pub(crate) struct Angles {
    depth: usize,
    dash: bool,
}

impl Angles {
    /// Takes the next token, and answers whether it is outside every `<…>`.
    /// A bracket is a part of what it opens or closes.
    pub(crate) fn outside(&mut self, tree: &TokenTree) -> bool {
        let opens = is_punct(Some(tree), '<');
        let closes = is_punct(Some(tree), '>') && !self.dash;
        let outside = self.depth == 0 && !opens;
        if opens {
            self.depth = self.depth.saturating_add(1);
        } else if closes {
            self.depth = self.depth.saturating_sub(1);
        }
        self.dash = is_punct(Some(tree), '-');
        outside
    }
}

/// The index of the comma that ends the type starting at `from`, or the end
/// of the tokens. A comma between `<` and `>` belongs to the type.
pub(super) fn type_end(tokens: &[TokenTree], from: usize) -> usize {
    let mut angles = Angles::default();
    tokens
        .iter()
        .enumerate()
        .skip(from)
        .find(|&(_, tree)| angles.outside(tree) && is_punct(Some(tree), ','))
        .map_or_else(|| tokens.len().max(from), |(at, _)| at)
}

/// The parts of a list, as the inputs of a function or the fields of a
/// struct are: what stands between the commas of its own level. None is
/// empty, so a comma at the end opens no part.
pub(crate) fn parts(tokens: &[TokenTree]) -> Vec<&[TokenTree]> {
    let mut parts = Vec::new();
    let mut rest = Some(tokens);
    while let Some(tokens) = rest {
        let end = type_end(tokens, 0);
        parts.extend(tokens.get(..end).filter(|part| !part.is_empty()));
        rest = tokens.get(end + 1..);
    }
    parts
}

/// The tokens with each group's own in its place, without its delimiters.
pub(crate) fn flat(tokens: &[TokenTree]) -> Vec<TokenTree> {
    tokens
        .iter()
        .flat_map(|tree| match tree {
            TokenTree::Group(inner) => flat(&trees(inner.stream())),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => {
                vec![tree.clone()]
            }
        })
        .collect()
}
