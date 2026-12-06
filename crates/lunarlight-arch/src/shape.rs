//! The rules over the shape of a component's code, which keep the
//! components alike where their users meet them.
//!
//! - Every core crate's root carries
//!   `#![deny(clippy::arithmetic_side_effects)]`. An overflow panics in a
//!   debug build and wraps in a release one, so a sum a component cannot
//!   bound is checked or saturating, and says so.
//! - Every public error enum and every public kind is `#[non_exhaustive]`,
//!   every public error answers `kind()` and every kind `name()`, each a
//!   `&'static str`: the word a vector expects, the same in every language.
//! - A port is declared with `lunarlight_port::port!`, which writes its
//!   twin and its forwards, and no crate but the port crate declares a
//!   boxed future of its own: a port written by hand is a port some caller
//!   cannot use, and a second `Boxed` is a second type for one thing.
//!
//! Each rule reads tokens, the way [`crate::source`] does, and names a file
//! and a line. What each one cannot see is written on the function that
//! holds it.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::layout::{Facts, Role, Table};
use crate::source::{
    Attribute, Finding, Rule, after_prelude, group, is_cfg_test, is_ident, is_punct, item_end,
    line, read, shipped, trees,
};
use crate::workspace::{ReadError, Workspace};

/// The lint a core crate's root denies, as its tokens are written.
const ARITHMETIC: [&str; 4] = ["clippy", ":", ":", "arithmetic_side_effects"];

/// Whether a crate root denies `clippy::arithmetic_side_effects`, or
/// forbids it, which is stricter, with an inner attribute.
///
/// It reads the attribute and not the manifest: the workspace's lints are
/// the same for every crate, and a crate that cannot bound its sums yet
/// would hold the others back.
#[must_use]
pub fn denies_arithmetic(text: &str) -> bool {
    let Ok(stream) = text.parse::<TokenStream>() else {
        return false;
    };
    let tokens = trees(stream);
    (0..tokens.len())
        .filter_map(|at| Attribute::at(&tokens, at))
        .any(|attribute| {
            attribute.inner
                && (is_ident(attribute.body.first(), "deny")
                    || is_ident(attribute.body.first(), "forbid"))
                && group(attribute.body.get(1), Delimiter::Parenthesis)
                    .is_some_and(|lints| names_arithmetic(&lints))
        })
}

/// Whether `tokens` hold the lint's path, its names joined by `::`.
fn names_arithmetic(tokens: &[TokenTree]) -> bool {
    let written: Vec<String> = tokens.iter().map(ToString::to_string).collect();
    written
        .windows(ARITHMETIC.len())
        .any(|window| window == ARITHMETIC)
}

/// Every place the workspace's components break a rule of this module.
///
/// A crate the table does not place is passed over: the placement rule of
/// [`crate::graph`] names it.
///
/// # Errors
///
/// When a crate root, a source file or a directory cannot be read.
pub fn findings<L>(table: &Table<L>, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    findings_by(&table.facts(), workspace)
}

/// [`findings`], over the table's facts.
fn findings_by(table: &Facts, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let Some(row) = table.row(&package.name) else {
            continue;
        };
        if row.role == Role::Core
            && let Some(root) = &package.library
            && !denies_arithmetic(&read(root)?)
        {
            found.push(Finding {
                file: workspace.label(root),
                line: 1,
                rule: Rule::Arithmetic,
                what: "is a core crate's root without `#![deny(clippy::arithmetic_side_effects)]`; an overflow panics in a debug build and wraps in a release one, so deny it and check or saturate each sum".to_owned(),
            });
        }
        if matches!(row.role, Role::Core | Role::Adapter { .. }) {
            let items = crate_items(workspace, &shipped(package)?);
            found.extend(errors(&items));
            let port_crate = package.name == format!("{}port", table.prefix);
            found.extend(ports(&items, port_crate));
        }
    }
    Ok(found)
}

/// Every item of a crate's shipped files. A file that is not Rust holds
/// none: [`crate::source`] names it.
fn crate_items(workspace: &Workspace, files: &[(std::path::PathBuf, String)]) -> Vec<Item> {
    files
        .iter()
        .filter_map(|(path, text)| {
            let stream = text.parse::<TokenStream>().ok()?;
            Some(items(&workspace.label(path), &trees(stream)))
        })
        .flatten()
        .collect()
}

/// An item of a shipped file: what it is, where, and its tokens.
struct Item {
    /// The file, as written from the workspace's root.
    file: String,
    /// Its keyword: `struct`, `enum`, `fn`, `impl` and so on, after `const`,
    /// `async` and `unsafe`.
    keyword: String,
    /// The name after the keyword, or nothing when an identifier does not
    /// follow it.
    name: String,
    /// Whether it is written `pub` and nothing narrower.
    public: bool,
    /// Whether it carries `#[non_exhaustive]`.
    non_exhaustive: bool,
    /// The line its keyword is on.
    line: usize,
    /// Its tokens from its keyword to its end.
    tokens: Vec<TokenTree>,
}

