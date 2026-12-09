//! The rule over the table of components in `vectors/README.md`.
//!
//! An implementation outside this repository learns from that table which
//! components have vectors, where the shapes of each are written, and how a
//! case says what it asks. A runner names every kind it answers and refuses
//! the rest, so a table that leaves a kind out hands it a case it has to
//! refuse, and one that names a kind no vector has asks it for code nothing
//! holds to an answer. The table is therefore held here to `vectors/` as it
//! is on disk and to the code of each Rust runner, and the schema of each
//! component's vectors, `schemas/vectors/<component>.schema.json`, is
//! written from its row, so a validator in any language knows the kinds
//! too.
//!
//! A row tells a case's kind in one of four forms, each read the same way
//! here and in the README:
//!
//! - `the directories: `a/`, `b/c/` …`: every case's path begins with
//!   exactly one of them;
//! - `the key of `input`: `a`, `b` …`: every input is an object that holds
//!   exactly one of these keys;
//! - `` `input.<key>`: `a`, `b` … ``: every input holds `<key>`, as one of
//!   these texts;
//! - `one kind: …`: the component is asked one thing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use serde_json::{Value, json};

use crate::layout::Table;
use crate::workspace::{ReadError, entries};

/// The heading of the README's table of components.
const HEADING: &str = "## The components";

/// The README the table is in, from the workspace's root.
pub const README: &str = "vectors/README.md";

/// Where each component's schema is written, from the workspace's root.
pub const SCHEMAS: &str = "schemas/vectors";

/// How a component's case says what it asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// By the directories its path begins with, each ending in `/`.
    Directories(Vec<String>),
    /// By the one of these keys its input holds.
    Keys(Vec<String>),
    /// By the text its input holds under `name`, one of `values`.
    Field {
        /// The key of the input.
        name: String,
        /// The texts it may hold.
        values: Vec<String>,
    },
    /// The component is asked one thing.
    One,
}

impl Told {
    /// Reads the third cell of a row, or `None` where it is in no form the
    /// rule reads.
    #[must_use]
    pub fn read(cell: &str) -> Option<Self> {
        let after = |text: &str| {
            text.split_once(':')
                .map(|(_, listed)| ticked(listed))
                .unwrap_or_default()
        };
        let told = if cell.starts_with("the director") {
            Self::Directories(
                ticked(cell)
                    .into_iter()
                    .filter(|kind| kind.ends_with('/'))
                    .collect(),
            )
        } else if cell.starts_with("the key") {
            Self::Keys(after(cell))
        } else if let Some(rest) = cell.strip_prefix("`input.") {
            let (name, listed) = rest.split_once('`')?;
            Self::Field {
                name: name.to_owned(),
                values: after(listed),
            }
        } else if cell.starts_with("one kind") {
            return Some(Self::One);
        } else {
            return None;
        };
        let listed = match &told {
            Self::Directories(kinds) | Self::Keys(kinds) => kinds,
            Self::Field { values, .. } => values,
            Self::One => return Some(told),
        };
        (!listed.is_empty()).then_some(told)
    }

    /// The words a runner has to name to tell these kinds apart: each
    /// directory's parts, each key, or the key and each of its texts.
    fn words(&self) -> BTreeSet<String> {
        match self {
            Self::Directories(kinds) => kinds
                .iter()
                .flat_map(|kind| kind.split('/').filter(|part| !part.is_empty()))
                .map(str::to_owned)
                .collect(),
            Self::Keys(keys) => keys.iter().cloned().collect(),
            Self::Field { name, values } => std::iter::once(name).chain(values).cloned().collect(),
            Self::One => BTreeSet::new(),
        }
    }
}

/// One row of the table of components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The directory under `vectors/`.
    pub component: String,
    /// Where the shapes of its `input` and `expect.ok` are written, as the
    /// README writes it.
    pub shapes: String,
    /// How a case says what it asks, or `None` where the row is in no form
    /// the rule reads.
    pub told: Option<Told>,
}

/// The texts between backticks in `text`.
fn ticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Every row of the README's table of components, in its order.
#[must_use]
pub fn rows(readme: &str) -> Vec<Row> {
    let section = readme
        .split_once(HEADING)
        .map_or("", |(_, rest)| rest.split("\n## ").next().unwrap_or(rest));
    section
        .lines()
        .filter_map(|line| {
            let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
            let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
            let [name, shapes, told] = cells.as_slice() else {
                return None;
            };
            let component = name.strip_prefix('`')?.strip_suffix('`')?;
            Some(Row {
                component: component.to_owned(),
                shapes: (*shapes).to_owned(),
                told: Told::read(told),
            })
        })
        .collect()
}

