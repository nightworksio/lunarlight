//! The rule that keeps one function from being written twice.
//!
//! A helper written again in a second crate is a second place to mend and a
//! second answer to drift: the copies disagree before anyone notices, and a
//! user who takes one crate cannot tell which copy is the right one. So
//! every `fn` item of the workspace that has a body is read as tokens, its
//! body is written in a normal form, and two functions whose normal forms
//! are the same are named, unless the checked-in list of known copies holds
//! them. A closure is part of the body it is written in, and is not
//! compared alone.
//!
//! The normal form is the body's tokens with each name the function binds,
//! its parameters and its locals, written as the place it is first seen,
//! the parameters first in their order: `{ let total = a + b; total }` and
//! `{ let sum = x + y; sum }` are one body. A name that says what is done
//! is kept as it is written: a type, a path, a constant, a field after `.`
//! or before the `:` of a struct's literal, a function or a macro that is
//! called, and every keyword and primitive type. Literals are kept too, so
//! two functions that differ only in a message or a bound are two
//! functions, and statements are read in their order.
//!
//! A call of a function of the same file, by its name, through `self.` or
//! `Self::`, or by the path the file names it by below a module or a type
//! of its own, `service::run`, is written with the mark of the callee's
//! body, its own calls written so in turn, a few calls deep. A helper of
//! one module is often named as another's, `read` or `parse`, and does
//! another thing: two bodies that call each their own `read` are two
//! bodies, and two that call copies of one `read` are still copies.
//!
//! Every `.rs` file of a crate is read: its `src/` with its test modules,
//! its `tests/`, `benches/` and `examples/`, and the targets of a fuzz
//! harness. A test helper copied into a third crate is as much a copy as a
//! shipped one, and most copies are test helpers. Two copies in one crate
//! are named as two in two crates are: a helper shared within one crate
//! costs a `use`. Only two functions of one file are not a pair: there the
//! second sits beside the first, and what repeats there is mostly one
//! method of one trait implemented for several types.
//!
//! A constant of a module of the file, `const` or `static`, is written with
//! the mark of its value wherever the file's functions read it by its name
//! alone: two files that each read a table of their own the same way,
//! `WORDS[reason]`, are not one body, and two that read copies of one table
//! the same way are still copies.
//!
//! A body below [`FLOOR`] tokens is passed over: `self.0.len()` is the same
//! everywhere it is written, and says nothing. A helper, a function of a
//! module and not of an `impl` or a `trait`, in what a crate ships, is
//! compared from [`HELPER_FLOOR`]: one line of it is what another crate
//! would call, and a second copy of it is a second place to mend. What a
//! crate ships is its `src/` but the modules and items under
//! `#[cfg(test)]`, so a method, a test's fixture and a fuzz target keep the
//! floor of twenty.
//!
//! The list of known copies, `twice.txt` beside this crate's manifest, is
//! a text of groups, each opened by comment lines that say why its copies
//! are there: the item of the duplication audit that takes them out, or
//! why they stay apart. Each further line of a group is one function, as
//! [`Function::label`] names it. A pair of copies that no group holds
//! fails, and so does a line whose function is no longer the copy of
//! another of its group, so the list only shrinks: the change that takes a
//! copy out takes its line out with it.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};

use proc_macro2::{Delimiter, Ident, Spacing, TokenStream, TokenTree};

use crate::source::{
    Attribute, group, is_cfg_test, is_ident, is_punct, item_end, line, read, shipped, trees,
};
use crate::workspace::{Package, ReadError, Workspace, entries};

/// The fewest tokens of a body, in its normal form, that are compared. On
/// the workspace, a floor of 15 still pairs one-line constructors and
/// builders of unrelated types, and from 20 every pair found is a copy. The
/// TypeScript check holds the same floor.
pub const FLOOR: usize = 20;

/// How many calls down a callee's mark is read: the mark of a body that
/// calls a function of its own file holds that function's body as it
/// resolves, to this depth, which a recursive function stops at.
const DEPTH: usize = 4;

/// The fewest tokens of a helper's body that are compared: a function of a
/// module in what a crate ships. A one-line helper, as the host's source of
/// random bytes is, says what it does where a one-line method of a type
/// says only what its type holds. The TypeScript check holds the same floor
/// for its helpers.
pub const HELPER_FLOOR: usize = 8;