impl Item {
    /// A finding at the item's keyword.
    fn finding(&self, rule: Rule, what: String) -> Finding {
        Finding {
            file: self.file.clone(),
            line: self.line,
            rule,
            what,
        }
    }
}

/// The qualifiers that come before an item's keyword.
const QUALIFIERS: &[&str] = &["async", "const", "unsafe"];

/// Every item of `tokens` that is not test code, an inline module's own
/// among them. An item under `#[cfg(test)]` is passed over with all it
/// holds, and so is an item inside a function's body or a macro's input.
fn items(file: &str, tokens: &[TokenTree]) -> Vec<Item> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let mut attributes = Vec::new();
        let mut next = at;
        while let Some(attribute) = Attribute::at(tokens, next) {
            attributes.push(attribute.body);
            next = attribute.next;
        }
        let Some(end) = item_end(tokens, next) else {
            at = next.max(at + 1);
            continue;
        };
        at = end;
        if attributes.iter().any(|body| is_cfg_test(body)) {
            continue;
        }
        let mut start = after_prelude(tokens, next);
        while QUALIFIERS
            .iter()
            .any(|word| is_ident(tokens.get(start), word))
            && !matches!(tokens.get(start + 1).zip(tokens.get(start + 2)), Some((TokenTree::Ident(_), colon)) if is_punct(Some(colon), ':'))
        {
            start += 1;
        }
        let item_tokens = tokens.get(start..end).unwrap_or_default().to_vec();
        let keyword = item_tokens
            .first()
            .map(ToString::to_string)
            .unwrap_or_default();
        let name = match item_tokens.get(1) {
            Some(TokenTree::Ident(name)) => name.to_string(),
            _ => String::new(),
        };
        if keyword == "mod"
            && let Some(body) = group(item_tokens.last(), Delimiter::Brace)
        {
            found.extend(items(file, &body));
        }
        found.push(Item {
            file: file.to_owned(),
            public: is_ident(tokens.get(next), "pub")
                && group(tokens.get(next + 1), Delimiter::Parenthesis).is_none(),
            non_exhaustive: attributes
                .iter()
                .any(|body| body.len() == 1 && is_ident(body.first(), "non_exhaustive")),
            line: item_tokens.first().map_or(0, line),
            keyword,
            name,
            tokens: item_tokens,
        });
    }
    found
}

/// An `impl` block: the trait it implements, if any, the type it is for,
/// and what its body holds.
struct Implemented {
    /// The last name of the trait's path, at its own level: `Error` for
    /// `std::error::Error`.
    trait_name: Option<String>,
    /// The last name of the type's path, at its own level: `Tag` for
    /// `crate::Tag<'_>`.
    self_name: String,
    /// The items of its body.
    body: Vec<Item>,
}

/// Reads an `impl` item: the last name at its own level before `for` is
/// the trait's, the last one after it, or in all of it when there is no
/// `for`, the type's. Its own generics and a `where` clause name neither.
fn implemented(item: &Item) -> Implemented {
    let mut trait_name = None;
    let mut last = String::new();
    let mut depth = 0_usize;
    let mut bounds = false;
    let mut body = Vec::new();
    for (at, tree) in item.tokens.iter().enumerate().skip(1) {
        let arrow = at
            .checked_sub(1)
            .is_some_and(|before| is_punct(item.tokens.get(before), '-'));
        match tree {
            TokenTree::Punct(punct) if punct.as_char() == '<' => depth += 1,
            TokenTree::Punct(punct) if punct.as_char() == '>' && !arrow => {
                depth = depth.saturating_sub(1);
            }
            TokenTree::Ident(ident) if depth == 0 && !bounds => match ident.to_string().as_str() {
                "for" => trait_name = Some(std::mem::take(&mut last)),
                "where" => bounds = true,
                name => name.clone_into(&mut last),
            },
            TokenTree::Group(inner) if inner.delimiter() == Delimiter::Brace && depth == 0 => {
                body = items(&item.file, &trees(inner.stream()));
            }
            _ => {}
        }
    }
    Implemented {
        trait_name,
        self_name: last,
        body,
    }
}

/// The tokens as they are written, one string each.
fn written(tokens: &[TokenTree]) -> Vec<String> {
    tokens.iter().map(ToString::to_string).collect()
}

/// Whether `item` is the method `name` that takes `self` or `&self` and
/// nothing else, and answers a `&'static str`. A `Copy` type takes `self`,
/// which pedantic clippy asks of a small one.
fn answers_a_word(item: &Item, name: &str) -> bool {
    let receiver = group(item.tokens.get(2), Delimiter::Parenthesis).is_some_and(
        |inputs| matches!(written(&inputs).as_slice(), [one] | [_, one] if one == "self"),
    );
    item.keyword == "fn"
        && item.name == name
        && receiver
        && written(item.tokens.get(3..9).unwrap_or_default())
            == ["-", ">", "&", "'", "static", "str"]
}

