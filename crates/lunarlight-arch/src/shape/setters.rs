//! A method that takes a value and answers it with one thing set is named
//! after the thing, as every setter of a `Limits` is: `issuer(…)`. Where
//! the type answers the thing by that name too, by a method of its own or of
//! a trait it carries out, the setter is `with_…`, and so are the type's
//! other setters, for two methods of one type cannot share a name and one
//! type names its setters one way.

use std::collections::BTreeMap;

use proc_macro2::Delimiter;

use crate::source::{Finding, Rule, group, is_ident, parts};

use super::limits::answered;
use super::{Implemented, Item, implemented};

/// What a setter's name starts with beside a method that answers the thing.
const WITH: &str = "with_";

/// The types whose setters are `with_…` all the same, by their component:
/// `ical` writes an event and a calendar, which answer what they set, out
/// of these two, and one tree is made with one kind of name. `said` reads
/// each text of a message anew, which sets nothing.
pub(super) const BESIDE: &[(&str, &str)] = &[
    ("ical", "Component"),
    ("ical", "Property"),
    ("said", "Said"),
];

/// Every public setter named `with_…` on a type that answers nothing by
/// the bare name. A type named in `beside` is passed over.
///
/// A type's methods are read from every `impl` in the crate whose type has
/// its last name: a method of a trait's keeps the name too, for a call by it
/// finds the setter first. A setter is one of the type's own. Not seen: a
/// method a macro writes.
pub(super) fn findings(all: &[Item], beside: &[&str]) -> Vec<Finding> {
    let impls: Vec<Implemented> = all
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(implemented)
        .filter(|implemented| !beside.contains(&implemented.self_name.as_str()))
        .collect();
    let mut types: BTreeMap<&str, Vec<(&Item, bool)>> = BTreeMap::new();
    for implemented in &impls {
        let own = implemented.trait_name.is_none();
        let methods = implemented.body.iter().filter(|item| item.keyword == "fn");
        types
            .entry(&implemented.self_name)
            .or_default()
            .extend(methods.map(|method| (method, own)));
    }
    let mut found = Vec::new();
    for (name, methods) in types {
        let setters: Vec<(&Item, &str)> = methods
            .iter()
            .filter(|(method, own)| *own && method.public && sets(method, name))
            .filter_map(|(method, _)| method.name.strip_prefix(WITH).map(|what| (*method, what)))
            .collect();
        let answers = setters
            .iter()
            .any(|(_, what)| methods.iter().any(|(method, _)| method.name == *what));
        if !answers {
            found.extend(setters.iter().map(|(method, what)| {
                method.finding(Rule::Setters, format!(
                    "`{name}::{}` sets what `{name}` does not answer by that name; name it `{what}`, as a setter of a `Limits` is named",
                    method.name
                ))
            }));
        }
    }
    found
}

/// Whether a method takes a value of its type and answers one.
fn sets(method: &Item, name: &str) -> bool {
    let takes = method
        .tokens
        .iter()
        .find_map(|tree| group(Some(tree), Delimiter::Parenthesis))
        .is_some_and(|inputs| {
            parts(&inputs)
                .first()
                .is_some_and(|first| is_ident(first.last(), "self"))
        });
    let answer = answered(method);
    takes && answer.iter().any(|word| word == "Self" || word == name)
}

#[cfg(test)]
mod tests;
