//! The lints a manifest sets, and whether one manifest holds every lint of
//! another as strictly.
//!
//! A crate comes under the workspace's lints by `[lints] workspace = true`.
//! Two kinds of crate cannot: the one that may hold `unsafe`, which the
//! workspace's table forbids, and a crate of another workspace, which
//! inherits that workspace's table. Each repeats the lints by hand, and a
//! copy made by hand misses the next lint the root's table gains, with
//! nothing failing. [`laxer`] names what a copy lacks.
//!
//! A manifest is read line by line, as [`crate::manifests`] reads it. A lint
//! is seen where it is written as a key of `[lints.<tool>]` or
//! `[workspace.lints.<tool>]`, with its level as a string or as the `level`
//! of an inline table. Written any other way it reads as not set, and so is
//! named as missing.

use std::collections::BTreeMap;
use std::fmt;

/// How strongly a lint is held, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The lint is off.
    Allow,
    /// It warns.
    Warn,
    /// It fails the build, and code may lower it again.
    Deny,
    /// It fails the build, and no code may lower it.
    Forbid,
}

impl Level {
    fn named(name: &str) -> Option<Self> {
        match name {
            "allow" => Some(Self::Allow),
            "warn" => Some(Self::Warn),
            "deny" => Some(Self::Deny),
            "forbid" => Some(Self::Forbid),
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Allow => "allow",
            Self::Warn => "warn",
            Self::Deny => "deny",
            Self::Forbid => "forbid",
        })
    }
}

/// One lint a manifest sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Set {
    /// The line it is set on, counted from one.
    pub line: usize,
    /// The level it is set to.
    pub level: Level,
}

/// Which tables of a manifest are read for lints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tables {
    /// `[lints.<tool>]`: what one crate sets for itself.
    Package,
    /// `[workspace.lints.<tool>]`: what a workspace's crates inherit.
    Workspace,
}

impl Tables {
    fn prefix(self) -> &'static str {
        match self {
            Self::Package => "lints.",
            Self::Workspace => "workspace.lints.",
        }
    }
}

/// The lints `manifest` sets in `tables`, each by its name as an attribute
/// writes it: `unsafe_code` for rustc's, `clippy::unwrap_used` for a tool's.
#[must_use]
pub fn declared(manifest: &str, tables: Tables) -> BTreeMap<String, Set> {
    let mut found = BTreeMap::new();
    let mut tool: Option<&str> = None;
    for (index, line) in manifest.lines().enumerate() {
        let line = line.split('#').next().unwrap_or(line).trim();
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            tool = header.trim().strip_prefix(tables.prefix());
            continue;
        }
        let (Some(tool), Some((key, value))) = (tool, line.split_once('=')) else {
            continue;
        };
        let Some(level) = level(value) else {
            continue;
        };
        let name = match tool {
            "rust" => key.trim().to_owned(),
            tool => format!("{tool}::{}", key.trim()),
        };
        found.insert(
            name,
            Set {
                line: index + 1,
                level,
            },
        );
    }
    found
}

/// The level a lint's value sets: `"deny"`, or `{ level = "deny", … }`.
fn level(value: &str) -> Option<Level> {
    let value = value.trim();
    let quoted = match value.strip_prefix('{') {
        Some(table) => table
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| key.trim() == "level")
            .map(|(_, level)| level.trim().trim_end_matches('}').trim())?,
        None => value,
    };
    Level::named(quoted.strip_prefix('"')?.strip_suffix('"')?)
}

/// One lint of `shared` that `own` does not hold as strictly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laxer {
    /// The line of the manifest that sets it too low, or 1 when it is not
    /// set at all.
    pub line: usize,
    /// What is wrong, and what to do instead.
    pub what: String,
}

