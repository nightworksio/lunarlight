//! The rules over the manifests, and over the configuration beside them.
//!
//! Four rules are held here, and [`findings`] names every place the workspace
//! breaks one:
//!
//! - every dependency is declared once, in `[workspace.dependencies]` of the
//!   root manifest, and a crate names what it uses with `workspace = true`.
//!   One table then says which version of a crate the workspace is on, and
//!   two components cannot drift onto two versions of it. A workspace below
//!   the root's is held to its own table where it has one; one that has
//!   none is a single manifest, which is its table;
//! - every workspace commits its lockfile, so the graph the rules judge is
//!   the one that is built;
//! - a crate that cannot inherit the root workspace's lints sets every one
//!   of them as strictly: the crate that may hold `unsafe`, in its own
//!   tables and `unsafe_code` aside, and a crate of another workspace, in
//!   the tables it inherits there;
//! - only a crate the table allows carries a `clippy.toml` of its own, and
//!   each is what [`clippy::written`] makes of the workspace's file and the
//!   crate's row: every setting, and every ban the row does not lift.
//!   Clippy reads the nearest `clippy.toml` and no other, so a stray one
//!   silently lifts every ban on ambient I/O, and a copy kept by hand misses
//!   the next ban the workspace's file gains.
//!
//! A manifest is read as TOML, so a dependency is found however its author
//! wrote it. What the first rule does not look at is written on
//! [`outside_the_table`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use crate::clippy;
use crate::layout::{Bans, Facts, Table};
use crate::lints::{self, Tables};
use crate::manifest::{Manifest, within};
use crate::source::read;
use crate::workspace::{Package, ReadError, Workspace, inherits_lints};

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

/// Every dependency `manifest` declares without `workspace = true`.
///
/// Anything but `workspace = true` declares a version, a path or a git
/// source of its own. Not looked at is `[patch]`, which swaps a crate for
/// the whole workspace: cargo reads it in the root manifest alone, where
/// the one table of versions is too. A text that is not TOML declares
/// nothing: cargo refuses it.
#[must_use]
pub fn outside_the_table(manifest: &str) -> Vec<Outside> {
    let Some(manifest) = Manifest::read(manifest) else {
        return Vec::new();
    };
    let mut found: Vec<Outside> = manifest
        .dependencies()
        .iter()
        .filter(|path| !manifest.sets(&within(path, "workspace")))
        .filter_map(|path| {
            let (name, table) = path.split_last()?;
            Some(Outside {
                line: manifest.line(&within(table, name)),
                name: name.clone(),
            })
        })
        .collect();
    found.sort_by_key(|outside| outside.line);
    found
}

/// The paths a `clippy.toml` bans, in `disallowed-methods` and
/// `disallowed-types` alike: every `path = "…"` it holds outside a comment.
#[must_use]
pub fn banned(config: &str) -> BTreeSet<&str> {
    config
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let (_, after) = line.split_once("path")?;
            let (_, quoted) = after.trim_start().strip_prefix('=')?.split_once('"')?;
            Some(quoted.split_once('"')?.0)
        })
        .collect()
}

/// What is wrong with the `clippy.toml` of `package`'s own, or with its
/// having none, given the workspace's file.
fn config(
    table: &Facts,
    workspace: &Workspace,
    package: &Package,
    shared: &str,
) -> Result<Vec<Finding>, ReadError> {
    let file = package.directory.join("clippy.toml");
    let finding = |what: String| Finding {
        file: workspace.label(&file),
        line: 1,
        what,
    };
    // A crate the table does not place is under every ban.
    Ok(
        match (table.bans(&package.name), package.own_clippy_config) {
            (Bans::Workspace | Bans::Own, false) => Vec::new(),
            (Bans::Workspace, true) => vec![finding(format!(
                "is a clippy.toml of {}'s own, which lifts the workspace's bans on ambient I/O; delete it, or say in {} which bans it lifts and why",
                package.name, table.file
            ))],
            (Bans::Lifts(_), false) => vec![finding(format!(
                "is missing: the table lifts bans for {}, which carries no clippy.toml of its own; drop the lift from its row, or say why it lifts them in a comment in its own clippy.toml and run `cargo run -p lunarlight-arch -- clippy --write`",
                package.name
            ))],
            (bans @ (Bans::Lifts(_) | Bans::Own), true) => {
                clippy::differences(shared, &read(&file)?, bans, table.file)
                    .into_iter()
                    .map(finding)
                    .collect()
            }
        },
    )
}

