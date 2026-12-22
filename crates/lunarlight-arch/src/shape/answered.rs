//! What a service answered is read by one name in every client of one, so
//! a caller that waits as one service asks, or logs what one said, does
//! the same for every other without looking the names up.
//!
//! A public error, and a public type named as an answer is (`…Answer`,
//! `…Answered` or `…Outcome`), answers the wait a service asked for from
//! `retry_after`, an `Option<Duration>`, and what the service said from
//! `said`, an `Option<&Quoted>`. So on such a type no public method that
//! takes the type alone and answers an `Option<Duration>` is named `wait`,
//! `after`, `delay`, `again`, `backoff` or `pause`, and neither is a
//! public field of a struct or a field of an enum's variant that holds
//! one; and no public `said` that takes the type alone answers an `Option`
//! of a `&str` or a `String`, which says nothing of what was withheld.
//!
//! A wait that is no service's is no part of the rule. What a limiter of a
//! crate's own answers is neither an error nor named as an answer, and an
//! error that a server answers a request with is listed in the `SERVED`
//! table of the module above, beside why.

use proc_macro2::{Delimiter, TokenTree};

use crate::source::{Finding, Rule, group, is_ident, is_punct, line};

use super::limits::{after_colon, answered, split};
use super::{Implemented, Item, fields, implemented, is_error, written};

/// The names a wait is not answered by: each is `retry_after`.
const WAITS: &[&str] = &["wait", "after", "delay", "again", "backoff", "pause"];

/// What the name of a type that is an answer ends in.
const ANSWERS: &[&str] = &["Answer", "Answered", "Outcome"];

/// The method that answers what a service said.
const SAID: &str = "said";

/// Every place a public error or answer among one crate's shipped items
/// names the wait a service asked for, or types what it said, in a way of
/// its own. A type named in `served` is passed over.
///
/// A type's methods are read from every inherent `impl` in the crate whose
/// type has its last name, so two types of one name are read together.
/// Not seen: a method or a field a macro writes, a wait held as a number
/// of seconds, a wait under a name that is not one of the `WAITS`, and a
/// type that is an answer under another name.
pub(super) fn findings(all: &[Item], served: &[&str]) -> Vec<Finding> {
    let impls: Vec<(&Item, Implemented)> = all
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(|item| (item, implemented(item)))
        .collect();
    let held: Vec<&Item> = all
        .iter()
        .filter(|item| {
            item.public
                && matches!(item.keyword.as_str(), "struct" | "enum")
                && !served.contains(&item.name.as_str())
                && (is_error(item, &impls) || ANSWERS.iter().any(|end| item.name.ends_with(end)))
        })
        .collect();
    let mut found: Vec<Finding> = held.iter().copied().flat_map(fields_of).collect();
    for (_, implemented) in impls.iter().filter(|(_, implemented)| {
        implemented.trait_name.is_none()
            && held.iter().any(|item| item.name == implemented.self_name)
    }) {
        found.extend(
            implemented
                .body
                .iter()
                .filter(|method| method.public)
                .filter_map(|method| method_of(&implemented.self_name, method)),
        );
    }
    found
}

/// What is wrong with a public method of the type `owner`: a wait under a
/// name of its own, or what a service said as a text.
fn method_of(owner: &str, method: &Item) -> Option<Finding> {
    let inputs = method
        .tokens
        .iter()
        .find_map(|tree| group(Some(tree), Delimiter::Parenthesis))?;
    let alone = matches!(written(&inputs).as_slice(), [one] | [_, one] if one == "self");
    let answer = answered(method);
    let name = &method.name;
    if alone && WAITS.contains(&name.as_str()) && is_wait(&answer) {
        Some(method.finding(Rule::Answered, format!(
            "`{owner}::{name}` answers the wait a service asked for under a name of its own; name it `retry_after`, as every client of a service names it"
        )))
    } else if alone && name == SAID && is_text(&answer) {
        Some(method.finding(Rule::Answered, format!(
            "`{owner}::{SAID}` answers what a service said as a text; answer an `Option<&Quoted>`, which says it is withheld"
        )))
    } else {
        None
    }
}

/// The fields of a public error or answer that hold a wait under a name of
/// their own: the public ones of a struct, and every one of an enum's
/// variants, which are as public as the enum.
fn fields_of(item: &Item) -> Vec<Finding> {
    let body = fields(item);
    let named = if item.keyword == "enum" {
        body.iter()
            .filter_map(|tree| group(Some(tree), Delimiter::Brace))
            .flat_map(|variant| waits(&variant, false))
            .collect()
    } else {
        waits(&body, true)
    };
    let owner = &item.name;
    named
        .into_iter()
        .map(|(name, at)| {
            item.finding_at(at, Rule::Answered, format!(
                "`{owner}` holds the wait a service asked for as `{name}`; name the field `retry_after`, as every client of a service names it"
            ))
        })
        .collect()
}

/// The name and the line of every field among `body` that is named as
/// one of the [`WAITS`] and holds an `Option<Duration>`: only those
/// written `pub` and nothing narrower where `public`.
fn waits(body: &[TokenTree], public: bool) -> Vec<(String, usize)> {
    split(body)
        .iter()
        .filter_map(|field| {
            let colon = field.iter().position(|tree| is_punct(Some(tree), ':'))?;
            let name = field.get(colon.checked_sub(1)?)?;
            let shown = !public
                || colon
                    .checked_sub(2)
                    .is_some_and(|before| is_ident(field.get(before), "pub"));
            let called = name.to_string();
            (shown && WAITS.contains(&called.as_str()) && is_wait(&after_colon(field)))
                .then(|| (called, line(name)))
        })
        .collect()
}

/// Whether `written` is an `Option` of a `Duration`, by whatever path the
/// `Duration` is named.
fn is_wait(written: &[String]) -> bool {
    matches!(written, [option, open, .., duration, close]
        if option == "Option" && open == "<" && duration == "Duration" && close == ">")
}

/// Whether `written` is an `Option` of a `&str` or a `String`.
fn is_text(written: &[String]) -> bool {
    matches!(written, [option, open, .., text, close]
        if option == "Option" && open == "<" && close == ">" && (text == "str" || text == "String"))
}

#[cfg(test)]
mod tests;
