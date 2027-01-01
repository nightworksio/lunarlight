//! The rules over the shape of a component's code, which keep the
//! components alike where their users meet them.
//!
//! - Every core crate's root carries
//!   `#![deny(clippy::arithmetic_side_effects)]`. An overflow panics in a
//!   debug build and wraps in a release one, so a sum a component cannot
//!   bound is checked or saturating, and says so.
//! - Every public error enum and every public kind is `#[non_exhaustive]`,
//!   but for the few in `CLOSED` whose variants are all there can be;
//!   every public error answers `kind()` and every kind `name()`, each a
//!   `&'static str`: the word a vector expects, the same in every language.
//!   An error struct that holds an enum of its reasons answers it from
//!   `reason()`, and has no public field: what went wrong and where is read
//!   through methods, so a field can change without breaking its users.
//! - A crate's fixed bound is a public constant named `MOST_<WHAT>`, never
//!   `MAX_…`, `…_MAX`, `LIMIT_…`, `…_LIMIT`, `…_MOST`, `…_CEILING`,
//!   `LONGEST_…` or `DEEPEST_…`, so a user learns one word for it in every
//!   component. A default named after the one setting it is the default of,
//!   such as `LONGEST` or `MOST` alone, names no bound of its own.
//! - What a caller may set is a `Limits` of one shape, as the `limits`
//!   module says: private bounds, `new()` and `Default`, a setter named
//!   after each bound and a `most_` that answers it.
//! - A port is declared with `lunarlight_port::port!`, which writes its
//!   twin and its forwards, and no crate but the port crate declares a
//!   boxed future of its own: a port written by hand is a port some caller
//!   cannot use, and a second `Boxed` is a second type for one thing.
//! - An error that quotes another system holds its words in a
//!   `lunarlight_withheld::Quoted`, and no code of an error outside
//!   `lunarlight-withheld`, which holds the rules, calls `withheld_text`
//!   itself: a type that withholds as it is made cannot be handed a text
//!   that skipped it.
//! - Every public error of a component converts into a `Problem` behind a
//!   feature, as the `explained` module says.
//! - A header that carries a credential is written from `http`'s
//!   `Credential`, and never given a value built from a raw secret outside
//!   `http`, as the `carried` module says.
//! - A public error or answer names the wait a service asked for
//!   `retry_after` and answers what it said as a `Quoted`, as the
//!   `answered` module says, but for the few in `SERVED` that a server
//!   answers a request with.
//! - A crate hands on of the components only what it must, as the
//!   [`handed`] module says: a crate of the framework none, but a host an
//!   adapter it is built on, and any other what its own public API names,
//!   listed once in its `lib.rs`, and never `Boxed`.
//!
//! Each rule reads tokens, the way [`crate::source`] does, and names a file
//! and a line. What each one cannot see is written on the function that
//! holds it.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::layout::{Fact, Facts, Table};
use crate::source::{
    Attribute, Finding, Parsed, Rule, after_prelude, group, is_ident, is_punct, item_end, line,
    read, shipped, trees,
};
use crate::workspace::{Package, ReadError, Workspace};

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
pub fn findings<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
) -> Result<Vec<Finding>, ReadError> {
    findings_by(&table.ranked(), workspace)
}

/// [`findings`], over the table's facts.
fn findings_by(table: &Facts, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let Some(row) = table.row(&package.name) else {
            continue;
        };
        if row.role.is_core()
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
    }
    let components = components(table, workspace)?;
    for component in &components {
        found.extend(held(component, table.prefix));
    }
    found.extend(explained::findings(workspace, &components, table.prefix)?);
    Ok(found)
}

/// A component of the workspace, its shipped files read into items once for
/// every rule of this module.
struct Component<'a> {
    package: &'a Package,
    row: &'a Fact,
    items: Vec<Item>,
}

/// Every component of the workspace, in its packages' order.
fn components<'a>(
    table: &'a Facts,
    workspace: &'a Workspace,
) -> Result<Vec<Component<'a>>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        if let Some(row) = table.row(&package.name)
            && row.role.is_component()
        {
            found.push(Component {
                package,
                row,
                items: crate_items(workspace, &shipped(package)?),
            });
        }
    }
    Ok(found)
}