/// Every place a manifest of `workspace`, or the configuration beside one,
/// breaks a rule. `table` says which crates may carry a `clippy.toml` of
/// their own, and which bans each may lift.
///
/// # Errors
///
/// When a manifest or a `clippy.toml` cannot be read.
pub fn findings<L>(table: &Table<L>, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    findings_by(&table.facts(), workspace)
}

/// [`findings`], over the table's facts.
fn findings_by(table: &Facts, workspace: &Workspace) -> Result<Vec<Finding>, ReadError> {
    let shared = read(&workspace.root.join("clippy.toml"))?;
    let mut found = Vec::new();
    // What the root workspace's crates inherit. A workspace with no
    // manifest at its root, which only a test builds, holds no lints.
    let held_lints = std::fs::read_to_string(workspace.root.join("Cargo.toml"))
        .map(|root| lints::declared(&root, Tables::Workspace))
        .unwrap_or_default();
    // Each workspace below the root's, with whether it has a table of
    // dependencies of its own.
    let mut beside: BTreeMap<&Path, bool> = BTreeMap::new();
    for package in &workspace.packages {
        let manifest = package.directory.join("Cargo.toml");
        let text = read(&manifest)?;
        let below = package.workspace != workspace.root && package.workspace != Path::new("");
        let held = if !below {
            true
        } else if let Some(held) = beside.get(package.workspace.as_path()) {
            *held
        } else {
            found.extend(unlocked(workspace, &package.workspace));
            let held = declares_dependencies(&read(&package.workspace.join("Cargo.toml"))?);
            beside.insert(&package.workspace, held);
            held
        };
        if held {
            found.extend(
                outside_the_table(&text)
                    .into_iter()
                    .map(|outside| Finding {
                        file: workspace.label(&manifest),
                        line: outside.line,
                        what: format!(
                            "declares {} on its own; declare it in [workspace.dependencies] of its workspace's Cargo.toml and name it here with `workspace = true`",
                            outside.name
                        ),
                    }),
            );
        }
        for finding in copied_lints(table, workspace, package, &text, below, &held_lints)? {
            // The crates of one workspace inherit one table, which is named
            // once.
            if !found.contains(&finding) {
                found.push(finding);
            }
        }
        found.extend(config(table, workspace, package, &shared)?);
    }
    Ok(found)
}

/// The lint `unsafe` is forbidden by, which a crate that may hold `unsafe`
/// does not set.
const UNSAFE_CODE: &str = "unsafe_code";

/// Every lint of the root workspace that `package` is not under as
/// strictly, where it cannot inherit them: `held` is what the root's
/// `[workspace.lints]` sets, `text` the package's manifest, and `below`
/// whether it is a member of another workspace.
///
/// A crate of the root workspace that may hold no `unsafe` inherits, which
/// [`crate::source`] asks of it, and a crate that may stop the process is
/// under no lints.
fn copied_lints(
    table: &Facts,
    workspace: &Workspace,
    package: &Package,
    text: &str,
    below: bool,
    held: &BTreeMap<String, lints::Set>,
) -> Result<Vec<Finding>, ReadError> {
    let unsafe_allowed = table.unsafe_allowed(&package.name);
    let inherits = inherits_lints(text);
    let own = !inherits && unsafe_allowed;
    if table.stops_allowed(&package.name) || !(own || (inherits && below)) {
        return Ok(Vec::new());
    }
    let (file, set) = if own {
        let manifest = package.directory.join("Cargo.toml");
        (manifest, lints::declared(text, Tables::Package))
    } else {
        let manifest = package.workspace.join("Cargo.toml");
        let set = lints::declared(&read(&manifest)?, Tables::Workspace);
        (manifest, set)
    };
    let aside: &[&str] = if unsafe_allowed { &[UNSAFE_CODE] } else { &[] };
    Ok(lints::laxer(held, &set, aside)
        .into_iter()
        .map(|laxer| Finding {
            file: workspace.label(&file),
            line: laxer.line,
            what: laxer.what,
        })
        .collect())
}

/// Whether a manifest has a `[workspace.dependencies]` table.
fn declares_dependencies(manifest: &str) -> bool {
    Manifest::read(manifest).is_some_and(|manifest| manifest.has(&["workspace", "dependencies"]))
}

/// The finding for a workspace in `directory` that commits no lockfile.
fn unlocked(workspace: &Workspace, directory: &Path) -> Option<Finding> {
    (!directory.join("Cargo.lock").is_file()).then(|| Finding {
        file: workspace.label(&directory.join("Cargo.toml")),
        line: 1,
        what: "is a workspace with no Cargo.lock, so what its crates reach is not judged; commit its lockfile".to_owned(),
    })
}

#[cfg(test)]
mod tests;