/// One function of the workspace, as the rule compares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// The file, as written from the workspace's root.
    pub file: String,
    /// Its name within the file: `name`, `Type::name`, `<Type as
    /// Trait>::name`, each after the inline modules and functions it is
    /// written in. A second function of one name in one file is `name#2`.
    pub name: String,
    /// The line its `fn` is on.
    pub line: usize,
    /// Its body in the normal form.
    pub body: Vec<String>,
    /// Whether it is a helper, compared from [`HELPER_FLOOR`]: a function
    /// of a module, not of an `impl` or a `trait`, in a file its crate
    /// ships and under no `#[cfg(test)]`.
    pub helper: bool,
}

impl Function {
    /// How the list of known copies names it: `file:name`.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}:{}", self.file, self.name)
    }
}

/// The keywords and primitive types, which say what is done and are kept
/// wherever they are written.
const KEPT: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "yield", "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize",
    "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64", "_",
];

/// A function as [`walk`] finds it, before the calls of its file are
/// marked.
struct Found {
    name: String,
    line: usize,
    parameters: Vec<TokenTree>,
    body: Vec<TokenTree>,
    /// Whether it is written in an `impl` or a `trait`, where `self.` and
    /// `Self::` reach it, and not as a function of a module.
    method: bool,
    /// Whether it is under a `#[cfg(test)]`.
    test: bool,
}

/// What [`walk`] finds in one file.
#[derive(Default)]
struct Reading {
    found: Vec<Found>,
    /// Each constant of a module, by its name, with its value's tokens as
    /// text.
    constants: Vec<(String, Vec<String>)>,
}

/// Where the level [`walk`] reads sits: in a module, in an `impl` or a
/// `trait`, or in a function's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Module,
    Owner,
    Body,
}

/// Every function with a body that one file's text holds. A file that is
/// not Rust holds none: the source rules name it. `shipped` says whether
/// the file is one its crate ships from its `src/`, but a module under
/// `#[cfg(test)]`, where a function of a module is a helper.
#[must_use]
pub fn functions(file: &str, text: &str, shipped: bool) -> Vec<Function> {
    let Ok(stream) = text.parse::<TokenStream>() else {
        return Vec::new();
    };
    let mut reading = Reading::default();
    walk(&trees(stream), &[], Level::Module, false, &mut reading);
    let kept: BTreeSet<&str> = reading
        .found
        .iter()
        .filter(|each| !each.method)
        .map(|each| simple(&each.name))
        .collect();
    let bodies: Vec<Vec<String>> = reading
        .found
        .iter()
        .map(|each| normal(&each.parameters, &each.body, &kept))
        .collect();
    let values = marks(
        reading
            .constants
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_slice())),
    );
    // A callee's mark is that of its body as it resolves in turn, so that
    // two callers of copies that call helpers of their own are told apart
    // as far as [`DEPTH`] calls down.
    let mut resolving = bodies.clone();
    for _ in 0..DEPTH {
        let of_kind = |method: bool| {
            reading
                .found
                .iter()
                .zip(&resolving)
                .filter(move |(each, _)| each.method == method)
                .map(|(each, body)| (simple(&each.name), body.as_slice()))
        };
        let free = marks(of_kind(false));
        let methods = marks(of_kind(true));
        let named = marks(
            reading
                .found
                .iter()
                .zip(&resolving)
                .map(|(each, body)| (each.name.as_str(), body.as_slice())),
        );
        let marks = Marks {
            free: &free,
            methods: &methods,
            named: &named,
            values: &values,
        };
        resolving = bodies.iter().map(|body| resolved(body, &marks)).collect();
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    reading
        .found
        .iter()
        .zip(resolving)
        .map(|(each, body)| {
            let count = seen.entry(each.name.clone()).or_default();
            *count += 1;
            Function {
                file: file.to_owned(),
                name: if *count > 1 {
                    format!("{}#{count}", each.name)
                } else {
                    each.name.clone()
                },
                line: each.line,
                body,
                helper: shipped && !each.method && !each.test,
            }
        })
        .collect()
}

