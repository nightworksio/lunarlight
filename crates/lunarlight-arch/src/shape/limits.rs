//! What a caller may set is held to one shape in every component, so a
//! user who has set one reader's bounds can set every other's without
//! looking them up.
//!
//! A public struct named `Limits` keeps each bound in a private field. It
//! has `new()`, which takes nothing and gives the reader's own limits, and
//! `Default`, which gives the same. Each bound that is a count is set by a
//! method named after it, which takes the limits and the bound and answers
//! new limits, and is answered by a method named `most_` and the setter's
//! name, which takes the limits alone. A method that takes the limits alone
//! and answers a count answers one of the bounds, so it is named so.
//!
//! What a binding hands over by name, as `set`, `limit` and `NoSuchLimit`
//! take it, is no part of the shape, and a setter of something other than a
//! count, such as the options of another reader, is answered by a method
//! named as its type, and not by a `most_`.

use proc_macro2::{Delimiter, TokenTree};

use crate::source::{Finding, Rule, group, is_ident, is_punct, line};

use super::{Implemented, Item, fields, implemented, written};

/// The name of the struct the rule holds.
const LIMITS: &str = "Limits";

/// The types a count is written as.
const COUNTS: &[&str] = &["usize", "u64", "u32", "u16", "u8"];

/// What a public method of `Limits` is, by its signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    /// It takes the limits and one count, and answers `Self`.
    Sets,
    /// It takes the limits alone, and answers a count, or a count that may
    /// be missing.
    Answers,
    /// It takes nothing, and is called `new`.
    New,
    /// Anything else, which the rule passes over.
    Other,
}

/// Every place a public `Limits` among one crate's shipped items is not of
/// the one shape.
///
/// Not seen: a `Limits` whose methods a macro writes, an `impl` in another
/// crate, and two structs of the name in one crate, whose methods are read
/// together.
pub(super) fn findings(all: &[Item]) -> Vec<Finding> {
    let impls: Vec<Implemented> = all
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(implemented)
        .filter(|implemented| implemented.self_name == LIMITS)
        .collect();
    let methods: Vec<&Item> = impls
        .iter()
        .filter(|implemented| implemented.trait_name.is_none())
        .flat_map(|implemented| &implemented.body)
        .filter(|item| item.keyword == "fn" && item.public)
        .collect();
    let mut found = Vec::new();
    for item in all
        .iter()
        .filter(|item| item.keyword == "struct" && item.public && item.name == LIMITS)
    {
        for tree in fields(item)
            .iter()
            .filter(|tree| is_ident(Some(tree), "pub"))
        {
            found.push(item.finding_at(line(tree), Rule::Limits, "`Limits` has a public field; keep each bound private, set by a method named after it and answered by its `most_`".to_owned()));
        }
        if !methods.iter().any(|method| kind(method) == Method::New) {
            found.push(item.finding(Rule::Limits, "`Limits` has no `new()` that takes nothing; give the reader's own limits from it, as every `Limits` does".to_owned()));
        }
        if !impls
            .iter()
            .any(|implemented| implemented.trait_name.as_deref() == Some("Default"))
        {
            found.push(item.finding(
                Rule::Limits,
                "`Limits` has no `Default`; give what `new()` gives from it".to_owned(),
            ));
        }
    }
    let named = |name: &str, wanted: Method| {
        methods
            .iter()
            .any(|method| method.name == name && kind(method) == wanted)
    };
    for method in &methods {
        let name = &method.name;
        match kind(method) {
            Method::Sets if !named(&format!("most_{name}"), Method::Answers) => {
                found.push(method.finding(Rule::Limits, format!(
                    "`Limits::{name}` sets a bound that no `most_{name}()` answers; answer each bound with `most_` and the name of its setter"
                )));
            }
            Method::Answers
                if !name
                    .strip_prefix("most_")
                    .is_some_and(|set| named(set, Method::Sets)) =>
            {
                found.push(method.finding(Rule::Limits, format!(
                    "`Limits::{name}` answers a bound that is not named `most_` and the name of the method that sets it; name it so"
                )));
            }
            _ => {}
        }
    }
    found
}

/// What `method` is, by what it takes and what it answers.
fn kind(method: &Item) -> Method {
    let Some(inputs) = method
        .tokens
        .iter()
        .find_map(|tree| group(Some(tree), Delimiter::Parenthesis))
    else {
        return Method::Other;
    };
    let inputs = split(&inputs);
    let answer = answered(method);
    let receiver = inputs
        .first()
        .is_some_and(|first| is_ident(first.last(), "self"));
    match inputs.as_slice() {
        [] if method.name == "new" => Method::New,
        [_, bound] if receiver && answer == ["Self"] && is_count(&after_colon(bound)) => {
            Method::Sets
        }
        [_] if receiver && answers_a_count(&answer) => Method::Answers,
        _ => Method::Other,
    }
}

/// The inputs of a function, each its tokens, split at the commas of their
/// own level. A comma at the end opens no input.
pub(super) fn split(inputs: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let mut split = vec![Vec::new()];
    let mut depth = 0_usize;
    for tree in inputs {
        match tree {
            TokenTree::Punct(punct) if punct.as_char() == '<' => depth += 1,
            TokenTree::Punct(punct) if punct.as_char() == '>' => {
                depth = depth.saturating_sub(1);
            }
            TokenTree::Punct(punct) if punct.as_char() == ',' && depth == 0 => {
                split.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = split.last_mut() {
            last.push(tree.clone());
        }
    }
    split.retain(|input| !input.is_empty());
    split
}

/// The type of an input, written after its first `:`.
pub(super) fn after_colon(input: &[TokenTree]) -> Vec<String> {
    let at = input
        .iter()
        .position(|tree| is_punct(Some(tree), ':'))
        .map_or(input.len(), |at| at + 1);
    written(input.get(at..).unwrap_or_default())
}

/// The type a function answers, written between its `->` and its body or
/// its `;`.
pub(super) fn answered(method: &Item) -> Vec<String> {
    let words = written(&method.tokens);
    let start = words
        .windows(2)
        .position(|pair| pair == ["-", ">"])
        .map_or(words.len(), |at| at + 2);
    words
        .get(start..)
        .unwrap_or_default()
        .iter()
        .take_while(|word| !word.starts_with('{') && *word != ";" && *word != "where")
        .cloned()
        .collect()
}

/// Whether `written` is one of the [`COUNTS`].
fn is_count(written: &[String]) -> bool {
    matches!(written, [one] if COUNTS.contains(&one.as_str()))
}

/// Whether `answer` is a count, or an `Option` of one.
fn answers_a_count(answer: &[String]) -> bool {
    match answer {
        [one] => COUNTS.contains(&one.as_str()),
        [option, open, one, close] => {
            option == "Option" && open == "<" && close == ">" && COUNTS.contains(&one.as_str())
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
