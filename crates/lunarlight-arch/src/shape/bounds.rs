//! A bound has one word in every component, so a user who knows one knows
//! the word for every other, and tells a bound that is fixed from one a
//! caller sets by its name alone.
//!
//! A constant a crate holds something to is named `MOST_<WHAT>`, a private
//! one too and with `MOST` before a vendor's name, never by another word
//! for the most of a thing. A constant that is the default of a `Limits`
//! has its bound's name alone, but for the few in `CEILINGS` that no caller
//! can raise. And the bound a public error says it refused at is its field
//! `most`.
//!
//! A constant of a type's own may be the one word, `PageSize::MOST`, where
//! its type is what it is the most of, and one named after the method that
//! sets it, as `LONGEST_LINE` is after `longest_line`, is a default.

use proc_macro2::{Delimiter, TokenTree};

use crate::source::{Finding, Rule, flat, group, is_ident, is_punct};

use super::{Implemented, Item, fields, implemented, items};

/// The words that say a bound before what it bounds, each written `MOST`.
const BEFORE: &[&str] = &["MAX", "LIMIT", "LONGEST", "DEEPEST", "LARGEST", "FURTHEST"];

/// The words that say a bound after what it bounds.
const AFTER: &[&str] = &["MAX", "LIMIT", "MOST", "CEILING"];

/// The word every bound that is fixed starts with.
const MOST: &str = "MOST";

/// What the name of a type a caller sets bounds by ends in.
const LIMITS: &str = "Limits";

/// The defaults of a `Limits` that are as high as a caller can set them, or
/// are held to until a caller lifts them by name: a bound that is fixed,
/// by the component that has it.
pub(super) const CEILINGS: &[(&str, &str)] = &[("oci", "MOST_MANIFEST"), ("registry", "MOST_PAGE")];

/// The types a bound is counted in.
const COUNTS: &[&str] = &["usize", "u64", "u32", "u16", "u8"];

/// Every bound among one crate's shipped items that is named in a way of
/// its own. A default named in `ceilings` keeps its `MOST_`.
///
/// Not seen: a constant inside a function or a macro, a `static`, a bound a
/// function answers, and one whose name says nothing of being a bound,
/// which review asks for.
pub(super) fn findings(all: &[Item], ceilings: &[&str]) -> Vec<Finding> {
    let impls: Vec<Implemented> = all
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(implemented)
        .filter(|implemented| implemented.trait_name.is_none())
        .collect();
    let asked: Vec<Item> = all
        .iter()
        .filter(|item| item.keyword == "trait" && item.public)
        .flat_map(|item| {
            let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
            items(&item.file, &body)
        })
        .collect();
    let own = || all.iter().filter(|item| counts(item));
    let inner = || {
        impls
            .iter()
            .flat_map(|implemented| &implemented.body)
            .chain(&asked)
            .filter(|item| counts(item))
    };
    let sets = |name: &str| {
        impls
            .iter()
            .flat_map(|implemented| &implemented.body)
            .any(|method| method.keyword == "fn" && method.name == name.to_lowercase())
    };
    let defaults = defaults(&impls);
    let mut found = Vec::new();
    for item in own().chain(inner()) {
        let name = &item.name;
        if let Some(most) = most(name).filter(|_| !sets(name)) {
            found.push(item.finding(Rule::Bounds, format!(
                "`{name}` is a fixed bound named as a maximum or a limit; name it `{most}`, as every component names one"
            )));
        }
        if let Some(what) = name.strip_prefix("MOST_")
            && defaults.contains(name)
            && !ceilings.contains(&name.as_str())
        {
            found.push(item.finding(Rule::Bounds, format!(
                "`{name}` is a default a caller changes by a `{LIMITS}`; name it `{what}`, as `{MOST}_` is the word of a bound that is fixed"
            )));
        }
    }
    for item in own().filter(|item| item.name == MOST || BEFORE.contains(&item.name.as_str())) {
        found.push(item.finding(
            Rule::Bounds,
            format!(
                "`{}` says no bound of its own; name what it is the most of, `{MOST}_<WHAT>`",
                item.name
            ),
        ));
    }
    found.extend(
        all.iter()
            .filter(|item| item.public && item.keyword == "enum")
            .flat_map(said),
    );
    found
}

/// The name of a crate's fixed bound written by another word, or with
/// `MOST` after another: `MOST_BYTES` for `MAX_BYTES`, `LONGEST_BYTES`,
/// `BYTES_LIMIT` or `BYTES_MOST`, and `MOST_GITHUB_FILES` for
/// `GITHUB_MOST_FILES`. `None` for any other name, and for one of those
/// words alone.
pub(super) fn most(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split('_').collect();
    let (first, rest) = words.split_first()?;
    let (last, front) = words.split_last()?;
    let what: Vec<&str> = if *first == MOST {
        return None;
    } else if BEFORE.contains(first) {
        rest.to_vec()
    } else if AFTER.contains(last) {
        front.to_vec()
    } else if words.contains(&MOST) {
        words.iter().copied().filter(|word| *word != MOST).collect()
    } else {
        return None;
    };
    let what = what.join("_");
    (!what.is_empty()).then(|| format!("{MOST}_{what}"))
}

/// Whether an item is a constant that counts or measures: one that is no
/// text, as the name of a limit is.
fn counts(item: &Item) -> bool {
    item.keyword == "const"
        && !item
            .tokens
            .iter()
            .take_while(|tree| !is_punct(Some(tree), '='))
            .any(|tree| is_ident(Some(tree), "str"))
}

/// Every name a `Limits` is made with, where a caller asks for none of its
/// own: what its `new()` and its `default()` say.
fn defaults(impls: &[Implemented]) -> Vec<String> {
    impls
        .iter()
        .filter(|implemented| implemented.self_name.ends_with(LIMITS))
        .flat_map(|implemented| &implemented.body)
        .filter(|method| {
            method.keyword == "fn" && matches!(method.name.as_str(), "new" | "default")
        })
        .flat_map(|method| flat(&method.tokens))
        .filter_map(|tree| match tree {
            TokenTree::Ident(ident) => Some(ident.to_string()),
            TokenTree::Group(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        })
        .collect()
}

/// Every variant of a public enum whose field `limit` is a count: the bound
/// a refusal says.
fn said(item: &Item) -> Vec<Finding> {
    fields(item)
        .iter()
        .filter_map(|tree| group(Some(tree), Delimiter::Brace))
        .flat_map(|held| {
            held.windows(3)
                .filter(|held| {
                    is_ident(held.first(), "limit")
                        && is_punct(held.get(1), ':')
                        && COUNTS.iter().any(|count| is_ident(held.get(2), count))
                })
                .filter_map(|held| held.first().map(crate::source::line))
                .collect::<Vec<_>>()
        })
        .map(|line| {
            item.finding_at(line, Rule::Bounds, format!(
                "`{}` says the bound it refused at as `limit`; name the field `most`, as a `{LIMITS}` answers it from `most_<bound>()`",
                item.name
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
