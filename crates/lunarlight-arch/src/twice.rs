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
//! A call of a function of the same file, by its name or through `self.`
//! or `Self::`, is written with the mark of the callee's body. A helper of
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
//! A body below [`FLOOR`] tokens is passed over: `self.0.len()` is the same
//! everywhere it is written, and says nothing.
//!
//! The list of known copies, `twice.txt` beside this crate's manifest, is
//! a text of groups, each opened by comment lines that say why its copies
//! are there: the item of the duplication audit that takes them out, or
//! why they stay apart. Each further line of a group is one function, as
//! [`Function::label`] names it. A pair of copies that no group holds
//! fails, and so does a line whose function is no longer the copy of
//! another of its group, so the list only shrinks: the change that takes a
//! copy out takes its line out with it.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

use crate::source::{group, is_ident, is_punct, line, read, trees};
use crate::workspace::{Package, ReadError, Workspace, entries};

/// The fewest tokens of a body, in its normal form, that are compared. On
/// the workspace, a floor of 15 still pairs one-line constructors and
/// builders of unrelated types, and from 20 every pair found is a copy. The
/// PHP and the TypeScript checks hold the same floor.
pub const FLOOR: usize = 20;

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
    body: Vec<String>,
    /// Whether it is written in an `impl` or a `trait`, where `self.` and
    /// `Self::` reach it, and not as a function of a module.
    method: bool,
}

/// Every function with a body that one file's text holds. A file that is
/// not Rust holds none: the source rules name it.
#[must_use]
pub fn functions(file: &str, text: &str) -> Vec<Function> {
    let Ok(stream) = text.parse::<TokenStream>() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    walk(
        &trees(stream),
        &[],
        false,
        &mut |name, line, parameters, body, method| {
            found.push(Found {
                name,
                line,
                body: normal(parameters, body),
                method,
            });
        },
    );
    let free = marks(&found, false);
    let methods = marks(&found, true);
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    found
        .iter()
        .map(|each| {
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
                body: resolved(each.body.clone(), &free, &methods),
            }
        })
        .collect()
}

