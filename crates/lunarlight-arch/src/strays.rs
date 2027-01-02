//! Every test that makes a scripted fake ends it.
//!
//! testkit's `ScriptedHttp`, `ScriptedSql`, `ScriptedInfer`,
//! `ScriptedDialer`, `ScriptedStream` and `ScriptedWebSockets`, and
//! cassette's `Replay`, refuse what they hold no answer to, and the code
//! under test may well carry on after that: it tries again, falls back, or
//! answers with an error the test does not look at. Only `finish` says that
//! something strayed. So [`findings`] holds each function of test code that
//! makes one to end it with `.finish()`, or to build it with
//! `.strays_answered()`, which the HTTP fake offers to say that the test
//! lets a stray be refused and looks at what comes of it.
//!
//! A `ScriptedWebSocket` has no `finish` of its own, as the
//! `ScriptedWebSockets` that opens it ends it, so a test that makes one alone
//! is not held: what opens it is.
//!
//! Test code is what [`scratch`](crate::scratch) reads as test code: every
//! file of a package that is not shipped, and an item under `#[cfg(test)]`
//! in a file that is. A function makes a fake where it names one's path,
//! as `ScriptedSql::new` or `Replay::new`, or calls a helper of its package
//! that hands one back: a function of test code whose return type names a
//! fake, alone or in a tuple, or `Self` in an `impl`. A helper is not held itself; what calls it
//! is. A function ends what it makes where it calls `.finish(` or
//! `.strays_answered(`, or calls a function of its package that does. Whatever the `.finish(` is called on counts: a test that ends
//! another fake of testkit's and not its client is not told apart.
//!
//! A call is seen by its name, as `helper(…)`, `module::helper(…)`,
//! `Type::helper(…)` or `Self::helper(…)`, among the files built together:
//! the package's `src/`, or one test, example or bench with the files below
//! its directory. A helper reached as a method, `value.helper()`, is not
//! seen, and two functions of one name built together are taken for each
//! other. A fake made as
//! `Default::default()` is not seen, and neither is a doc test.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::source::{Attribute, all, group, is_ident, is_punct, line, trees};
use crate::twice;
use crate::workspace::{ReadError, Workspace};

/// The fakes that refuse what they were not scripted to answer.
const FAKES: &[&str] = &[
    "ScriptedHttp",
    "ScriptedSql",
    "ScriptedInfer",
    "ScriptedDialer",
    "ScriptedStream",
    "ScriptedWebSockets",
    "Replay",
];

/// The calls that end a fake: the one that says what strayed, and the one
/// that lets it.
const ENDS: &[&str] = &["finish", "strays_answered"];

/// Every function of the workspace's tests that makes a scripted fake and
/// does not end it, a sentence each.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn findings(workspace: &Workspace) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let mut built: BTreeMap<String, Vec<Function>> = BTreeMap::new();
        for file in all(package)? {
            let functions = built
                .entry(together(&package.directory, &file.path))
                .or_default();
            let label = workspace.label(&file.path);
            read_into(&label, &file.tokens, !file.shipped, functions);
        }
        for functions in built.values() {
            found.extend(unended_of(functions));
        }
    }
    Ok(found)
}

/// What `path` is built with, below a package's `directory`: `src`, or a
/// directory of `tests/`, `examples/` or `benches/` with its first name, so
/// `tests/table.rs` and `tests/table/model.rs` are built together. A file
/// outside the directory, a crate root kept elsewhere, is built alone.
#[must_use]
pub fn together(directory: &Path, path: &Path) -> String {
    let Ok(below) = path.strip_prefix(directory) else {
        return path.display().to_string();
    };
    let mut names = below.iter().filter_map(OsStr::to_str);
    match (names.next(), names.next()) {
        (Some("src") | None, _) | (Some(_), None) => "src".to_owned(),
        (Some(kind), Some(first)) => {
            format!("{kind}/{}", first.strip_suffix(".rs").unwrap_or(first))
        }
    }
}