/// Every place one component breaks a rule that is read from its items
/// alone. A crate the lists of this module name is one of the table's
/// `prefix`.
fn held(component: &Component<'_>, prefix: &str) -> Vec<Finding> {
    let Component { package, items, .. } = component;
    let short = package.name.strip_prefix(prefix).unwrap_or_default();
    let listed = |list: &[(&str, &'static str)]| -> Vec<&'static str> {
        list.iter()
            .filter(|(owner, _)| *owner == short)
            .map(|(_, name)| *name)
            .collect()
    };
    let mut found = errors(items, &listed(CLOSED));
    found.extend(ports(items, short == "port"));
    found.extend(bounds(items));
    found.extend(limits::findings(items));
    if short != "withheld" {
        found.extend(quotes(items));
    }
    if short != "http" {
        found.extend(carried::findings(items));
    }
    found.extend(answered::findings(items, &listed(SERVED)));
    found
}

/// Every item of a crate's shipped files. A file that is not Rust holds
/// none: [`crate::source`] names it.
fn crate_items(workspace: &Workspace, files: &[Parsed]) -> Vec<Item> {
    files
        .iter()
        .flat_map(|file| items(&workspace.label(&file.path), &file.tokens))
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
        self.finding_at(self.line, rule, what)
    }

    /// A finding at `line` of the item's file.
    fn finding_at(&self, line: usize, rule: Rule, what: String) -> Finding {
        Finding {
            file: self.file.clone(),
            line,
            rule,
            what,
        }
    }
}

/// The qualifiers that come before an item's keyword.
const QUALIFIERS: &[&str] = &["async", "const", "unsafe"];

/// Every item of `tokens` that is not test code, an inline module's own
/// among them. An item under `#[cfg(test)]` is passed over with all it
/// holds, as is what follows a `#![cfg(test)]` in a module, and so is an item inside a function's body or a macro's input.
fn items(file: &str, tokens: &[TokenTree]) -> Vec<Item> {
    let mut found = Vec::new();
    let mut at = 0;
    while tokens.get(at).is_some() {
        let mut attributes = Vec::new();
        let mut next = at;
        let mut tested = None;
        while let Some(attribute) = Attribute::at(tokens, next) {
            tested = tested.or_else(|| attribute.tested(tokens));
            next = attribute.next;
            attributes.push(attribute.body);
        }
        if let Some((_, end)) = tested {
            at = end;
            continue;
        }
        let Some(end) = item_end(tokens, next) else {
            at = next.max(at + 1);
            continue;
        };
        at = end;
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
/// Its body is its last token, as an item's is.
fn implemented(item: &Item) -> Implemented {
    let mut trait_name = None;
    let mut last = String::new();
    let mut depth = 0_usize;
    let mut bounds = false;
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
            _ => {}
        }
    }
    Implemented {
        trait_name,
        self_name: last,
        body: group(item.tokens.last(), Delimiter::Brace)
            .map(|body| items(&item.file, &body))
            .unwrap_or_default(),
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

/// The error and kind enums, each by its crate without the prefix, whose
/// variants are every one there can be, so none is `#[non_exhaustive]`.
///
/// A secret is missing, given more than one way, in a file that cannot be
/// read, or in a store that did not answer: there is no fifth way. A user
/// matches on all four and answers each in its own words, and a variant
/// added would be a change it must answer, where a wildcard arm would hide
/// it behind a sentence that fits none.
///
/// A Microsoft tenant is one by its id, one by a domain, or one of the
/// platform's three words for several: the PHP extension matches the
/// five whole, with no arm for a kind no tenant can be.
const CLOSED: &[(&str, &str)] = &[("secret", "SecretError"), ("oauth", "TenantKind")];

/// The errors, each by its crate without the prefix, that a server answers
/// a request with, so none is what a service answered and the `answered`
/// module's names are not asked of it.
///
/// The framework's `Refusal` holds the wait of its own rate limit, which
/// it writes into the `Retry-After` of the answer it is: its
/// `retry_after()` is the whole seconds that header names, and the wait it
/// is counted from is no service's word. So does the `SignInRefusal` of
/// `signin`, for the limits of an address and of an account, and the
/// framework's `AuthRefusal`, which answers it.
const SERVED: &[(&str, &str)] = &[
    ("moth", "Refusal"),
    ("moth-auth", "AuthRefusal"),
    ("signin", "SignInRefusal"),
];

/// What is wrong with the errors and the kinds among one crate's shipped
/// items. An enum named in `closed` may leave out `#[non_exhaustive]`.
///
/// An error type is a public struct or enum whose name ends in `Error`, or
/// one the crate implements a trait named `Error` for. A kind is a public
/// enum whose name ends in `Kind`. Each error enum and each kind is
/// `#[non_exhaustive]`; each error answers `kind()`, and each kind `name()`,
/// taking `self` or `&self` and answering a `&'static str`. An error struct
/// whose fields name a public enum of the crate that is no error holds its
/// reasons in it, and answers it from a method named `reason`; none of its
/// fields is `pub`.
///
/// A type's methods are read from every `impl` in the crate whose type has
/// its last name, or only from the `impl`s in its own file when two types
/// of the crate share the name. Not seen: a method a macro writes, a
/// public type that no path from the crate's root reaches, an enum that is
/// a kind under another name, and reasons held in an enum of another crate.
fn errors(items: &[Item], closed: &[&str]) -> Vec<Finding> {
    let impls: Vec<(&Item, Implemented)> = items
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(|item| (item, implemented(item)))
        .collect();
    let types: Vec<&Item> = items
        .iter()
        .filter(|item| item.keyword == "struct" || item.keyword == "enum")
        .collect();
    // The public enums of the crate that are no error: what an error's
    // reasons are, when it holds one.
    let reason_enums: Vec<String> = types
        .iter()
        .filter(|item| item.public && item.keyword == "enum" && !is_error(item, &impls))
        .map(|item| item.name.clone())
        .collect();
    let crate_items = Crate {
        impls: &impls,
        types: &types,
        reason_enums: &reason_enums,
        closed,
    };
    types
        .iter()
        .filter(|item| item.public)
        .flat_map(|item| crate_items.errors_of(item))
        .collect()
}

/// Whether `item` is an error type: its name ends in `Error`, or the crate
/// implements a trait named `Error` for it.
fn is_error(item: &Item, impls: &[(&Item, Implemented)]) -> bool {
    item.name.ends_with("Error")
        || impls.iter().any(|(_, implemented)| {
            implemented.trait_name.as_deref() == Some("Error") && implemented.self_name == item.name
        })
}

/// What [`errors`] reads one public type against: the crate's `impl`s and
/// types, the enums its errors may hold their reasons in, and the error
/// enums that may leave out `#[non_exhaustive]`.
struct Crate<'a> {
    impls: &'a [(&'a Item, Implemented)],
    types: &'a [&'a Item],
    reason_enums: &'a [String],
    closed: &'a [&'a str],
}

