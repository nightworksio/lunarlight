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
//!   a core crate's is the workspace's file less the bans the table lifts
//!   for it. Whatever bans it holds, it repeats every other setting of the
//!   workspace's file. Clippy reads the nearest `clippy.toml` and no other, so a
//!   stray one silently lifts every ban on ambient I/O, and a copy made by
//!   hand misses the next ban the workspace's file gains.
//!
//! A manifest is read line by line rather than as TOML, because no TOML
//! reader is in the dependency tree and these rules do not earn one. What
//! that reading cannot see is written on [`outside_the_table`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use crate::layout::{Bans, Facts, Table};
use crate::lints::{self, Tables};
use crate::workspace::{Package, ReadError, Workspace, inherits_lints};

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
                if key == "workspace"
                    && value == "true"
                    && let Some(entry) = open.get_mut(name)
                {
                    entry.1 = true;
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

/// The settings of a `clippy.toml` that are not bans, each as its line is
/// written: what tests may do, and the names prose may hold.
#[must_use]
pub fn settings(config: &str) -> BTreeSet<&str> {
    config
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|line| !line.starts_with("disallowed-") && !line.starts_with(['{', ']']))
        .collect()
}

/// How a crate's own `clippy.toml` differs from the workspace's file less
/// the bans in `lifted`, one sentence for each difference. `table` is the
/// file the crate's row is written in, which a sentence names.
///
/// A ban is known by its path, so a crate may give its own reason for one.
/// It may also ban more than the workspace does.
#[must_use]
pub fn drift(workspace: &str, own: &str, lifted: &[&str], table: &str) -> Vec<String> {
    let (kept, held) = (banned(workspace), banned(own));
    let mut found = Vec::new();
    for path in &kept {
        match (held.contains(path), lifted.contains(path)) {
            (true, false) | (false, true) => {}
            (false, false) => found.push(format!(
                "does not ban {path}, which the workspace's clippy.toml bans; repeat the ban, or lift it for this crate in {table} with the reason"
            )),
            (true, true) => found.push(format!(
                "still bans {path}, which the table lifts for this crate; drop it from the row in {table}"
            )),
        }
    }
    for path in lifted {
        if !kept.contains(path) {
            found.push(format!(
                "is allowed {path} by the table, which the workspace's clippy.toml does not ban; drop it from the row in {table}"
            ));
        }
    }
    found.extend(unrepeated(workspace, own));
    found
}

/// The settings of the workspace's `clippy.toml` that a crate's own does
/// not repeat, one sentence for each: what tests may do, and the names
/// prose may hold. Clippy reads the nearest file and no other, so a setting
/// that is not repeated is not in force.
///
/// A setting whose value is a list on one line is repeated when the crate's
/// list holds every item of the workspace's; it may hold more. Any other
/// setting is repeated as it is written.
#[must_use]
pub fn unrepeated(workspace: &str, own: &str) -> Vec<String> {
    let written = settings(own);
    let mut found = Vec::new();
    for setting in settings(workspace) {
        if written.contains(setting) {
            continue;
        }
        let ours = listed(setting).and_then(|(key, items)| {
            let theirs = written
                .iter()
                .find_map(|line| listed(line).filter(|(other, _)| *other == key))?;
            Some((key, items, theirs.1))
        });
        match ours {
            Some((key, items, theirs)) => found.extend(
                items
                    .into_iter()
                    .filter(|item| !theirs.contains(item))
                    .map(|item| {
                        format!(
                            "does not repeat {item} of `{key}` from the workspace's clippy.toml"
                        )
                    }),
            ),
            None => found.push(format!(
                "does not repeat `{setting}` from the workspace's clippy.toml"
            )),
        }
    }
    found
}

/// The key and the items of a setting whose value is a list on one line:
/// `key = [one, two]`.
fn listed(setting: &str) -> Option<(&str, Vec<&str>)> {
    let (key, value) = setting.split_once('=')?;
    let items = value.trim().strip_prefix('[')?.strip_suffix(']')?;
    Some((
        key.trim(),
        items
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect(),
    ))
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
            // Its bans are its own, and the other settings are everyone's.
            (Bans::Own, true) => unrepeated(shared, &read(&file)?)
                .into_iter()
                .map(finding)
                .collect(),
            (Bans::Workspace, true) => vec![finding(format!(
                "is a clippy.toml of {}'s own, which lifts the workspace's bans on ambient I/O; delete it, or say in {} which bans it lifts and why",
                package.name, table.file
            ))],
            (Bans::Lifts(_), false) => vec![finding(format!(
                "is missing: the table lifts bans for {}, which carries no clippy.toml of its own; drop the lift from its row",
                package.name
            ))],
            (Bans::Lifts(lifted), true) => drift(shared, &read(&file)?, lifted, table.file)
                .into_iter()
                .map(finding)
                .collect(),
        },
    )
}

fn read(path: &Path) -> Result<String, ReadError> {
    std::fs::read_to_string(path).map_err(|source| ReadError::Io {
        path: path.to_path_buf(),
        source,
    })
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
    manifest
        .lines()
        .any(|line| line.split('#').next().unwrap_or(line).trim() == "[workspace.dependencies]")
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