/// One file of a package, as [`unended`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The file, as written from the workspace's root.
    pub file: String,
    /// Its text.
    pub text: String,
    /// Whether all of it is test code, and not only what is under
    /// `#[cfg(test)]`.
    pub test: bool,
}

/// Each function of test code among `sources`, the files built together, that makes
/// a fake and does not end it, a sentence each. A file that is not Rust
/// holds none: the rules over the sources name it.
#[must_use]
pub fn unended(sources: &[Source]) -> Vec<String> {
    let mut functions = Vec::new();
    for source in sources {
        if let Ok(stream) = source.text.parse::<TokenStream>() {
            read_into(&source.file, &trees(stream), source.test, &mut functions);
        }
    }
    unended_of(&functions)
}

/// Reads the functions of one file's `tokens` into `functions`, all of it
/// being test code where `test`, and else what is under `#[cfg(test)]`.
fn read_into(file: &str, tokens: &[TokenTree], test: bool, functions: &mut Vec<Function>) {
    let place = Place {
        file,
        owner: None,
        test,
    };
    walk(tokens, &place, functions);
}

/// [`unended`], over the functions of files built together.
fn unended_of(functions: &[Function]) -> Vec<String> {
    let helpers = grown(functions, |each| each.makes, |each| each.hands_on);
    let ending = grown(functions, |each| each.ends, |_| true);
    functions
        .iter()
        .filter(|each| !each.hands_on && !each.ends)
        .filter(|each| each.makes || each.calls.iter().any(|call| helpers.contains(call)))
        .filter(|each| !each.calls.iter().any(|call| ending.contains(call)))
        .map(|each| {
            format!(
                "{}:{}: `{}` makes a scripted fake and does not end it, so what it refused passes unseen; call its `finish()`, or build an HTTP fake with `.strays_answered()` where the refusal is what the test looks at",
                each.file, each.line, each.key
            )
        })
        .collect()
}

/// One function of test code, as the rule reads it.
#[derive(Debug, Default)]
struct Function {
    file: String,
    line: usize,
    /// `name`, or `Type::name` for one of an `impl`: how a call reaches it.
    key: String,
    /// Whether its return type names a fake, or `Self` in an `impl`.
    hands_on: bool,
    /// Whether it names a fake's constructor.
    makes: bool,
    /// Whether it calls `.finish(` or `.strays_answered(`.
    ends: bool,
    /// What it calls by name, each as the key of what it reaches.
    calls: BTreeSet<String>,
}

/// The keys of the functions that `kept` takes, and that are `seeded` or
/// call one whose key is among them.
fn grown(
    functions: &[Function],
    seeded: impl Fn(&Function) -> bool,
    kept: impl Fn(&Function) -> bool,
) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    loop {
        let before = keys.len();
        for each in functions.iter().filter(|each| kept(each)) {
            if seeded(each) || each.calls.iter().any(|call| keys.contains(call)) {
                keys.insert(each.key.clone());
            }
        }
        if keys.len() == before {
            return keys;
        }
    }
}

/// Where [`walk`] reads: in which file, in which type's `impl`, and
/// whether in test code.
#[derive(Clone)]
struct Place<'a> {
    file: &'a str,
    owner: Option<String>,
    test: bool,
}

/// Reads one nesting level of tokens into `functions`.
fn walk(tokens: &[TokenTree], place: &Place<'_>, functions: &mut Vec<Function>) {
    let mut at = 0;
    while let Some(tree) = tokens.get(at) {
        if let Some(attribute) = Attribute::at(tokens, at) {
            at = attribute.next;
            if let Some((code, end)) = attribute.tested(tokens) {
                let test = Place {
                    test: true,
                    ..place.clone()
                };
                walk(code, &test, functions);
                at = end;
            }
            continue;
        }
        if is_ident(Some(tree), "fn")
            && let Some(TokenTree::Ident(name)) = tokens.get(at + 1)
        {
            at = function(tokens, at, &name.to_string(), place, functions);
            continue;
        }
        if is_ident(Some(tree), "impl")
            && let Some((owner, body, end)) = twice::owner_of(tokens, at)
        {
            let within = Place {
                owner: Some(of_type(&owner).to_owned()),
                ..place.clone()
            };
            walk(&body, &within, functions);
            at = end;
            continue;
        }
        if let TokenTree::Group(inner) = tree {
            walk(&trees(inner.stream()), place, functions);
        }
        at += 1;
    }
}