/// The places a row says its shapes are written, each from the workspace's
/// root: the files it names `the head of`, and the targets of its links,
/// which are below `vectors/`.
fn places(shapes: &str) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(rest) = shapes.strip_prefix("the head of `") {
        found.extend(rest.split('`').next().map(str::to_owned));
    }
    let mut rest = shapes;
    while let Some((_, after)) = rest.split_once("](") {
        let Some((target, tail)) = after.split_once(')') else {
            break;
        };
        found.push(format!("vectors/{target}"));
        rest = tail;
    }
    found
}

/// A row's shapes as plain text, its links written as the paths they lead
/// to from the workspace's root.
fn plain(shapes: &str) -> String {
    let mut written = String::new();
    let mut rest = shapes;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((_, link)) = after.split_once("](") else {
            break;
        };
        let Some((target, tail)) = link.split_once(')') else {
            break;
        };
        written.push_str(before);
        written.push_str("`vectors/");
        written.push_str(target);
        written.push('`');
        rest = tail;
    }
    written.push_str(rest);
    written
}

/// The JSON Schema of a component's vectors, written from its row: the
/// format of every vector, its component's name, and the kinds of case the
/// row names.
#[must_use]
pub fn schema(row: &Row) -> String {
    let component = &row.component;
    let mut properties = serde_json::Map::new();
    properties.insert("component".to_owned(), json!({ "const": component }));
    let told = match &row.told {
        Some(Told::Directories(kinds)) => {
            let either: Vec<String> = kinds.iter().map(|kind| escaped(kind)).collect();
            properties.insert(
                "case".to_owned(),
                json!({
                    "description": "The case's path begins with the directory of its kind.",
                    "pattern": format!("^(?:{})", either.join("|")),
                }),
            );
            "by the directories its path begins with"
        }
        Some(Told::Keys(keys)) => {
            let each: Vec<Value> = keys
                .iter()
                .map(|key| json!({ "required": [key] }))
                .collect();
            properties.insert(
                "input".to_owned(),
                json!({
                    "description": "The input holds exactly one key of a kind.",
                    "type": "object",
                    "oneOf": each,
                }),
            );
            "by the one key of its kind its input holds"
        }
        Some(Told::Field { name, values }) => {
            let mut held = serde_json::Map::new();
            held.insert(name.clone(), json!({ "enum": values }));
            properties.insert(
                "input".to_owned(),
                json!({
                    "description": format!("`{name}` says the case's kind."),
                    "type": "object",
                    "required": [name],
                    "properties": held,
                }),
            );
            "by a key of its input"
        }
        Some(Told::One) | None => "by nothing, since it is asked one thing",
    };
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": format!("{component} vector"),
        "description": format!(
            "A vector of `vectors/{component}/`, in the format of `../vector.schema.json`. Its kind is told {told}, as the table in `vectors/README.md` names them; a runner refuses any other. What `input` and `expect.ok` hold is written in {}. This file is written from that table by `cargo run -p lunarlight-arch -- vector-schema {component}`.",
            plain(&row.shapes)
        ),
        "allOf": [{ "$ref": "../vector.schema.json" }],
        "properties": properties,
    });
    let mut text = serde_json::to_string_pretty(&schema).unwrap_or_default();
    text.push('\n');
    text
}

/// A directory as a pattern that matches it and nothing else.
fn escaped(kind: &str) -> String {
    kind.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || "/_-".contains(character) {
                character.to_string()
            } else {
                format!("\\{character}")
            }
        })
        .collect()
}

