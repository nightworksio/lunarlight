//! The rule over the Rust runners of the shared vectors.
//!
//! A component with vectors has a test, `tests/vectors.rs`, that answers
//! each of them. It reads the whole of `vectors/<component>/` when it runs,
//! through `lunarlight_testkit::vectors::answer_vectors`, or
//! `answer_vectors_with` where it first prepares each vector's text, with
//! the directory named from its own manifest's. A runner that names its
//! files one by one passes over a vector nobody added to the list, and says
//! nothing; one that builds the directory into itself passes over a vector
//! added since the last build, and ships a build script and a path outside
//! its package.
//!
//! Each vector is read as testkit's one `Vector`, with the runner's own
//! types for its input and what it expects, which holds it to its
//! component and its case. A runner that defines a `Vector` of its own
//! reads the format its own way, and one that holds a vector to less than
//! the format lets a misplaced vector pass.
//!
//! A directory whose vectors the crate alone answers says so with a
//! `CRATE-ONLY.md`, which has every binding and twin pass over them. Only
//! the directories the table names may: a marker elsewhere would let a twin
//! hide the vectors it fails.

use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};

use crate::layout::Table;

/// The file that marks a directory of vectors the crate alone answers, as
/// testkit's shared reader and the twins' tools read it.
const CRATE_ONLY: &str = "CRATE-ONLY.md";
use crate::workspace::{ReadError, entries};

/// Every identifier and literal of a source, as it is written, wherever it
/// is nested. `None` when the text is not Rust.
fn words(text: &str) -> Option<Vec<String>> {
    fn flatten(stream: TokenStream, into: &mut Vec<String>) {
        for tree in stream {
            match tree {
                TokenTree::Group(inner) => flatten(inner.stream(), into),
                TokenTree::Ident(_) | TokenTree::Literal(_) => into.push(tree.to_string()),
                TokenTree::Punct(_) => {}
            }
        }
    }
    let mut found = Vec::new();
    flatten(text.parse().ok()?, &mut found);
    Some(found)
}

/// Whether a runner answers the whole of `vectors/<component>/` when it
/// runs: it calls `lunarlight_testkit::vectors::answer_vectors` or
/// `answer_vectors_with`, and names the directory as a path from its
/// manifest's.
#[must_use]
pub fn reads(runner: &str, component: &str) -> bool {
    let directory = format!("\"/../../vectors/{component}\"");
    words(runner).is_some_and(|words| {
        let called = words.windows(3).any(|path| {
            path.get(..2) == Some(&["lunarlight_testkit".to_owned(), "vectors".to_owned()])
                && path.get(2).is_some_and(|name| {
                    ["answer_vectors", "answer_vectors_with"].contains(&name.as_str())
                })
        });
        called && words.contains(&directory)
    })
}

/// Whether a runner defines a type named `Vector` of its own, a struct, an
/// enum, a union or an alias, beside testkit's.
#[must_use]
pub fn defines_vector(runner: &str) -> bool {
    words(runner).is_some_and(|words| {
        words.windows(2).any(|pair| {
            pair.get(1).is_some_and(|name| name == "Vector")
                && pair.first().is_some_and(|kind| {
                    ["struct", "enum", "union", "type"].contains(&kind.as_str())
                })
        })
    })
}

/// A file's text, or `None` when there is no such file.
fn read(path: &Path) -> Result<Option<String>, ReadError> {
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

/// Whether anything under `directory` is a vector.
fn holds_vectors(directory: &Path) -> Result<bool, ReadError> {
    for path in entries(directory)? {
        let found = if path.is_dir() {
            holds_vectors(&path)?
        } else {
            path.extension().is_some_and(|kind| kind == "json")
        };
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every directory below `directory`, as `below` and its path under it,
/// that holds a [`CRATE_ONLY`] file.
fn markers(directory: &Path, below: &str, into: &mut Vec<String>) -> Result<(), ReadError> {
    for path in entries(directory)? {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            let deeper = if below.is_empty() {
                name
            } else {
                format!("{below}/{name}")
            };
            markers(&path, &deeper, into)?;
        } else if name == CRATE_ONLY {
            into.push(below.to_owned());
        }
    }
    Ok(())
}

/// What is wrong with the Rust runners of the vectors under `root/vectors`,
/// one sentence for each, led by the file it is about.
///
/// The runner of `vectors/<component>/` is in the crate of `table` whose
/// name is the table's prefix and the component's, under `crates/`. A
/// directory that holds no vector asks for no runner.
///
/// # Errors
///
/// When `vectors/` or a runner cannot be read.
pub fn check<L>(table: &Table<L>, root: &Path) -> Result<Vec<String>, ReadError> {
    check_by(table.prefix, table.crate_only, root)
}

/// [`check`], given the table's prefix and the directories it lets the
/// crate alone answer, which are all of the table it reads.
fn check_by(prefix: &str, crate_only: &[&str], root: &Path) -> Result<Vec<String>, ReadError> {
    let vectors = root.join("vectors");
    let mut marked = Vec::new();
    markers(&vectors, "", &mut marked)?;
    let mut found = Vec::new();
    for directory in &marked {
        if !crate_only.contains(&directory.as_str()) {
            let place = if directory.is_empty() {
                "vectors".to_owned()
            } else {
                format!("vectors/{directory}")
            };
            found.push(format!(
                "{place}/{CRATE_ONLY} has every binding and twin pass over {place}, which the table does not let the crate alone answer; answer its vectors in every language, or name it in the table's `crate_only` where no twin carries what they ask"
            ));
        }
    }
    for directory in crate_only {
        if !marked.iter().any(|marked| marked == directory) {
            found.push(format!(
                "the table's `crate_only` names vectors/{directory}, which holds no {CRATE_ONLY}; take it out of the list, or say there why the crate alone answers it"
            ));
        }
    }
    for directory in entries(&root.join("vectors"))? {
        if !directory.is_dir() || !holds_vectors(&directory)? {
            continue;
        }
        let component = directory
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let member = format!("crates/{prefix}{component}");
        let runner = read(&root.join(&member).join("tests/vectors.rs"))?;
        if !runner.as_ref().is_some_and(|text| reads(text, &component)) {
            found.push(format!(
                "{member}/tests/vectors.rs does not read vectors/{component} when it runs; answer every vector with `lunarlight_testkit::vectors::answer_vectors(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/{component}\"), \"{component}\", …)`, so none is passed over for not being listed or built"
            ));
        }
        if runner.as_deref().is_some_and(defines_vector) {
            found.push(format!(
                "{member}/tests/vectors.rs defines a `Vector` of its own; read each vector as `lunarlight_testkit::vectors::Vector<Input, Expect>`, with the runner's own types for what it holds, so every runner reads the one format alike"
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