/// The mark of the bodies each name is given in a file, all of them
/// together.
fn marks<'a, 'b>(named: impl Iterator<Item = (&'a str, &'b [String])>) -> BTreeMap<&'a str, u64> {
    let mut bodies: BTreeMap<&str, Vec<&[String]>> = BTreeMap::new();
    for (name, body) in named {
        bodies.entry(name).or_default().push(body);
    }
    bodies
        .into_iter()
        .map(|(name, all)| {
            let mut hasher = DefaultHasher::new();
            all.hash(&mut hasher);
            (name, hasher.finish())
        })
        .collect()
}

/// A function's name alone, as a call writes it.
fn simple(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or_default()
}

/// The marks of one file's bodies, by how a call reaches each.
struct Marks<'m, 'a> {
    /// A function of a module, by its name alone.
    free: &'m BTreeMap<&'a str, u64>,
    /// A method, by its name alone.
    methods: &'m BTreeMap<&'a str, u64>,
    /// Every function, by the path below the file it is named by, such as
    /// `service::run` or `Reader::new`.
    named: &'m BTreeMap<&'a str, u64>,
    /// A constant of a module, by its name alone.
    values: &'m BTreeMap<&'a str, u64>,
}

/// A body with each call of a function of its own file written with the
/// mark of the callee's body: by its name alone for a function of a
/// module, through `self.` or `Self::` for a method, and through the path
/// of a module or a type of the file, `owner::name`, where the file names
/// a function so. A function of a module named alone where it is not
/// called, as one handed to `map` is, is written with its mark too, and so
/// is a constant of a module of the file, read by its name alone, with the
/// mark of its value.
fn resolved(body: &[String], marks: &Marks<'_, '_>) -> Vec<String> {
    body.iter()
        .enumerate()
        .map(|(at, token)| {
            let back = |by: usize| {
                at.checked_sub(by)
                    .and_then(|before| body.get(before))
                    .map(String::as_str)
            };
            let reached = matches!(back(1), Some("." | ":"));
            let on_self = (back(1) == Some(".") && back(2) == Some("self"))
                || (back(1) == Some(":") && back(3) == Some("Self"));
            // `owner::name`, where the file has a function of that path.
            let owned = (back(1) == Some(":") && back(2) == Some(":"))
                .then(|| back(3))
                .flatten()
                .and_then(|owner| marks.named.get(format!("{owner}::{token}").as_str()));
            let mark = match body.get(at + 1).map(String::as_str) {
                Some("(") if on_self => marks.methods.get(token.as_str()),
                Some("(") if owned.is_some() => owned,
                _ if reached => None,
                // A path, a macro and a field of a struct's literal name no
                // function of the file.
                Some(":" | "!") => None,
                // A name called, handed on or read: a constant called is a
                // function's pointer, so a constant's mark comes first.
                _ => marks
                    .values
                    .get(token.as_str())
                    .or_else(|| marks.free.get(token.as_str())),
            };
            mark.map_or_else(|| token.clone(), |mark| format!("{token}@{mark:016x}"))
        })
        .collect()
}

/// Reads one nesting level into `reading`. `within` names what encloses
/// the level, `level` says where it sits, and `test` whether it is under a
/// `#[cfg(test)]`.
fn walk(tokens: &[TokenTree], within: &[String], level: Level, test: bool, reading: &mut Reading) {
    let mut at = 0;
    while let Some(tree) = tokens.get(at) {
        if let Some(attribute) = Attribute::at(tokens, at) {
            at = attribute.next;
            if is_cfg_test(&attribute.body) {
                let end = if attribute.inner {
                    tokens.len()
                } else {
                    item_end(tokens, at).unwrap_or(at)
                };
                walk(
                    tokens.get(at..end).unwrap_or_default(),
                    within,
                    level,
                    true,
                    reading,
                );
                at = end;
            }
            continue;
        }
        let next = at + 1;
        if let Some(end) = function(tokens, at, within, level, test, reading) {
            at = end;
            continue;
        }
        if (is_ident(Some(tree), "impl") || is_ident(Some(tree), "trait"))
            && let Some((owner, body, end)) = owner_of(tokens, at)
        {
            walk(
                &body,
                &[qualified(within, &owner)],
                Level::Owner,
                test,
                reading,
            );
            at = end;
            continue;
        }
        if is_ident(Some(tree), "mod")
            && let (Some(TokenTree::Ident(name)), Some(body)) = (
                tokens.get(next),
                group(tokens.get(next + 1), Delimiter::Brace),
            )
        {
            let within = [qualified(within, &name.to_string())];
            walk(&body, &within, Level::Module, test, reading);
            at = next + 2;
            continue;
        }
        // What a constant's value holds is read on as the module's: a
        // function written in its block is a function of the file.
        if level == Level::Module
            && (is_ident(Some(tree), "const") || is_ident(Some(tree), "static"))
            && let Some(found) = constant(tokens, next)
        {
            reading.constants.push(found);
        }
        if let TokenTree::Group(inner) = tree {
            walk(&trees(inner.stream()), within, level, test, reading);
        }
        at = next;
    }
}