/// The mark of the bodies of the functions of each name alone, of the
/// methods or of the others.
fn marks(found: &[Found], method: bool) -> BTreeMap<&str, u64> {
    let mut bodies: BTreeMap<&str, Vec<&[String]>> = BTreeMap::new();
    for each in found.iter().filter(|each| each.method == method) {
        let simple = each.name.rsplit("::").next().unwrap_or_default();
        bodies.entry(simple).or_default().push(&each.body);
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

/// A body with each call of a function of its own file written with the
/// mark of the callee's body: by its name alone for a function of a
/// module, through `self.` or `Self::` for a method.
fn resolved(
    mut body: Vec<String>,
    free: &BTreeMap<&str, u64>,
    methods: &BTreeMap<&str, u64>,
) -> Vec<String> {
    for at in 0..body.len() {
        if body.get(at + 1).is_none_or(|next| next != "(") {
            continue;
        }
        let back = |by: usize| at.checked_sub(by).and_then(|before| body.get(before));
        let reached = back(1).is_some_and(|before| before == "." || before == ":");
        let on_self = (back(1).is_some_and(|before| before == ".")
            && back(2).is_some_and(|owner| owner == "self"))
            || (back(1).is_some_and(|before| before == ":")
                && back(3).is_some_and(|owner| owner == "Self"));
        let callees = if on_self {
            methods
        } else if reached {
            continue;
        } else {
            free
        };
        if let Some(token) = body.get_mut(at)
            && let Some(mark) = callees.get(token.as_str())
        {
            *token = format!("{token}@{mark:016x}");
        }
    }
    body
}

/// What [`walk`] is handed for each function: its name, its line, its
/// parameters, its body, and whether it is a method.
type Visit<'a> = dyn FnMut(String, usize, &[TokenTree], &[TokenTree], bool) + 'a;

/// Reads one nesting level, handing `found` each function. `within` names
/// what encloses the level, and `method` says whether a function there is
/// one of an `impl` or a `trait`.
fn walk(tokens: &[TokenTree], within: &[String], method: bool, found: &mut Visit<'_>) {
    let mut at = 0;
    while let Some(tree) = tokens.get(at) {
        let next = at + 1;
        if is_ident(Some(tree), "fn")
            && let Some(TokenTree::Ident(name)) = tokens.get(next)
        {
            let (parameters, body, end) = signature(tokens, next + 1);
            if let Some(body) = body {
                let name = qualified(within, &name.to_string());
                found(name.clone(), line(tree), &parameters, &body, method);
                walk(&body, &[name], false, found);
            }
            at = end;
            continue;
        }
        if (is_ident(Some(tree), "impl") || is_ident(Some(tree), "trait"))
            && let Some((owner, body, end)) = owner_of(tokens, at)
        {
            walk(&body, &[qualified(within, &owner)], true, found);
            at = end;
            continue;
        }
        if is_ident(Some(tree), "mod")
            && let (Some(TokenTree::Ident(name)), Some(body)) = (
                tokens.get(next),
                group(tokens.get(next + 1), Delimiter::Brace),
            )
        {
            walk(&body, &[qualified(within, &name.to_string())], false, found);
            at = next + 2;
            continue;
        }
        if let TokenTree::Group(inner) = tree {
            walk(&trees(inner.stream()), within, method, found);
        }
        at = next;
    }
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
fn owner_of(tokens: &[TokenTree], at: usize) -> Option<(String, Vec<TokenTree>, usize)> {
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
/// seen, the parameters' names first, in their order.
#[must_use]
pub fn normal(parameters: &[TokenTree], body: &[TokenTree]) -> Vec<String> {
    let mut names = Names::default();
    for parameter in parameters.split(|tree| is_punct(Some(tree), ',')) {
        let colon = parameter
            .iter()
            .position(|tree| is_punct(Some(tree), ':'))
            .unwrap_or(parameter.len());
        bound(parameter.get(..colon).unwrap_or_default(), &mut names);
    }
    let mut written = Vec::new();
    write(body, &mut names, &mut written);
    written
}

/// The names a function binds, by the place each was first seen.
#[derive(Default)]
struct Names(BTreeMap<String, usize>);

impl Names {
    fn place(&mut self, name: &str) -> String {
        let next = self.0.len();
        format!("${}", self.0.entry(name.to_owned()).or_insert(next))
    }
}

/// Takes the names a parameter's pattern binds, in their order.
fn bound(pattern: &[TokenTree], names: &mut Names) {
    for (at, tree) in pattern.iter().enumerate() {
        match tree {
            TokenTree::Ident(ident) if binds(pattern, at) => {
                names.place(&ident.to_string());
            }
            TokenTree::Group(inner) => bound(&trees(inner.stream()), names),
            _ => {}
        }
    }
}

/// Writes one nesting level of a body.
fn write(tokens: &[TokenTree], names: &mut Names, written: &mut Vec<String>) {
    for (at, tree) in tokens.iter().enumerate() {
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
            TokenTree::Ident(ident) if binds(tokens, at) => {
                written.push(names.place(&ident.to_string()));
            }
            _ => written.push(tree.to_string()),
        }
    }
}

/// Whether the name at `at` is one a function binds or reads as a local:
/// a name in lower case that is neither a keyword nor a primitive type,
/// not reached through `.`, `::` or a lifetime's `'`, not followed by
/// `::`, by `!` or by the parentheses of a call, and not a field named in
/// a struct's literal.
fn binds(tokens: &[TokenTree], at: usize) -> bool {
    let Some(TokenTree::Ident(ident)) = tokens.get(at) else {
        return false;
    };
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
    // `Self { name: value }` names a field, where `let name: Type` and
    // `|name: Type|` bind a local.
    let field = is_punct(after, ':')
        && !["let", "mut", "ref"]
            .iter()
            .any(|word| is_ident(before(1), word))
        && !is_punct(before(1), '|');
    !reached && !leads && !field
}

/// Whether `tree` is `character` written as the first of two, as the first
/// `:` of `::` and the first `.` of `..` are.
fn joint(tree: Option<&TokenTree>, character: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == character && punct.spacing() == Spacing::Joint)
}

/// Every set of functions in more than one file with one body of at least
/// [`FLOOR`] tokens, each set in the order of its labels, and the sets in
/// the order of their first.
#[must_use]
pub fn copies(functions: &[Function]) -> Vec<Vec<&Function>> {
    let mut by_body: BTreeMap<&[String], Vec<&Function>> = BTreeMap::new();
    for function in functions
        .iter()
        .filter(|function| function.body.len() >= FLOOR)
    {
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
/// each file.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn every(workspace: &Workspace) -> Result<Vec<Function>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        for path in files(package)? {
            found.extend(functions(&workspace.label(&path), &read(&path)?));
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
fn files(package: &Package) -> Result<Vec<PathBuf>, ReadError> {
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
