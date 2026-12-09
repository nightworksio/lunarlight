//! The rule over the Rust runners of the shared vectors.
//!
//! A component with vectors has a test, `tests/vectors.rs`, that answers
//! each of them. It reads the whole of `vectors/<component>/` when it runs,
//! through `lunarlight_testkit::vectors::answer_vectors`, which reads each
//! vector as testkit's one `Vector`, or `read`, or `files` where a vector's
//! input is a file beside it, with the directory named
//! from its own manifest's. A runner that names its files one by one passes
//! over a vector nobody added to the list, and says nothing; one that builds
//! the directory into itself passes over a vector added since the last
//! build, and ships a build script and a path outside its package.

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

/// Whether a runner reads the whole of `vectors/<component>/` when it runs:
/// it calls `lunarlight_testkit::vectors::answer_vectors`, `read` or
/// `files`, and names the directory as a path from its manifest's.
#[must_use]
pub fn reads(runner: &str, component: &str) -> bool {
    let directory = format!("\"/../../vectors/{component}\"");
    words(runner).is_some_and(|words| {
        let called = words.windows(3).any(|path| {
            path.get(..2) == Some(&["lunarlight_testkit".to_owned(), "vectors".to_owned()])
                && path.get(2).is_some_and(|name| {
                    ["answer_vectors", "read", "files"].contains(&name.as_str())
                })
        });
        called && words.contains(&directory)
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
        if !runner.is_some_and(|text| reads(&text, &component)) {
            found.push(format!(
                "{member}/tests/vectors.rs does not read vectors/{component} when it runs; answer every vector with `lunarlight_testkit::vectors::answer_vectors(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../vectors/{component}\"), \"{component}\", …)`, so none is passed over for not being listed or built"
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
