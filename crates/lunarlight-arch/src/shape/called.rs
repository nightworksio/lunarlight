//! An error is told by its name: one that is a choice among refusals is a
//! crate's `Error` or a `<What>Error`, and one that is a single refusal may
//! have a name of its own, `NotAHost`, which no other component gives. A
//! port answers an error that is named so as well, for whoever implements
//! one is to know it is the port's and not a reader's.

use std::collections::BTreeMap;

use proc_macro2::{Delimiter, TokenTree};

use crate::source::{Finding, Rule, flat, group, is_ident, is_punct};

use super::{Implemented, Item, Surveyed, implemented, is_error, items};

/// What the name of an error ends in.
const ERROR: &str = "Error";

/// The errors that are more than why something failed, by their component:
/// `moth`'s `Refusal` is the answer a request gets, which a handler writes,
/// and `lines`' two are a shape each reader names its own `Error` by.
const ANSWERS: &[(&str, &str)] = &[
    ("lines", "ByteRefusal"),
    ("lines", "Refusal"),
    ("moth", "Refusal"),
];

/// The ports that answer what is no error, or the one error of a client
/// that is the port's too: what fails a function is its answer to Lambda,
/// `moth`'s `Before` answers a request in its handler's place, and a
/// forge's client asks for its token.
const ANSWERED: &[(&str, &str)] = &[
    ("aws-lambda", "Function"),
    ("forge", "Tokens"),
    ("moth", "Before"),
];

/// A component's own name, without the workspace's prefix.
fn short<'a>(component: &'a Surveyed<'_>, prefix: &str) -> &'a str {
    component
        .package
        .name
        .strip_prefix(prefix)
        .unwrap_or_default()
}

/// Every public error of the components that is not named as one: an enum
/// under another name, and a struct whose name another component gives.
///
/// Two of one name in one component are its own to tell apart, by the module
/// each is in. Not seen: an error a macro declares, and whether a name says
/// what failed.
pub(super) fn findings(components: &[&Surveyed<'_>], prefix: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut named: BTreeMap<&str, Vec<(&str, &Item)>> = BTreeMap::new();
    for component in components {
        let owner = short(component, prefix);
        let impls: Vec<(&Item, Implemented)> = component
            .items
            .iter()
            .filter(|item| item.keyword == "impl")
            .map(|item| (item, implemented(item)))
            .collect();
        for item in component
            .items
            .iter()
            .filter(|item| matches!(item.keyword.as_str(), "struct" | "enum"))
            .filter(|item| item.public && !item.name.ends_with(ERROR) && is_error(item, &impls))
            .filter(|item| !ANSWERS.contains(&(owner, item.name.as_str())))
        {
            if item.keyword == "enum" {
                found.push(item.finding(Rule::Errors, format!(
                    "`{}` is an error of several kinds under a name of its own; name it `{ERROR}`, or `<What>{ERROR}` beside the crate's own",
                    item.name
                )));
            } else {
                named
                    .entry(item.name.as_str())
                    .or_default()
                    .push((owner, item));
            }
        }
    }
    for (name, held) in named {
        for (owner, item) in &held {
            if let Some((other, _)) = held.iter().find(|(other, _)| other != owner) {
                found.push(item.finding(Rule::Errors, format!(
                    "`{name}` is an error of `{other}` too; a refusal with a name of its own has one no other component gives"
                )));
            }
        }
    }
    found
}

/// Every port of a component that answers an error not named as one.
///
/// Not seen: a port whose error is a type of the implementation's own, and
/// a method that answers no `Result`.
pub(super) fn ports(declared: &[Item], owner: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for port in declared
        .iter()
        .filter(|port| !ANSWERED.contains(&(owner, port.name.as_str())))
    {
        let mut answers = errors_of(port);
        answers.sort_unstable();
        answers.dedup();
        for error in answers
            .iter()
            .filter(|error| *error == ERROR || !error.ends_with(ERROR))
        {
            found.push(port.finding(Rule::Ports, format!(
                "the port `{0}` answers `{error}`; name its error `{0}{ERROR}`, or after the family of ports that share it",
                port.name
            )));
        }
    }
    found
}

/// The traits a file declares in `port!`, those of its modules among them.
pub(super) fn declared(file: &str, tokens: &[TokenTree]) -> Vec<Item> {
    let mut found = Vec::new();
    for (at, tree) in tokens.iter().enumerate() {
        let Some(body) = group(Some(tree), Delimiter::Brace) else {
            continue;
        };
        let asked = at
            .checked_sub(2)
            .is_some_and(|name| is_ident(tokens.get(name), "port"))
            && is_punct(at.checked_sub(1).and_then(|mark| tokens.get(mark)), '!');
        if asked {
            found.extend(
                items(file, &body)
                    .into_iter()
                    .filter(|item| item.keyword == "trait"),
            );
        } else {
            found.extend(declared(file, &body));
        }
    }
    found
}

/// The last name of each error a trait's methods answer in a `Result`.
fn errors_of(port: &Item) -> Vec<String> {
    let tokens = flat(&port.tokens);
    let mut found = Vec::new();
    for (at, _) in tokens
        .iter()
        .enumerate()
        .filter(|(_, tree)| is_ident(Some(tree), "Result"))
    {
        let mut depth = 0_usize;
        let mut error = None;
        for (next, tree) in tokens.iter().enumerate().skip(at + 1) {
            let arrow = next
                .checked_sub(1)
                .is_some_and(|before| is_punct(tokens.get(before), '-'));
            if is_punct(Some(tree), '<') {
                depth += 1;
            } else if is_punct(Some(tree), '>') && !arrow {
                depth = depth.saturating_sub(1);
            } else if let TokenTree::Ident(ident) = tree
                && depth == 1
            {
                error = Some(ident.to_string());
            }
            if depth == 0 {
                break;
            }
        }
        found.extend(error);
    }
    found
}

#[cfg(test)]
mod tests;