/// Reads the function whose `fn` is at `at` into `reading`, with what its
/// body holds, and answers the index after it; `None` where no function
/// starts at `at`. A function with no body, as a trait's may be, is passed
/// over and not read.
fn function(
    tokens: &[TokenTree],
    at: usize,
    within: &[String],
    level: Level,
    test: bool,
    reading: &mut Reading,
) -> Option<usize> {
    let tree = tokens.get(at)?;
    let Some(TokenTree::Ident(name)) = tokens.get(at + 1) else {
        return None;
    };
    if !is_ident(Some(tree), "fn") {
        return None;
    }
    let (parameters, body, end) = signature(tokens, at + 2);
    if let Some(body) = body {
        let name = qualified(within, &name.to_string());
        reading.found.push(Found {
            name: name.clone(),
            line: line(tree),
            parameters,
            body: body.clone(),
            method: level == Level::Owner,
            test,
        });
        walk(&body, &[name], Level::Body, test, reading);
    }
    Some(end)
}

/// The name of a constant whose `const` or `static` is just before `from`,
/// and its value's tokens as text. `None` for a `const fn`, a `const _`,
/// and what has no value.
///
/// The value starts after the first `=` outside the type's angle brackets,
/// where `Iterator<Item = u8>` writes one of its own, and ends at the
/// item's `;`: a `;` of the value is in a block or a bracket, and so is one
/// of the type.
fn constant(tokens: &[TokenTree], from: usize) -> Option<(String, Vec<String>)> {
    let named = from + usize::from(is_ident(tokens.get(from), "mut"));
    let [TokenTree::Ident(name), colon, rest @ ..] = tokens.get(named..)? else {
        return None;
    };
    if name == "_" || !is_punct(Some(colon), ':') {
        return None;
    }
    let end = rest.iter().position(|tree| is_punct(Some(tree), ';'))?;
    let mut item = rest.get(..end)?.iter();
    let mut depth = 0_usize;
    let mut previous = None;
    while let Some(tree) = item.next() {
        if depth == 0 && is_punct(Some(tree), '=') {
            return Some((name.to_string(), item.map(ToString::to_string).collect()));
        }
        if is_punct(Some(tree), '<') {
            depth += 1;
        } else if is_punct(Some(tree), '>') && !is_punct(previous, '-') {
            depth = depth.saturating_sub(1);
        }
        previous = Some(tree);
    }
    None
}

/// `name` after what encloses it.
fn qualified(within: &[String], name: &str) -> String {
    within
        .iter()
        .map(String::as_str)
        .chain([name])
        .collect::<Vec<_>>()
        .join("::")
}

/// What follows a function's name: its parameters, its body when it has
/// one, and the index after it.
fn signature(tokens: &[TokenTree], from: usize) -> (Vec<TokenTree>, Option<Vec<TokenTree>>, usize) {
    let mut parameters = None;
    let mut at = from;
    while let Some(tree) = tokens.get(at) {
        at += 1;
        match tree {
            TokenTree::Punct(punct) if punct.as_char() == ';' => break,
            TokenTree::Group(inner) if inner.delimiter() == Delimiter::Brace => {
                return (
                    parameters.unwrap_or_default(),
                    Some(trees(inner.stream())),
                    at,
                );
            }
            TokenTree::Group(inner) if inner.delimiter() == Delimiter::Parenthesis => {
                parameters.get_or_insert_with(|| trees(inner.stream()));
            }
            _ => {}
        }
    }
    (parameters.unwrap_or_default(), None, at)
}