/// A word as a runner may spell it: lower case, without `-` or `_`, so a
/// directory `message-id` is the `MessageId` or the `"message-id"` that tells
/// it.
fn folded(word: &str) -> String {
    word.chars()
        .filter(|character| *character != '-' && *character != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Every word of a runner's code, folded: its identifiers, and the words of
/// its string literals. Doc comments are left out, because a runner's head
/// describes every kind whether or not its code answers one. `None` when
/// the text is not Rust.
fn code_words(text: &str) -> Option<BTreeSet<String>> {
    fn flatten(stream: TokenStream, into: &mut BTreeSet<String>) {
        let mut doc = false;
        for tree in stream {
            match tree {
                // `#[doc = …]` and `#![doc = …]`, which comments are read as.
                TokenTree::Punct(punct) => {
                    doc = punct.as_char() == '#' || (doc && punct.as_char() == '!');
                }
                TokenTree::Group(inner) => {
                    let is_doc = doc
                        && inner.delimiter() == Delimiter::Bracket
                        && matches!(inner.stream().into_iter().next(),
                            Some(TokenTree::Ident(name)) if name == "doc");
                    if !is_doc {
                        flatten(inner.stream(), into);
                    }
                    doc = false;
                }
                TokenTree::Ident(name) => {
                    into.insert(folded(&name.to_string()));
                    doc = false;
                }
                TokenTree::Literal(literal) => {
                    let written = literal.to_string();
                    into.extend(
                        written
                            .split(|character: char| {
                                !(character.is_alphanumeric()
                                    || character == '-'
                                    || character == '_')
                            })
                            .filter(|word| !word.is_empty())
                            .map(folded),
                    );
                    doc = false;
                }
            }
        }
    }
    let mut found = BTreeSet::new();
    flatten(text.parse().ok()?, &mut found);
    Some(found)
}

/// A file's text, or `None` when there is no such file.
fn text(path: &Path) -> Result<Option<String>, ReadError> {
    if !path.is_file() {
        return Ok(None);
    }
    std::fs::read_to_string(path)
        .map(Some)
        .map_err(|source| ReadError::Io {
            path: path.to_path_buf(),
            source,
        })
}

/// Every `.json` file below `directory`, as its case and its input.
fn cases(directory: &Path) -> Result<Vec<(String, Option<Value>)>, ReadError> {
    fn collect(directory: &Path, into: &mut Vec<PathBuf>) -> Result<(), ReadError> {
        for path in entries(directory)? {
            if path.is_dir() {
                collect(&path, into)?;
            } else if path.extension().is_some_and(|kind| kind == "json") {
                into.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    collect(directory, &mut files)?;
    let mut found = Vec::new();
    for file in files {
        let case = file
            .strip_prefix(directory)
            .unwrap_or(&file)
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let input = text(&file)?
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|vector| vector.get("input").cloned());
        found.push((case, input));
    }
    Ok(found)
}

/// What is wrong with how the cases of one component hold to its row, each
/// sentence led by the file it is about.
fn held(component: &str, told: &Told, cases: &[(String, Option<Value>)]) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let row = format!("the row of `{component}`");
    for (case, input) in cases {
        let file = format!("vectors/{component}/{case}.json");
        let kinds: Vec<&String> = match told {
            Told::Directories(kinds) => kinds
                .iter()
                .filter(|kind| case.starts_with(kind.as_str()))
                .collect(),
            Told::Keys(keys) => keys
                .iter()
                .filter(|key| {
                    input
                        .as_ref()
                        .and_then(Value::as_object)
                        .is_some_and(|input| input.contains_key(key.as_str()))
                })
                .collect(),
            Told::Field { name, values } => {
                let held = input.as_ref().and_then(|input| input.get(name));
                values
                    .iter()
                    .filter(|value| held.and_then(Value::as_str) == Some(value.as_str()))
                    .collect()
            }
            Told::One => continue,
        };
        match kinds.as_slice() {
            [kind] => {
                seen.insert((*kind).clone());
            }
            [] => found.push(format!("{file} is of no kind {row} in {README} names")),
            _ => found.push(format!(
                "{file} is of more than one kind {row} in {README} names: {}",
                kinds
                    .iter()
                    .map(|kind| format!("`{kind}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
    let listed = match told {
        Told::Directories(kinds) | Told::Keys(kinds) => kinds,
        Told::Field { values, .. } => values,
        Told::One => return found,
    };
    found.extend(
        listed
            .iter()
            .filter(|kind| !seen.contains(*kind))
            .map(|kind| {
                format!("{README}: {row} names `{kind}`, which no case of vectors/{component} is")
            }),
    );
    found
}

/// What is wrong with the table of components in `root/vectors/README.md`,
/// held to the vectors, the Rust runners and the schemas of each component,
/// each sentence led by the file it is about.
///
/// The runner of `vectors/<component>/` is in the crate of `table` whose name
/// is the table's prefix and the component's, under `crates/`.
///
/// # Errors
///
/// When the README, `vectors/`, a vector, a runner or a schema cannot be
/// read.
pub fn check<L>(table: &Table<L>, root: &Path) -> Result<Vec<String>, ReadError> {
    check_by(table.prefix, root)
}

/// [`check`], given the table's prefix, which is all of the table it reads.
fn check_by(prefix: &str, root: &Path) -> Result<Vec<String>, ReadError> {
    let readme = text(&root.join(README))?.unwrap_or_default();
    let rows = rows(&readme);
    let mut found = Vec::new();
    let mut components = Vec::new();
    for directory in entries(&root.join("vectors"))? {
        if !directory.is_dir() {
            continue;
        }
        let component = directory
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cases = cases(&directory)?;
        if cases.is_empty() {
            continue;
        }
        let Some(row) = rows.iter().find(|row| row.component == component) else {
            found.push(format!(
                "{README}: vectors/{component} holds vectors, and the table of components has no row for it"
            ));
            continue;
        };
        components.push(component.clone());
        found.extend(row_problems(prefix, root, row, &cases)?);
    }
    for row in &rows {
        if !components.contains(&row.component) {
            found.push(format!(
                "{README}: the row of `{}` is of no directory of vectors/ that holds a vector",
                row.component
            ));
            continue;
        }
        let path = root
            .join(SCHEMAS)
            .join(format!("{}.schema.json", row.component));
        if text(&path)?.as_deref() != Some(schema(row).as_str()) {
            found.push(format!(
                "{SCHEMAS}/{0}.schema.json is not what the row of `{0}` in {README} gives; write it with `cargo run -p lunarlight-arch -- vector-schema {0} > {SCHEMAS}/{0}.schema.json`",
                row.component
            ));
        }
    }
    let schemas = root.join(SCHEMAS);
    if schemas.is_dir() {
        for path in entries(&schemas)? {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let named = name
                .strip_suffix(".schema.json")
                .is_some_and(|component| components.iter().any(|known| known == component));
            if !named {
                found.push(format!(
                    "{SCHEMAS}/{name} is the schema of no component in the table of {README}"
                ));
            }
        }
    }
    Ok(found)
}

/// What is wrong with one row, held to its component's cases and runner.
fn row_problems(
    prefix: &str,
    root: &Path,
    row: &Row,
    cases: &[(String, Option<Value>)],
) -> Result<Vec<String>, ReadError> {
    let component = &row.component;
    let mut found = Vec::new();
    let places = places(&row.shapes);
    if places.is_empty() {
        found.push(format!(
            "{README}: the row of `{component}` writes its shapes in no place the rule reads; name `the head of` its runner or link its README"
        ));
    }
    for place in places {
        if !root.join(&place).is_file() {
            found.push(format!(
                "{README}: the row of `{component}` writes its shapes in {place}, which does not exist"
            ));
        }
    }
    let Some(told) = &row.told else {
        found.push(format!(
            "{README}: the row of `{component}` tells a case's kind in no form the rule reads; write \"the directories: …\", \"the key of `input`: …\", \"`input.<key>`: …\" or \"one kind: …\""
        ));
        return Ok(found);
    };
    found.extend(held(component, told, cases));
    let told_by = told.words();
    if told_by.is_empty() {
        return Ok(found);
    }
    // Where there is no runner to read, the kinds are held to no code, and
    // that is said rather than passed over.
    let runner = format!("crates/{prefix}{component}/tests/vectors.rs");
    let Some(source) = text(&root.join(&runner))? else {
        found.push(format!(
            "{runner} does not exist, so no runner's code tells apart the kinds the row of `{component}` in {README} names"
        ));
        return Ok(found);
    };
    let Some(words) = code_words(&source) else {
        found.push(format!(
            "{runner} is not Rust this rule can read, so no runner's code tells apart the kinds the row of `{component}` in {README} names"
        ));
        return Ok(found);
    };
    found.extend(
        told_by
            .into_iter()
            .filter(|word| !words.contains(&folded(word)))
            .map(|word| {
                format!(
                    "{runner} does not name `{word}` in its code, and the row of `{component}` in {README} tells a kind by it"
                )
            }),
    );
    Ok(found)
}

#[cfg(test)]
mod tests;
