//! No test names its scratch by its process's id.
//!
//! CI keeps the target between runs, and a fresh runner hands its processes
//! the ids the last one did, so a directory named by one may hold what an
//! earlier run with that id wrote, and the test reads it as its own: a
//! golden file it was to make is there already, a database holds tables it
//! did not make. A test draws the name instead, and takes it only where
//! nothing stood, as testkit's `Scratch` does.
//!
//! So [`findings`] refuses `process::id` in test code: in every file of a
//! package that is not shipped, which is its `tests/`, `benches/` and
//! `examples/` and each module of its `src/` declared `#[cfg(test)]`, and
//! in an item under `#[cfg(test)]` in a file that is. What is shipped may
//! name a file it writes by the process it is, as one written beside
//! another and renamed over it is: it is made where nothing stood, and is
//! gone once it is renamed.
//!
//! The id is seen as the path `process::id`, wherever it is written: called
//! as `std::process::id()`, imported as `use std::process::id`, or called
//! through `use std::process;`. Imported inside braces, as
//! `use std::process::{id}`, it is not seen.

use std::path::PathBuf;

use proc_macro2::{TokenStream, TokenTree};

use crate::source::{
    Attribute, is_cfg_test, is_ident, is_punct, item_end, line, read, shipped, trees,
};
use crate::twice;
use crate::workspace::{ReadError, Workspace};

/// Every place a test of the workspace names something by its process's
/// id, a sentence each.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn findings(workspace: &Workspace) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let shipped: Vec<PathBuf> = shipped(package)?
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        for path in twice::files(package)? {
            let test = !shipped.contains(&path);
            for at in lines(&read(&path)?, test) {
                found.push(format!(
                    "{}:{at}: a test names something by `process::id`, which a fresh runner hands out again, so it may find what an earlier run left; draw the name, as testkit's `Scratch` does",
                    workspace.label(&path)
                ));
            }
        }
    }
    Ok(found)
}

/// The lines of `source` on which test code names `process::id`, all of
/// it being test code where `test`, and else what is under
/// `#[cfg(test)]`.
///
/// A source that cannot be read as Rust has none: the rules over the
/// sources name it.
#[must_use]
pub fn lines(source: &str, test: bool) -> Vec<usize> {
    let mut found = Vec::new();
    if let Ok(stream) = source.parse::<TokenStream>() {
        walk(&trees(stream), test, &mut found);
    }
    found
}

/// Reads one nesting level of tokens, `in_test` where it is test code.
fn walk(tokens: &[TokenTree], in_test: bool, found: &mut Vec<usize>) {
    let mut at = 0;
    while let Some(tree) = tokens.get(at) {
        if let Some(attribute) = Attribute::at(tokens, at) {
            at = attribute.next;
            if !is_cfg_test(&attribute.body) {
                continue;
            }
            if attribute.inner {
                walk(tokens.get(at..).unwrap_or_default(), true, found);
                return;
            }
            if let Some(end) = item_end(tokens, at) {
                walk(tokens.get(at..end).unwrap_or_default(), true, found);
                at = end;
            }
            continue;
        }
        match tree {
            TokenTree::Group(inner) => walk(&trees(inner.stream()), in_test, found),
            TokenTree::Ident(_)
                if in_test && is_ident(Some(tree), "process") && named_id(tokens, at) =>
            {
                found.push(line(tree));
            }
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
        at += 1;
    }
}

/// Whether `process`, at `at` of `tokens`, is followed by `::id`.
fn named_id(tokens: &[TokenTree], at: usize) -> bool {
    is_punct(tokens.get(at + 1), ':')
        && is_punct(tokens.get(at + 2), ':')
        && is_ident(tokens.get(at + 3), "id")
}

#[cfg(test)]
mod tests;