/// The name an `impl` or a `trait` gives the functions in its body, the
/// body, and the index after it: `Type`, or `<Type as Trait>` for a
/// trait's implementation. `None` when no body follows, as for an `impl
/// Trait` in a type.
pub(crate) fn owner_of(tokens: &[TokenTree], at: usize) -> Option<(String, Vec<TokenTree>, usize)> {
    let keyword = tokens.get(at)?;
    let mut depth = 0_usize;
    let mut bounds = false;
    let mut sides: Vec<Option<String>> = vec![None];
    let mut previous: Option<&TokenTree> = None;
    for (offset, tree) in tokens.get(at + 1..)?.iter().enumerate() {
        match tree {
            TokenTree::Group(inner) if inner.delimiter() == Delimiter::Brace => {
                let owner = match sides.as_slice() {
                    [Some(named)] => named.clone(),
                    [Some(implemented), Some(of_type)] if is_ident(Some(keyword), "impl") => {
                        format!("<{of_type} as {implemented}>")
                    }
                    _ => return None,
                };
                return Some((owner, trees(inner.stream()), at + 2 + offset));
            }
            TokenTree::Punct(punct) if punct.as_char() == ';' => return None,
            TokenTree::Punct(punct) if punct.as_char() == '<' => depth += 1,
            TokenTree::Punct(punct) if punct.as_char() == '>' && !is_punct(previous, '-') => {
                depth = depth.saturating_sub(1);
            }
            TokenTree::Ident(ident) if depth == 0 && !bounds => {
                let word = ident.to_string();
                if word == "for" {
                    sides.push(None);
                } else if word == "where" {
                    bounds = true;
                } else if !KEPT.contains(&word.as_str())
                    && let Some(side) = sides.last_mut()
                {
                    *side = Some(word);
                }
            }
            _ => {}
        }
        previous = Some(tree);
    }
    None
}

/// A body in its normal form: its tokens as text, a group's delimiters
/// among them, and each name it binds written as the place it was first
/// seen, the parameters' names first, in their order. A name of `kept`,
/// the functions of its file, is written as itself where neither a
/// parameter nor a pattern of the body binds it.
#[must_use]
pub fn normal(parameters: &[TokenTree], body: &[TokenTree], kept: &BTreeSet<&str>) -> Vec<String> {
    let mut names = Names::new(kept);
    patterns(body, &mut names.bound);
    for parameter in parameters.split(|tree| is_punct(Some(tree), ',')) {
        let colon = parameter
            .iter()
            .position(|tree| is_punct(Some(tree), ':'))
            .unwrap_or(parameter.len());
        bound(parameter.get(..colon).unwrap_or_default(), &mut |name| {
            names.place(&name);
        });
    }
    let mut written = Vec::new();
    write(body, &mut names, &mut written);
    written
}

/// The names a function binds, by the place each was first seen, and the
/// names of the functions of its file, which it reads as themselves.
struct Names<'a> {
    places: BTreeMap<String, usize>,
    kept: &'a BTreeSet<&'a str>,
    /// What the patterns of the body bind, which hides a function of one
    /// name.
    bound: BTreeSet<String>,
}

impl<'a> Names<'a> {
    fn new(kept: &'a BTreeSet<&'a str>) -> Self {
        Self {
            places: BTreeMap::new(),
            kept,
            bound: BTreeSet::new(),
        }
    }

    fn place(&mut self, name: &str) -> String {
        let next = self.places.len();
        format!("${}", self.places.entry(name.to_owned()).or_insert(next))
    }

    /// Whether `name` is written as a place: it is bound, or names no
    /// function of the file.
    fn placed(&self, name: &str) -> bool {
        self.places.contains_key(name) || self.bound.contains(name) || !self.kept.contains(name)
    }
}

/// Hands `take` the names a pattern binds, in their order.
fn bound(pattern: &[TokenTree], take: &mut dyn FnMut(String)) {
    for (at, tree) in pattern.iter().enumerate() {
        match tree {
            TokenTree::Ident(ident) if binds(ident, pattern, at) => take(ident.to_string()),
            TokenTree::Group(inner) => bound(&trees(inner.stream()), take),
            _ => {}
        }
    }
}