impl Crate<'_> {
    /// What is wrong with one public struct or enum, as an error or a kind.
    fn errors_of(&self, item: &Item) -> Vec<Finding> {
        let enumerated = item.keyword == "enum";
        let error = is_error(item, self.impls);
        let kind = enumerated && item.name.ends_with("Kind");
        let name = &item.name;
        let what = if error { "error" } else { "kind" };
        let mut found = Vec::new();
        if enumerated
            && (error || kind)
            && !item.non_exhaustive
            && !self.closed.contains(&name.as_str())
        {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` is a public {what} enum without `#[non_exhaustive]`; a variant added later would break every match on it outside its crate"
            )));
        }
        if error && !self.answers(item, "kind") {
            let what = if self.has(item, "kind") {
                format!(
                    "`{name}::kind` does not answer a `&'static str`; answer the word its vectors expect from `kind()`, and an enum of its reasons from `reason()`"
                )
            } else {
                format!(
                    "`{name}` is a public error without `fn kind(&self) -> &'static str`; answer the word its vectors expect, in `snake_case`"
                )
            };
            found.push(item.finding(Rule::Errors, what));
        }
        if error && !enumerated {
            found.extend(self.fields_of(item));
        }
        if kind && !self.answers(item, "name") {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` is a public kind without `fn name(self) -> &'static str`; answer its word, in `snake_case`, which its error's `kind()` answers"
            )));
        }
        found
    }

    /// What is wrong with the fields of an error struct: reasons held in an
    /// enum of the crate that no `reason()` answers, and a public field.
    fn fields_of(&self, item: &Item) -> Vec<Finding> {
        let name = &item.name;
        let body = fields(item);
        let mut found = Vec::new();
        let reasons = body.iter().find_map(|tree| match tree {
            TokenTree::Ident(ident) => self
                .reason_enums
                .iter()
                .find(|reason| ident == reason.as_str()),
            _ => None,
        });
        if let Some(reason) = reasons
            && !self.has(item, "reason")
        {
            found.push(item.finding(Rule::Errors, format!(
                "`{name}` holds its reasons as `{reason}`; answer it from `fn reason(&self) -> {reason}`, beside `kind()`"
            )));
        }
        for (at, tree) in body.iter().enumerate() {
            if is_ident(Some(tree), "pub")
                && group(body.get(at + 1), Delimiter::Parenthesis).is_none()
            {
                found.push(item.finding_at(line(tree), Rule::Errors, format!(
                    "`{name}` has a public field; read an error's what and where through methods, so a field can change without breaking its users"
                )));
            }
        }
        found
    }

    /// The items of every `impl` that `item`'s methods are read from: each
    /// whose type has its last name, and only those in its own file when
    /// another type of the crate shares the name.
    fn methods<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a Item> {
        let alone = self
            .types
            .iter()
            .filter(|other| other.name == item.name)
            .count()
            == 1;
        self.impls
            .iter()
            .filter(move |(at, implemented)| {
                implemented.self_name == item.name && (alone || at.file == item.file)
            })
            .flat_map(|(_, implemented)| implemented.body.iter())
    }

    /// Whether `item` has a method `method` that answers a `&'static str`.
    fn answers(&self, item: &Item, method: &str) -> bool {
        self.methods(item)
            .any(|inner| answers_a_word(inner, method))
    }

    /// Whether `item` has a method named `method`.
    fn has(&self, item: &Item, method: &str) -> bool {
        self.methods(item)
            .any(|inner| inner.keyword == "fn" && inner.name == method)
    }
}

