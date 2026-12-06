//! The rules over the Rust runners of the shared vectors.
//!
//! A component with vectors has a test, `tests/vectors.rs`, that answers
//! each of them. Two things make sure it answers all of them, and both are
//! held here:
//!
//! - the runner builds the whole of `vectors/<component>/` into itself with
//!   `include_dir!`. A runner that names its files one by one passes over a
//!   vector nobody added to the list, and says nothing;
//! - the crate's `build.rs` names that directory to cargo as an input. Cargo
//!   rebuilds the runner when a file it holds changes, and not when a file
//!   is added, because nothing it tracks changed; a vector that was just
//!   added would otherwise be passed over until the next clean build.

use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};

use crate::layout::Table;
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

/// Whether a runner builds the whole of `vectors/<component>/` into itself.
#[must_use]
pub fn embeds(runner: &str, component: &str) -> bool {
    let directory = format!("\"$CARGO_MANIFEST_DIR/../../vectors/{component}\"");
    words(runner).is_some_and(|words| {
        words.iter().any(|word| word == "include_dir") && words.contains(&directory)
    })
}

/// Whether a build script names `vectors/<component>/` to cargo as an input
/// of the crate.
#[must_use]
pub fn watches(script: &str, component: &str) -> bool {
    let instruction = format!("\"cargo::rerun-if-changed=../../vectors/{component}\"");
    words(script).is_some_and(|words| words.contains(&instruction))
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

/// What is wrong with the Rust runners of the vectors under `root/vectors`,
/// one sentence for each, led by the file it is about.
///
/// The runner of `vectors/<component>/` is in the crate of `table` whose
/// name is the table's prefix and the component's, under `crates/`. A
/// directory that holds no vector asks for no runner.
///
/// # Errors
///
/// When `vectors/`, a runner or a build script cannot be read.
pub fn check<L>(table: &Table<L>, root: &Path) -> Result<Vec<String>, ReadError> {
    check_by(table.prefix, root)
}

/// [`check`], given the table's prefix, which is all of the table it reads.
fn check_by(prefix: &str, root: &Path) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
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
        if !runner.is_some_and(|text| embeds(&text, &component)) {
            found.push(format!(
                "{member}/tests/vectors.rs does not build vectors/{component} into itself; read every vector from `include_dir!(\"$CARGO_MANIFEST_DIR/../../vectors/{component}\")`, so none is passed over for not being listed"
            ));
        }
        let script = read(&root.join(&member).join("build.rs"))?;
        if !script.is_some_and(|text| watches(&text, &component)) {
            found.push(format!(
                "{member}/build.rs does not name vectors/{component} to cargo; print `cargo::rerun-if-changed=../../vectors/{component}`, so a vector that was just added is built into the runner"
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