/// Takes the names the patterns of a body bind, at every nesting level:
/// after `let` and `for`, between the bars of a closure, and before the
/// `=>` of a match's arm.
fn patterns(tokens: &[TokenTree], names: &mut BTreeSet<String>) {
    for (at, tree) in tokens.iter().enumerate() {
        let rest = tokens
            .get(at..)
            .and_then(|here| here.get(1..))
            .unwrap_or_default();
        let pattern = if is_ident(Some(tree), "let") {
            // `let name: Type = value;`, `let name = value;` and `let name;`,
            // where `Path::Variant(name)` is a pattern too.
            let typed = |at: usize| {
                let tree = rest.get(at);
                is_punct(tree, ':')
                    && !joint(tree, ':')
                    && !joint(at.checked_sub(1).and_then(|before| rest.get(before)), ':')
            };
            (0..rest.len())
                .find(|at| {
                    is_punct(rest.get(*at), '=') || is_punct(rest.get(*at), ';') || typed(*at)
                })
                .and_then(|end| rest.get(..end))
        } else if is_ident(Some(tree), "for") {
            rest.iter()
                .position(|tree| is_ident(Some(tree), "in"))
                .and_then(|end| rest.get(..end))
        } else if let Some(parameters) = closure(tokens, at) {
            for pattern in parameters {
                bound(tokens.get(pattern).unwrap_or_default(), &mut |name| {
                    names.insert(name);
                });
            }
            None
        } else if joint(Some(tree), '=') && is_punct(tokens.get(at + 1), '>') {
            let arm = tokens.get(..at).unwrap_or_default();
            let start = arm
                .iter()
                .rposition(|tree| {
                    is_punct(Some(tree), ',') || group(Some(tree), Delimiter::Brace).is_some()
                })
                .map_or(0, |end| end + 1);
            arm.get(start..)
        } else {
            None
        };
        bound(pattern.unwrap_or_default(), &mut |name| {
            names.insert(name);
        });
        if let TokenTree::Group(inner) = tree {
            patterns(&trees(inner.stream()), names);
        }
    }
}

/// Where the patterns of a closure's parameters are, if `tokens[at]` is
/// the bar that opens one: each from the start of its parameter to the `:`
/// of its type, or to the parameter's end where it has none. A comma
/// between a type's `<` and `>` parts no parameter.
fn closure(tokens: &[TokenTree], at: usize) -> Option<Vec<Range<usize>>> {
    let before = at.checked_sub(1).and_then(|before| tokens.get(before));
    let opens = is_punct(tokens.get(at), '|')
        && (before.is_none()
            || is_punct(before, ',')
            || is_punct(before, '=')
            || is_ident(before, "move"));
    if !opens {
        return None;
    }
    let mut patterns = Vec::new();
    let mut start = None;
    let mut typed = false;
    let mut depth = 0_usize;
    let mut previous = tokens.get(at);
    for (here, tree) in tokens.iter().enumerate().skip(at + 1) {
        let first = *start.get_or_insert(here);
        if depth == 0 && (is_punct(Some(tree), '|') || is_punct(Some(tree), ',')) {
            if !typed {
                patterns.push(first..here);
            }
            if is_punct(Some(tree), '|') {
                return Some(patterns);
            }
            start = None;
            typed = false;
        } else if is_punct(Some(tree), ':') && !joint(Some(tree), ':') && !joint(previous, ':') {
            if !typed {
                patterns.push(first..here);
            }
            typed = true;
        } else if is_punct(Some(tree), '<') {
            depth += 1;
        } else if is_punct(Some(tree), '>') && !is_punct(previous, '-') {
            depth = depth.saturating_sub(1);
        }
        previous = Some(tree);
    }
    None
}

/// Writes one nesting level of a body. A name in a closure's parameter is
/// read in the tokens up to its pattern's end, so `|name: Type|` binds
/// `name` as `let name: Type` does, where `Self { name: value }` names a
/// field.
fn write(tokens: &[TokenTree], names: &mut Names<'_>, written: &mut Vec<String>) {
    let mut patterns = Vec::new();
    for at in 0..tokens.len() {
        patterns.extend(closure(tokens, at).unwrap_or_default());
    }
    for (at, tree) in tokens.iter().enumerate() {
        let read = patterns
            .iter()
            .find(|pattern| pattern.contains(&at))
            .map_or(tokens, |pattern| {
                tokens.get(..pattern.end).unwrap_or_default()
            });
        match tree {
            TokenTree::Group(inner) => {
                let (open, close) = match inner.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                written.push(open.to_owned());
                write(&trees(inner.stream()), names, written);
                written.push(close.to_owned());
            }
            TokenTree::Ident(ident)
                if binds(ident, read, at) && names.placed(&ident.to_string()) =>
            {
                written.push(names.place(&ident.to_string()));
            }
            _ => written.push(tree.to_string()),
        }
    }
}