/// The top level of a struct's fields: what is between its braces, or
/// between the parentheses of a tuple struct.
fn fields(item: &Item) -> Vec<TokenTree> {
    item.tokens
        .iter()
        .find_map(|tree| {
            group(Some(tree), Delimiter::Brace)
                .or_else(|| group(Some(tree), Delimiter::Parenthesis))
        })
        .unwrap_or_default()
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

/// Whether a trait's body has a method that waits and borrows its
/// receiver. One that takes `self` by value hands the value over, which no
/// reference can, so it has no forwards for `&` or `Arc` and no twin to
/// box it for: it is a consumer's hook, not a port.
fn waits_borrowed(body: &[TokenTree]) -> bool {
    let mut at = 0;
    while let Some(tree) = body.get(at) {
        at += 1;
        if !matches!(tree, TokenTree::Ident(word) if *word == "fn") {
            continue;
        }
        // The method is read from the token before its `fn`, so that an
        // `async` one is seen to wait. Any other token there is a word
        // such as `unsafe`, or the end of what came before, which neither
        // waits nor is the method's inputs.
        let start = at.saturating_sub(2);
        // It ends before the `;` or the body that ends it, which the next
        // turn steps over.
        let end = body
            .iter()
            .skip(at)
            .position(|tree| match tree {
                TokenTree::Punct(punct) => punct.as_char() == ';',
                TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
                _ => false,
            })
            .map_or(body.len(), |found| at + found);
        let method = body.get(start..end).unwrap_or_default();
        let by_value = method
            .iter()
            .find_map(|tree| group(Some(tree), Delimiter::Parenthesis))
            .is_some_and(|inputs| {
                matches!(written(&inputs).as_slice(), [first, ..] if first == "self")
                    || matches!(written(&inputs).as_slice(), [first, second, ..] if first == "mut" && second == "self")
            });
        if !by_value && waits(method) {
            return true;
        }
        at = end;
    }
    false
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
/// read. A trait whose every waiting method takes `self` by value is no
/// port, as [`waits_borrowed`] says. Not seen: a trait that waits only in a method a macro of the
/// crate's own writes, and a boxed future written out in a method's return
/// type without an alias.
fn ports(items: &[Item], port_crate: bool) -> Vec<Finding> {
    let mut found = Vec::new();
    for item in items {
        let name = &item.name;
        let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
        if item.keyword == "trait" && item.public && waits_borrowed(&body) {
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

/// The function that withholds a text, which only the crate that declares
/// it calls from an error's code.
const WITHHOLDS: &str = "withheld_text";

/// Whether `tokens`, however deep, name an error: a type whose name ends in
/// `Error`, or one of `errors`.
fn names_an_error(tokens: &[TokenTree], errors: &[&str]) -> bool {
    tokens.iter().any(|tree| match tree {
        TokenTree::Ident(ident) => {
            let name = ident.to_string();
            name.ends_with("Error") || errors.contains(&name.as_str())
        }
        TokenTree::Group(inner) => names_an_error(&trees(inner.stream()), errors),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// The line of every use of [`WITHHOLDS`] in `tokens`, however deep, called
/// or handed on, except where a function of that name is declared.
fn withholdings(tokens: &[TokenTree]) -> Vec<usize> {
    let mut lines = Vec::new();
    for (at, tree) in tokens.iter().enumerate() {
        match tree {
            TokenTree::Ident(ident) if ident == WITHHOLDS => {
                let declared = at
                    .checked_sub(1)
                    .is_some_and(|before| is_ident(tokens.get(before), "fn"));
                if !declared {
                    lines.push(line(tree));
                }
            }
            TokenTree::Group(inner) => lines.extend(withholdings(&trees(inner.stream()))),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
    lines
}

/// Where one crate's shipped items withhold a quote in an error's code by
/// hand rather than through `Quoted`.
///
/// An error's code is every `impl` of an error, which is a type whose name
/// ends in `Error` or one the crate implements `Error` for, and every other
/// function that names an error anywhere in its signature or its body:
/// where an error is made, a text withheld there is that error's quote.
/// Not seen: a helper that names no error and whose answer an error is
/// given later, a call a macro writes, and a function of another name that
/// withholds the same way.
fn quotes(all: &[Item]) -> Vec<Finding> {
    let impls: Vec<Implemented> = all
        .iter()
        .filter(|item| item.keyword == "impl")
        .map(implemented)
        .collect();
    let errors: Vec<&str> = impls
        .iter()
        .filter(|implemented| implemented.trait_name.as_deref() == Some("Error"))
        .map(|implemented| implemented.self_name.as_str())
        .collect();
    let mut code: Vec<&Item> = Vec::new();
    let mut methods: Vec<Item> = Vec::new();
    for (item, implemented) in all.iter().filter(|item| item.keyword == "impl").zip(&impls) {
        if implemented.self_name.ends_with("Error")
            || errors.contains(&implemented.self_name.as_str())
        {
            code.push(item);
        }
    }
    for item in all.iter().filter(|item| item.keyword == "trait") {
        let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
        methods.extend(items(&item.file, &body));
    }
    let free = all.iter().filter(|item| item.keyword == "fn");
    let inner = impls.iter().flat_map(|implemented| &implemented.body);
    code.extend(
        free.chain(inner)
            .chain(&methods)
            .filter(|item| item.keyword == "fn" && names_an_error(&item.tokens, &errors)),
    );
    let mut found = Vec::new();
    for item in code {
        for line in withholdings(&item.tokens) {
            found.push(item.finding_at(line, Rule::Quotes, format!(
                "`{WITHHOLDS}` in an error's code; hold the other system's words as a `lunarlight_withheld::Quoted`, which withholds them as it is made"
            )));
        }
    }
    found.sort_by(|one, other| (&one.file, one.line).cmp(&(&other.file, other.line)));
    found.dedup();
    found
}

/// The name of a crate's fixed bound written as a maximum or a limit:
/// `MOST_BYTES` for `MAX_BYTES`, `LIMIT_BYTES`, `LONGEST_BYTES`,
/// `DEEPEST_BYTES`, `BYTES_MAX`, `BYTES_LIMIT`, `BYTES_MOST` or
/// `BYTES_CEILING`. `None` for any other name, and for one of those words
/// alone.
fn most(name: &str) -> Option<String> {
    ["MAX_", "LIMIT_", "LONGEST_", "DEEPEST_"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
        .or_else(|| {
            ["_MAX", "_LIMIT", "_MOST", "_CEILING"]
                .iter()
                .find_map(|suffix| name.strip_suffix(suffix))
        })
        .filter(|what| !what.is_empty())
        .map(|what| format!("MOST_{what}"))
}

/// The public constants among one crate's shipped items that are named as
/// a maximum or a limit: a crate's own, an inherent `impl`'s and a
/// trait's, which are public as the trait is.
///
/// Not seen: a constant a macro writes, a `static`, and a bound a function
/// answers. Whether a bound a caller sets is a field of `Limits` is a
/// matter of review.
fn bounds(all: &[Item]) -> Vec<Finding> {
    let mut inner: Vec<Item> = Vec::new();
    for item in all {
        if item.keyword == "impl" {
            inner.extend(
                implemented(item)
                    .body
                    .into_iter()
                    .filter(|inner| inner.public),
            );
        } else if item.keyword == "trait" && item.public {
            let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
            inner.extend(items(&item.file, &body));
        }
    }
    all.iter()
        .filter(|item| item.public)
        .chain(&inner)
        .filter(|item| item.keyword == "const")
        .filter_map(|item| {
            let name = &item.name;
            most(name).map(|most| {
                item.finding(Rule::Bounds, format!(
                    "`{name}` is a fixed bound named as a maximum or a limit; name it `{most}`, as every component names one"
                ))
            })
        })
        .collect()
}

mod answered;
mod carried;
mod explained;
pub mod handed;
mod limits;

#[cfg(test)]
mod tests;
