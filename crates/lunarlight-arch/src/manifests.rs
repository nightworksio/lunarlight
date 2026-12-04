//! The rules over the manifests, and over the configuration beside them.
//!
//! Two rules are held here, and [`findings`] names every place the workspace
//! breaks either:
//!
//! - every dependency is declared once, in `[workspace.dependencies]` of the
//!   root manifest, and a crate names what it uses with `workspace = true`.
//!   One table then says which version of a crate the workspace is on, and
//!   two components cannot drift onto two versions of it;
//! - only a crate the table allows carries a `clippy.toml` of its own.
//!   Clippy reads the nearest `clippy.toml` and no other, so a stray one
//!   silently lifts every ban on ambient I/O the workspace's file holds.
//!
//! A manifest is read line by line rather than as TOML, because no TOML
//! reader is in the dependency tree and these rules do not earn one. What
//! that reading cannot see is written on [`outside_the_table`].

use std::collections::BTreeMap;
use std::fmt;

use crate::table;
use crate::workspace::{Package, ReadError, Workspace};

/// The tables of a manifest that declare dependencies. Each may also be
/// written under `[target.<cfg>.…]`.
const TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];

/// What the header of a table for one target starts with.
const TARGET: &str = "target.";

/// One dependency a manifest declares on its own, rather than taking it
/// from `[workspace.dependencies]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outside {
    /// The line of the manifest it is first named on, counted from one.
    pub line: usize,
    /// The dependency's name.
    pub name: String,
}

/// One place a manifest, or the configuration beside it, breaks a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file, as written from the workspace's root.
    pub file: String,
    /// The line, counted from one.
    pub line: usize,
    /// What is there, and what to do instead.
    pub what: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.what)
    }
}

/// Where a line of a manifest is.
enum Place<'a> {
    /// In a table of dependencies, where each key is a dependency.
    Table,
    /// In the table of one dependency, written `[dependencies.<name>]`.
    One(&'a str),
    /// Anywhere else.
    Elsewhere,
}

/// Every dependency `manifest` declares without `workspace = true`.
///
/// A dependency inherits when it is written `name.workspace = true`, or
/// `name = { workspace = true, … }`, or as a table `[dependencies.name]`
/// holding `workspace = true`. Anything else declares a version, a path or
/// a git source of its own. Three things are not seen:
///
/// - an inline table that opens on one line and says `workspace = true` on
///   a later one is refused, although it inherits: write the key on the
///   line that opens the table;
/// - a dependency whose name is written in quotes is not read;
/// - a `#` inside a string ends the line as a comment would, which no
///   dependency's declaration is changed by.
#[must_use]
pub fn outside_the_table(manifest: &str) -> Vec<Outside> {
    // Each dependency of the table being read, with the line it is first
    // named on and whether any of its lines inherits. A table is closed by
    // the next header, or by the end of the manifest.
    let mut open: BTreeMap<String, (usize, bool)> = BTreeMap::new();
    let mut place = Place::Elsewhere;
    let mut found = Vec::new();
    for (index, line) in manifest.lines().enumerate() {
        let line = line.split('#').next().unwrap_or(line).trim();
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            close(&mut open, &mut found);
            place = placed(header.trim());
            if let Place::One(name) = place {
                open.insert(name.to_owned(), (index + 1, false));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.replace(' ', ""));
        match place {
            Place::Elsewhere => {}
            Place::One(name) => {
                if key == "workspace" && value == "true" {
                    open.insert(name.to_owned(), (index + 1, true));
                }
            }
            Place::Table => {
                if !bare(key) {
                    continue;
                }
                let (name, rest) = key.split_once('.').unwrap_or((key, ""));
                let inherits = (rest == "workspace" && value == "true")
                    || (rest.is_empty()
                        && value.starts_with('{')
                        && value.contains("workspace=true"));
                let entry = open.entry(name.to_owned()).or_insert((index + 1, false));
                entry.1 |= inherits;
            }
        }
    }
    close(&mut open, &mut found);
    found.sort_by_key(|outside| outside.line);
    found
}

/// Ends the table being read: each of its dependencies that never inherited
/// is found.
fn close(open: &mut BTreeMap<String, (usize, bool)>, found: &mut Vec<Outside>) {
    found.extend(
        std::mem::take(open)
            .into_iter()
            .filter(|(_, (_, inherits))| !inherits)
            .map(|(name, (line, _))| Outside { line, name }),
    );
}

/// Where the lines under the table header `header` are.
fn placed(header: &str) -> Place<'_> {
    if dependency_table(header) {
        return Place::Table;
    }
    match header.rsplit_once('.') {
        Some((before, name)) if bare(name) && dependency_table(before) => Place::One(name),
        _ => Place::Elsewhere,
    }
}

/// Whether `header` names a table of dependencies: one of [`TABLES`], or
/// one of them under `target.<cfg>`. `[workspace.dependencies]` is not one:
/// it is where a dependency is declared, and `[package.metadata.…]` is
/// whatever its tool makes of it.
fn dependency_table(header: &str) -> bool {
    TABLES.iter().any(|table| {
        header.strip_suffix(table).is_some_and(|before| {
            before.is_empty()
                || (before.len() > TARGET.len()
                    && before.starts_with(TARGET)
                    && before.ends_with('.'))
        })
    })
}

/// Whether `key` is written without quotes, as every crate's name can be.
fn bare(key: &str) -> bool {
    !key.is_empty()
        && key.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
        })
}

/// Whether `package` carries a `clippy.toml` of its own that the table does
/// not allow it. A crate the table does not place is allowed nothing.
#[must_use]
pub fn stray_clippy_config(package: &Package) -> bool {
    let allowed =
        table::component(&package.name).is_some_and(|component| component.own_clippy_config);
    package.own_clippy_config && !allowed
}

/// Every place a manifest of `workspace`, or the configuration beside one,
/// breaks a rule.
///
/// # Errors
///
/// When a manifest cannot be read.
pub fn findings(workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let manifest = package.directory.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).map_err(|source| ReadError::Io {
            path: manifest.clone(),
            source,
        })?;
        found.extend(
            outside_the_table(&text)
                .into_iter()
                .map(|outside| Finding {
                    file: workspace.label(&manifest),
                    line: outside.line,
                    what: format!(
                        "declares {} on its own; declare it in [workspace.dependencies] of the root Cargo.toml and name it here with `workspace = true`",
                        outside.name
                    ),
                }),
        );
        if stray_clippy_config(package) {
            found.push(Finding {
                file: workspace.label(&package.directory.join("clippy.toml")),
                line: 1,
                what: format!(
                    "is a clippy.toml of {}'s own, which lifts the workspace's bans on ambient I/O; delete it, or allow it in crates/lunarlight-arch/src/table.rs with the reason",
                    package.name
                ),
            });
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