/// Whether `ident`, the name at `at` of `tokens`, is one a function binds
/// or reads as a local: a name in lower case that is neither a keyword nor
/// a primitive type, not reached through `.`, `::` or a lifetime's `'`,
/// not followed by `::`, by `!` or by the parentheses of a call, and not a
/// field named in a struct's literal.
fn binds(ident: &Ident, tokens: &[TokenTree], at: usize) -> bool {
    let word = ident.to_string();
    let word = word.trim_start_matches("r#");
    let lower = word
        .chars()
        .next()
        .is_some_and(|first| first.is_lowercase() || first == '_');
    if !lower || KEPT.contains(&word) {
        return false;
    }
    let before = |back: usize| {
        at.checked_sub(back)
            .and_then(|previous| tokens.get(previous))
    };
    let after = tokens.get(at + 1);
    // `a.b` reaches a field and `a::b` an item, where `..b` is a range.
    let reached = (is_punct(before(1), '.') && !joint(before(2), '.'))
        || (is_punct(before(1), ':') && joint(before(2), ':'))
        || is_punct(before(1), '\'');
    let leads =
        joint(after, ':') || is_punct(after, '!') || group(after, Delimiter::Parenthesis).is_some();
    // `Self { name: value }` names a field, where `let name: Type` binds a
    // local. A closure's parameter is read up to its pattern's end, before
    // its type's `:`.
    let field = is_punct(after, ':')
        && !["let", "mut", "ref"]
            .iter()
            .any(|word| is_ident(before(1), word));
    !reached && !leads && !field
}

/// Whether `tree` is `character` written as the first of two, as the first
/// `:` of `::` and the first `.` of `..` are.
fn joint(tree: Option<&TokenTree>, character: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == character && punct.spacing() == Spacing::Joint)
}

/// Every set of functions in more than one file with one body of at least
/// [`FLOOR`] tokens, or [`HELPER_FLOOR`] of a helper, each set in the order
/// of its labels, and the sets in the order of their first.
#[must_use]
pub fn copies(functions: &[Function]) -> Vec<Vec<&Function>> {
    let mut by_body: BTreeMap<&[String], Vec<&Function>> = BTreeMap::new();
    for function in functions.iter().filter(|function| {
        function.body.len() >= if function.helper { HELPER_FLOOR } else { FLOOR }
    }) {
        by_body.entry(&function.body).or_default().push(function);
    }
    let mut sets: Vec<Vec<&Function>> = by_body
        .into_values()
        .filter(|set| {
            set.iter()
                .any(|function| set.first().is_some_and(|first| first.file != function.file))
        })
        .map(|mut set| {
            set.sort_by_key(|function| function.label());
            set
        })
        .collect();
    sets.sort_by_key(|set| set.first().map(|first| first.label()));
    sets
}

/// One group of the list of known copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// Why the copies are there: the comment lines above the group, without
    /// their `#`, joined.
    pub reason: String,
    /// The functions, as [`Function::label`] names them.
    pub labels: Vec<String>,
}

/// A group of the list as it is read, with the line it opens on.
struct Open {
    reason: String,
    labels: Vec<String>,
    line: usize,
}

