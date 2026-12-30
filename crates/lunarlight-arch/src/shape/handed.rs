//! What a crate hands on of the components: a type has one name.
//!
//! A `pub use` of another component gives its item a second name, and a
//! caller that meets both cannot tell that they are one. So a crate of the
//! framework hands on no component: its caller names the engine's own
//! crate (ADR-0012, decision 8). A host is the one exception, and only for
//! an adapter, a crate whose row is [`Role::Adapter`]: an application on
//! that host then names one crate for the backends it is built on.
//!
//! A component is a crate the table places, named by its first segment in
//! a `use` path, its `_` read as `-`. Every public `use` item of every
//! shipped file is read, as [`items`] reads them, so one under
//! `#[cfg(test)]`, or narrower than `pub`, is passed over.
//!
//! Not seen: an item a macro of the crate's own hands on, and a component
//! renamed in the manifest, whose path names it by another name.

use proc_macro2::{Delimiter, TokenTree};

use super::{Item, crate_items};
use crate::layout::{Fact, Facts, Role, Table};
use crate::source::{Finding, Rule, is_punct, shipped, trees};
use crate::workspace::{ReadError, Workspace};

/// Every place a crate of the workspace hands on what it may not.
///
/// A crate the table does not place is passed over: the placement rule of
/// [`crate::graph`] names it.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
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
        if row.framework {
            let items = crate_items(workspace, &shipped(package)?);
            found.extend(framework(table, row, &items));
        }
    }
    Ok(found)
}

/// One name a public `use` hands on.
#[derive(Debug)]
struct Handed {
    /// The path it names, a segment each: `["lunarlight_http", "Flow"]`.
    /// A `self` adds none, so `a::{self}` names `["a"]`.
    path: Vec<String>,
    /// The name it is handed on as: what `as` names, or its last segment.
    name: String,
    /// Whether it is a `*`, which hands on all that its path holds.
    glob: bool,
}

/// Every name `item` hands on, when it is a public `use`.
fn handed(item: &Item) -> Vec<Handed> {
    let mut found = Vec::new();
    if item.keyword == "use" && item.public {
        let tree = item.tokens.get(1..).unwrap_or_default();
        leaves(tree, &[], &mut found);
    }
    found
}

/// Reads the use tree in `tokens`, below the path `prefix`, into `found`:
/// a name for each leaf, and none for a part that only opens a `{…}`.
fn leaves(tokens: &[TokenTree], prefix: &[String], found: &mut Vec<Handed>) {
    let parts = tokens.split(|tree| is_punct(Some(tree), ',') || is_punct(Some(tree), ';'));
    for part in parts.filter(|part| !part.is_empty()) {
        let mut path = prefix.to_vec();
        let mut name = None;
        let mut glob = false;
        let mut opened = false;
        let mut renamed = false;
        for tree in part {
            match tree {
                TokenTree::Ident(ident) if renamed => name = Some(ident.to_string()),
                TokenTree::Ident(ident) if ident == "as" => renamed = true,
                TokenTree::Ident(ident) if ident == "self" => {}
                TokenTree::Ident(ident) => path.push(ident.to_string()),
                TokenTree::Punct(punct) if punct.as_char() == '*' => glob = true,
                TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                    leaves(&trees(group.stream()), &path, found);
                    opened = true;
                }
                _ => {}
            }
        }
        if !opened {
            let name = name.or_else(|| path.last().cloned()).unwrap_or_default();
            found.push(Handed { path, name, glob });
        }
    }
}

/// The component a handed name's path starts in, when the table places
/// one by that name.
fn component<'a>(table: &'a Facts, handed: &Handed) -> Option<&'a Fact> {
    let first = handed.path.first()?;
    table.row(&first.replace('_', "-"))
}

/// What a crate of the framework, `row`, hands on of a component, but for
/// an adapter that a host hands on.
fn framework(table: &Facts, row: &Fact, items: &[Item]) -> Vec<Finding> {
    let mut found = Vec::new();
    for item in items {
        for handed in handed(item) {
            let Some(from) = component(table, &handed) else {
                continue;
            };
            if row.role == Role::Host && matches!(from.role, Role::Adapter { .. }) {
                continue;
            }
            let path = handed.path.join("::");
            let component = from.name;
            found.push(item.finding(Rule::Framework, format!(
                "hands on `{path}` of `{component}`, a component; a crate of the framework hands on none, so that its caller names `{component}` itself and a type has one name, and only a host hands on an adapter it is built on"
            )));
        }
    }
    found
}

#[cfg(test)]
mod tests;