/// The type an `impl` is of: `Type` for `Type` and for `<Type as Trait>`.
fn of_type(owner: &str) -> &str {
    owner
        .strip_prefix('<')
        .and_then(|inner| inner.split_once(" as "))
        .map_or(owner, |(of, _)| of)
}

/// Reads the function whose `fn` is at `at`, when it is test code, and
/// answers the index after it.
fn function(
    tokens: &[TokenTree],
    at: usize,
    name: &str,
    place: &Place<'_>,
    functions: &mut Vec<Function>,
) -> usize {
    let mut returning = false;
    let mut hands_on = false;
    let mut next = at + 2;
    while let Some(tree) = tokens.get(next) {
        next += 1;
        if is_punct(Some(tree), ';') {
            break;
        }
        if let Some(body) = group(Some(tree), Delimiter::Brace) {
            if place.test {
                let mut read = Function {
                    file: place.file.to_owned(),
                    line: tokens.get(at).map_or(0, line),
                    key: keyed(place.owner.as_deref(), name),
                    hands_on,
                    ..Function::default()
                };
                calls(&body, place.owner.as_deref(), &mut read);
                functions.push(read);
            }
            break;
        }
        returning |= is_punct(Some(tree), '>')
            && next
                .checked_sub(2)
                .is_some_and(|before| is_punct(tokens.get(before), '-'));
        hands_on |= returning
            && (names_a_fake(tree) || (place.owner.is_some() && is_ident(Some(tree), "Self")));
    }
    next
}

/// Whether `tree`, of a return type, is a fake's name, or a tuple that holds
/// one beside something else.
fn names_a_fake(tree: &TokenTree) -> bool {
    FAKES.iter().any(|fake| is_ident(Some(tree), fake))
        || group(Some(tree), Delimiter::Parenthesis)
            .is_some_and(|inner| inner.iter().any(names_a_fake))
}

/// How a call reaches a function named `name`, of `owner`'s `impl` where
/// it has one.
fn keyed(owner: Option<&str>, name: &str) -> String {
    owner.map_or_else(|| name.to_owned(), |owner| format!("{owner}::{name}"))
}

/// Whether `first` and `second`, one after the other, are the `::` of a
/// path.
fn colons(first: Option<&TokenTree>, second: Option<&TokenTree>) -> bool {
    is_punct(first, ':') && is_punct(second, ':')
}

/// Reads what a body makes, ends and calls into `read`, at every depth.
fn calls(tokens: &[TokenTree], owner: Option<&str>, read: &mut Function) {
    for (at, tree) in tokens.iter().enumerate() {
        let TokenTree::Ident(ident) = tree else {
            if let TokenTree::Group(inner) = tree {
                calls(&trees(inner.stream()), owner, read);
            }
            continue;
        };
        let name = ident.to_string();
        let pathed = colons(tokens.get(at + 1), tokens.get(at + 2));
        read.makes |= pathed && FAKES.contains(&name.as_str());
        if group(tokens.get(at + 1), Delimiter::Parenthesis).is_none() {
            continue;
        }
        let before = |back: usize| at.checked_sub(back).and_then(|place| tokens.get(place));
        if is_punct(before(1), '.') {
            read.ends |= ENDS.contains(&name.as_str());
            continue;
        }
        let path = colons(before(2), before(1));
        let of = match before(3) {
            Some(TokenTree::Ident(of)) if path => Some(of.to_string()),
            _ => None,
        };
        let key = match of.as_deref() {
            Some("Self") => keyed(owner, &name),
            Some(of) if of.starts_with(char::is_uppercase) => keyed(Some(of), &name),
            _ => name,
        };
        read.calls.insert(key);
    }
}

#[cfg(test)]
mod tests;