/// The groups of the list of known copies.
///
/// A group is one or more comment lines, which start with `#`, and then one
/// label a line; a blank line ends it. Comment lines with no label after
/// them say what the list is, and are no group.
///
/// # Errors
///
/// A sentence for each group without a reason or with one label only, and
/// for a comment among a group's labels.
pub fn known(text: &str) -> Result<Vec<Known>, Vec<String>> {
    let mut groups = Vec::new();
    let mut wrong = Vec::new();
    let mut current: Option<Open> = None;
    for (index, raw) in text.lines().chain([""]).enumerate() {
        let number = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            match current.take() {
                // Comment lines alone say what the list is, and hold no group.
                Some(open) if open.labels.is_empty() => {}
                Some(open) if open.reason.is_empty() => wrong.push(format!(
                    "line {}: a group of known copies says why they are there in a `#` line above it",
                    open.line
                )),
                Some(open) if open.labels.len() < 2 => wrong.push(format!(
                    "line {}: a group of known copies names at least two functions",
                    open.line
                )),
                Some(open) => groups.push(Known {
                    reason: open.reason,
                    labels: open.labels,
                }),
                None => {}
            }
            continue;
        }
        let open = current.get_or_insert_with(|| Open {
            reason: String::new(),
            labels: Vec::new(),
            line: number,
        });
        match trimmed.strip_prefix('#') {
            Some(comment) if open.labels.is_empty() => {
                if !open.reason.is_empty() {
                    open.reason.push(' ');
                }
                open.reason.push_str(comment.trim());
            }
            Some(_) => wrong.push(format!(
                "line {number}: a group's reason is written above its labels"
            )),
            None => open.labels.push(trimmed.to_owned()),
        }
    }
    if wrong.is_empty() {
        Ok(groups)
    } else {
        Err(wrong)
    }
}

/// What the copies found and the known groups disagree on, a sentence
/// each: a pair of copies in two files that no group holds, and a label of
/// a group whose function is the copy of no other function of its group.
#[must_use]
pub fn compare(found: &[Vec<&Function>], known: &[Known]) -> Vec<String> {
    let group_of: BTreeMap<&str, usize> = known
        .iter()
        .enumerate()
        .flat_map(|(index, group)| {
            group
                .labels
                .iter()
                .map(move |label| (label.as_str(), index))
        })
        .collect();
    let mut sentences = Vec::new();
    let mut paired: Vec<String> = Vec::new();
    for set in found {
        for (first, a) in set.iter().enumerate() {
            for b in set.iter().skip(first + 1).filter(|b| b.file != a.file) {
                let (one, other) = (a.label(), b.label());
                let held = group_of
                    .get(one.as_str())
                    .is_some_and(|group| group_of.get(other.as_str()) == Some(group));
                if held {
                    paired.extend([one, other]);
                } else {
                    sentences.push(format!(
                        "{}:{}: `{}` is written again at {}:{} as `{}`; call one from the other, or move it to a crate at or below both (SPEC 2.2) and call it from each",
                        a.file, a.line, a.name, b.file, b.line, b.name
                    ));
                }
            }
        }
    }
    for label in known.iter().flat_map(|group| &group.labels) {
        if !paired.contains(label) {
            sentences.push(format!(
                "the known copy {label} is not the copy of another of its group any more; take its line out of the list"
            ));
        }
    }
    sentences
}

/// Every function of the workspace that has a body, as [`functions`] reads
/// each file, a function of a module being a helper where its file is one
/// its crate ships from its `src/`, which a fuzz target and an example are
/// not.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn every(workspace: &Workspace) -> Result<Vec<Function>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let source = package.directory.join("src");
        let shipped: Vec<PathBuf> = shipped(package)?
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| path.starts_with(&source))
            .collect();
        for path in files(package)? {
            found.extend(functions(
                &workspace.label(&path),
                &read(&path)?,
                shipped.contains(&path),
            ));
        }
    }
    Ok(found)
}

/// What the rule finds in the workspace against `list`, the text of the
/// list of known copies, a sentence each: what [`known`] refuses in the
/// list, or else what [`compare`] finds.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn findings(workspace: &Workspace, list: &str) -> Result<Vec<String>, ReadError> {
    match known(list) {
        Ok(known) => Ok(compare(&copies(&every(workspace)?), &known)),
        Err(wrong) => Ok(wrong),
    }
}

/// Every `.rs` file of a package, sorted: what lies under its directory,
/// and a crate root outside it.
pub(crate) fn files(package: &Package) -> Result<Vec<PathBuf>, ReadError> {
    let mut paths = Vec::new();
    collect(&package.directory, &mut paths)?;
    paths.extend(
        package
            .roots
            .iter()
            .filter(|root| !root.starts_with(&package.directory))
            .cloned(),
    );
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Every `.rs` file under `directory`, but in a `target/`, and in a
/// directory with a manifest of its own, which is a package to itself.
fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    for path in entries(directory)? {
        if path.is_dir() {
            let apart = path.file_name().is_some_and(|name| name == "target")
                || path.join("Cargo.toml").is_file();
            if !apart {
                collect(&path, files)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