/// Every lint of `shared` that `own` leaves out or sets to a lower level,
/// in the order of their names. A lint named in `aside` is not asked for,
/// and neither is one `shared` allows: no level is lower, and a lint left
/// out is held at its default, which is at least `allow`. `own` may set
/// more lints than `shared` does, and any of them higher.
#[must_use]
pub fn laxer(
    shared: &BTreeMap<String, Set>,
    own: &BTreeMap<String, Set>,
    aside: &[&str],
) -> Vec<Laxer> {
    shared
        .iter()
        .filter(|(name, held)| held.level > Level::Allow && !aside.contains(&name.as_str()))
        .filter_map(|(name, held)| match own.get(name) {
            None => Some(Laxer {
                line: 1,
                what: format!(
                    "does not set the lint `{name}`, which the root workspace's lints hold at {}; set it as strictly",
                    held.level
                ),
            }),
            Some(set) if set.level < held.level => Some(Laxer {
                line: set.line,
                what: format!(
                    "sets the lint `{name}` to {}, which the root workspace's lints hold at {}; set it as strictly",
                    set.level, held.level
                ),
            }),
            Some(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "[workspace]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"deny\" # Why.\n\n[workspace.lints.clippy]\npedantic = { level = \"warn\", priority = -1 }\nunwrap_used = \"deny\"\n\n[profile.dev]\ndebug = \"deny\"\n";

    fn levels(manifest: &str, tables: Tables) -> Vec<(String, usize, Level)> {
        declared(manifest, tables)
            .into_iter()
            .map(|(name, set)| (name, set.line, set.level))
            .collect()
    }

    #[test]
    fn a_lint_is_read_with_its_tool_its_line_and_its_level() {
        assert_eq!(
            levels(ROOT, Tables::Workspace),
            [
                ("clippy::pedantic".to_owned(), 8, Level::Warn),
                ("clippy::unwrap_used".to_owned(), 9, Level::Deny),
                ("missing_docs".to_owned(), 5, Level::Deny),
                ("unsafe_code".to_owned(), 4, Level::Forbid),
            ]
        );
        assert_eq!(levels(ROOT, Tables::Package), []);
    }

    #[test]
    fn a_crate_s_own_tables_are_not_its_workspace_s() {
        let own = "[lints.rust]\nmissing_docs = \"warn\"\n[lints.clippy]\ntodo = { priority = 1, level = \"allow\" }\n";
        assert_eq!(
            levels(own, Tables::Package),
            [
                ("clippy::todo".to_owned(), 4, Level::Allow),
                ("missing_docs".to_owned(), 2, Level::Warn),
            ]
        );
        assert_eq!(levels(own, Tables::Workspace), []);
    }

    #[test]
    fn what_is_not_a_lint_with_a_level_is_not_read() {
        for manifest in [
            "[lints]\nworkspace = true\n",
            "[lints.rust]\n# unsafe_code = \"forbid\"\n",
            "[lints.rust]\nunsafe_code = \"loud\"\n",
            "[lints.rust]\nunsafe_code = forbid\n",
            "[lints.rust]\nunsafe_code = \"forbid\n",
            "[lints.rust]\nunsafe_code\n",
            "[lints.rust]\nunsafe_code = { priority = 1 }\n",
            "[lints.rust]\nunsafe_code = { level }\n",
            "[package.lints.rust]\nunsafe_code = \"forbid\"\n",
            "[lints.rust]\n[dependencies]\nunsafe_code = \"forbid\"\n",
        ] {
            assert_eq!(levels(manifest, Tables::Package), [], "{manifest}");
        }
    }

    #[test]
    fn the_levels_are_ordered_weakest_first_and_named_as_written() {
        assert!(Level::Allow < Level::Warn);
        assert!(Level::Warn < Level::Deny);
        assert!(Level::Deny < Level::Forbid);
        for (level, name) in [
            (Level::Allow, "allow"),
            (Level::Warn, "warn"),
            (Level::Deny, "deny"),
            (Level::Forbid, "forbid"),
        ] {
            assert_eq!(level.to_string(), name);
            assert_eq!(Level::named(name), Some(level));
        }
    }

    fn said(own: &str, aside: &[&str]) -> Vec<(usize, String)> {
        laxer(
            &declared(ROOT, Tables::Workspace),
            &declared(own, Tables::Package),
            aside,
        )
        .into_iter()
        .map(|laxer| (laxer.line, laxer.what))
        .collect()
    }

    const COPY: &str = "[lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"forbid\"\nunsafe_op_in_unsafe_fn = \"deny\"\n\n[lints.clippy]\npedantic = { level = \"deny\", priority = -1 }\nunwrap_used = \"deny\"\n";

    #[test]
    fn a_copy_that_sets_every_lint_as_strictly_or_stricter_lacks_nothing() {
        assert_eq!(said(COPY, &[]), []);
    }

    #[test]
    fn a_lint_the_copy_leaves_out_or_lowers_is_named() {
        let lowered = COPY
            .replace("unwrap_used = \"deny\"\n", "unwrap_used = \"warn\"\n")
            .replace("missing_docs = \"forbid\"\n", "");
        assert_eq!(
            said(&lowered, &[]),
            [
                (
                    7,
                    "sets the lint `clippy::unwrap_used` to warn, which the root workspace's lints hold at deny; set it as strictly".to_owned()
                ),
                (
                    1,
                    "does not set the lint `missing_docs`, which the root workspace's lints hold at deny; set it as strictly".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_lint_set_aside_is_not_asked_for_and_no_other_is_passed_over() {
        let without = COPY.replace("unsafe_code = \"forbid\"\n", "");
        assert_eq!(said(&without, &["unsafe_code"]), []);
        assert_eq!(
            said(&without, &["missing_docs"]),
            [(
                1,
                "does not set the lint `unsafe_code`, which the root workspace's lints hold at forbid; set it as strictly".to_owned()
            )]
        );
        let allowed = COPY.replace("unsafe_code = \"forbid\"", "unsafe_code = \"deny\"");
        assert_eq!(said(&allowed, &[]).len(), 1);
        assert_eq!(said(&allowed, &["unsafe_code"]), []);
    }

    #[test]
    fn a_lint_the_root_allows_asks_nothing_of_a_copy() {
        let root = ROOT.replace("unwrap_used = \"deny\"", "unwrap_used = \"allow\"");
        let without = COPY.replace("unwrap_used = \"deny\"\n", "");
        let laxer_than = |root: &str| {
            laxer(
                &declared(root, Tables::Workspace),
                &declared(&without, Tables::Package),
                &[],
            )
            .len()
        };
        assert_eq!(laxer_than(&root), 0);
        assert_eq!(laxer_than(ROOT), 1, "the lint the root denies");
    }
}