/// What is wrong with the errors and the kinds among one crate's shipped
/// items.
///
/// An error type is a public struct or enum whose name ends in `Error`, or
/// one the crate implements a trait named `Error` for. A kind is a public
/// enum whose name ends in `Kind`. Each error enum and each kind is
/// `#[non_exhaustive]`; each error answers `kind()`, and each kind `name()`,
/// taking `self` or `&self` and answering a `&'static str`.
///
/// A type's methods are read from every `impl` in the crate whose type has
/// its last name, or only from the `impl`s in its own file when two types
/// of the crate share the name. Not seen: a method a macro writes, a
/// public type that no path from the crate's root reaches, and an enum
/// that is a kind under another name.
fn errors(items: &[Item]) -> Vec<Finding> {
    let impls: Vec<(&Item, Implemented)> = items
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(|item| (item, implemented(item)))
        .collect();
    let types: Vec<&Item> = items
        .iter()
        .filter(|item| item.keyword == "struct" || item.keyword == "enum")
        .collect();
    let mut found = Vec::new();
    for item in types.iter().filter(|item| item.public) {
        let enumerated = item.keyword == "enum";
        let error = item.name.ends_with("Error")
            || impls.iter().any(|(_, implemented)| {
                implemented.trait_name.as_deref() == Some("Error")
                    && implemented.self_name == item.name
            });
        let kind = enumerated && item.name.ends_with("Kind");
        let alone = types.iter().filter(|other| other.name == item.name).count() == 1;
        let answers = |method: &str| {
            impls.iter().any(|(at, implemented)| {
                implemented.self_name == item.name
                    && (alone || at.file == item.file)
                    && implemented
                        .body
                        .iter()
                        .any(|inner| answers_a_word(inner, method))
            })
        };
        let name = &item.name;
        let what = if error { "error" } else { "kind" };
        if enumerated && (error || kind) && !item.non_exhaustive {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` is a public {what} enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate"
            )));
        }
        if error && !answers("kind") {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`"
            )));
        }
        if kind && !answers("name") {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers"
            )));
        }
    }
    found
}

/// Whether the top level of a trait's body declares a method that waits:
/// an `async fn`, or one that answers an `impl Future`, a `dyn Future` or a
/// `Boxed<…>`, which a port's twin answers.
fn waits(body: &[TokenTree]) -> bool {
    let words = written(body);
    words.iter().enumerate().any(|(at, word)| {
        let next = words.get(at + 1).map(String::as_str);
        let future = || {
            words
                .iter()
                .skip(at + 1)
                .find(|word| !matches!(word.as_str(), "std" | "core" | "future" | ":"))
                .is_some_and(|word| word == "Future")
        };
        match word.as_str() {
            "async" => next == Some("fn"),
            "Boxed" => next == Some("<"),
            "impl" | "dyn" => future(),
            _ => false,
        }
    })
}

/// Whether a type alias boxes a future that can be sent, as
/// `lunarlight_port::Boxed` does, under whatever name.
fn boxes_a_future(item: &Item) -> bool {
    let words = written(&item.tokens);
    item.keyword == "type"
        && ["Pin", "Box", "dyn", "Future", "Send"]
            .iter()
            .all(|word| words.iter().any(|written| written == word))
}

/// What is wrong with the ports among one crate's shipped items: a public
/// trait that waits, written outside `port!`, and a boxed future of the
/// crate's own. `port_crate` is whether the crate is the one that writes
/// both.
///
/// A port inside `port!` is the macro's input, which [`items`] does not
/// read. Not seen: a trait that waits only in a method a macro of the
/// crate's own writes, and a boxed future written out in a method's return
/// type without an alias.
fn ports(items: &[Item], port_crate: bool) -> Vec<Finding> {
    let mut found = Vec::new();
    for item in items {
        let name = &item.name;
        let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
        if item.keyword == "trait" && item.public && waits(&body) {
            found.push(item.finding(Rule::Ports, format!(
                "`{name}` is a port written by hand; declare it in `lunarlight_port::port!`, which writes its `Dyn…` twin and its forwards for `&`, `Box` and `Arc`"
            )));
        }
        let boxed = matches!(item.keyword.as_str(), "type" | "struct" | "enum" | "union")
            && name == "Boxed";
        if !port_crate && (boxed || boxes_a_future(item)) {
            found.push(item.finding(Rule::Ports, format!(
                "`{name}` is a boxed future of the crate's own; name `lunarlight_port::Boxed`, which every port's twin answers"
            )));
        }
    }
    found
}

#[cfg(test)]
mod tests;
