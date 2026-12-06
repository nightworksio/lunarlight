//! The rules over the shape of a component's code, which keep the
//! components alike where their users meet them.
//!
//! - Every core crate's root carries
//!   `#![deny(clippy::arithmetic_side_effects)]`. An overflow panics in a
//!   debug build and wraps in a release one, so a sum a component cannot
//!   bound is checked or saturating, and says so.
//!
//! Each rule reads tokens, the way [`crate::source`] does, and names a file
//! and a line. What each one cannot see is written on the function that
//! holds it.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::layout::{Facts, Role, Table};
use crate::source::{Attribute, Finding, Rule, group, is_ident, read, trees};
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
/// When a crate root cannot be read.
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
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
