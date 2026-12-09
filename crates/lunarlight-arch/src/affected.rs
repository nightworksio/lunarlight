//! What a change reaches: the crates, the PHP and TypeScript packages and
//! the vectors whose checks it can change the answer of.
//!
//! CI runs the checks of a push over what the push reaches, and the nightly
//! run over everything. A crate reaches every crate whose code depends on it,
//! and those that depend on them, and the crates whose tests depend on any of
//! those, which a change reaches no further since a crate's tests are no part
//! of what depends on it; a crate whose code changed, or its vectors,
//! reaches the component's packages in the other languages; and a package
//! reaches every package that requires it. Any of those, and the
//! specification, reaches the crate of the architecture rules, which read
//! them all. A file that every check reads, such as the lockfile, the
//! toolchain, CI itself or the vectors' format, reaches everything, and so
//! does a file this module does not know, since a check that is passed over
//! by mistake passes unseen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::workspace::{Kind, ReadError, Workspace, entries};

/// The files every check reads: a change to one reaches everything.
const SHARED_FILES: [&str; 9] = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "deny.toml",
    "clippy.toml",
    "rustfmt.toml",
    "justfile",
    "vectors/README.md",
    "vectors/run.sh",
];

/// The directories every check reads a file of, the bindings, which carry
/// every component, and the workspaces of their own beside the root's.
const SHARED_DIRECTORIES: [&str; 9] = [
    ".cargo/",
    ".config/",
    ".github/",
    "schemas/",
    "bindings/",
    "fuzz/",
    "standalone/",
    "packages/php/tools/",
    "packages/ts/tools/",
];

/// The prose the architecture rules read beside the code: the specification,
/// whose diagram and headings they hold to the table.
const READ_BY_THE_RULES: [&str; 2] = ["SPEC.md", ".docs/spec/"];

/// The crate whose suite holds the architecture rules, which read every
/// crate's sources, every vector and every package's manifest: whatever a
/// change reaches, it reaches this crate too.
const RULES: &str = env!("CARGO_PKG_NAME");

/// The directories no check of what a change reaches reads: prose, the
/// notes beside the repository, and the projects kit.yml holds the kit to,
/// which that workflow checks whenever they change.
const READ_BY_NONE: [&str; 4] = [".docs/", ".planning/", ".claude/", "examples/ci/"];

/// What depends on what: the workspace's crates, and the packages in each
/// other language by their component, each with what it requires.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Graph {
    /// Each crate of the workspace, with the crates of the workspace its
    /// code and its build script depend on.
    pub crates: BTreeMap<String, BTreeSet<String>>,
    /// Each crate of the workspace, with the crates of the workspace its
    /// tests, examples and benchmarks depend on.
    pub tests: BTreeMap<String, BTreeSet<String>>,
    /// Each PHP package by its component, with the components it requires.
    pub php: BTreeMap<String, BTreeSet<String>>,
    /// Each TypeScript package by its component, with the components it
    /// requires.
    pub ts: BTreeMap<String, BTreeSet<String>>,
    /// Each component that has a directory of vectors.
    pub vectors: BTreeSet<String>,
}

/// What a change reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// Every check, since a file they all read changed.
    Everything,
    /// The checks of these alone.
    Some {
        /// The crates whose suites can answer otherwise.
        crates: BTreeSet<String>,
        /// The PHP packages, by their component.
        php: BTreeSet<String>,
        /// The TypeScript packages, by their component.
        ts: BTreeSet<String>,
        /// The components whose vectors can be answered otherwise.
        vectors: BTreeSet<String>,
    },
}

impl Reach {
    /// The reach, a line to each thing, `everything` alone or `crate`,
    /// `php`, `ts` and `vectors` each before its name, which a script reads
    /// with `grep`.
    #[must_use]
    pub fn lines(&self) -> String {
        match self {
            Self::Everything => "everything\n".to_owned(),
            Self::Some {
                crates,
                php,
                ts,
                vectors,
            } => [
                ("crate", crates),
                ("php", php),
                ("ts", ts),
                ("vectors", vectors),
            ]
            .into_iter()
            .flat_map(|(kind, names)| names.iter().map(move |name| format!("{kind} {name}\n")))
            .collect(),
        }
    }
}

/// The component a crate is the Rust implementation of, by its name.
fn component(name: &str) -> &str {
    name.strip_prefix("lunarlight-").unwrap_or(name)
}

/// The name in `path` after `prefix`, up to the next `/`.
fn named<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(prefix)?;
    rest.split_once('/').map(|(name, _)| name)
}

/// Everything that depends on `start`, `start` among it, in `graph`.
fn dependants(
    graph: &BTreeMap<String, BTreeSet<String>>,
    start: BTreeSet<String>,
) -> BTreeSet<String> {
    let mut waiting: Vec<String> = start.iter().cloned().collect();
    let mut reached = start;
    while let Some(name) = waiting.pop() {
        for (other, needs) in graph {
            if needs.contains(&name) && reached.insert(other.clone()) {
                waiting.push(other.clone());
            }
        }
    }
    reached
}

/// What the change of `paths` reaches in `graph`.
#[must_use]
pub fn reached(paths: &[&str], graph: &Graph) -> Reach {
    let mut crates = BTreeSet::new();
    let mut php = BTreeSet::new();
    let mut ts = BTreeSet::new();
    let mut components = BTreeSet::new();
    let mut rules = false;
    for path in paths {
        if SHARED_FILES.contains(path)
            || SHARED_DIRECTORIES
                .iter()
                .any(|directory| path.starts_with(directory))
        {
            return Reach::Everything;
        }
        if READ_BY_THE_RULES
            .iter()
            .any(|entry| path.starts_with(entry))
        {
            rules = true;
            continue;
        }
        let prose = !path.contains('/')
            && Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
        if prose
            || READ_BY_NONE
                .iter()
                .any(|directory| path.starts_with(directory))
        {
            continue;
        }
        if let Some(name) = named(path, "crates/").filter(|name| graph.crates.contains_key(*name)) {
            crates.insert(name.to_owned());
        } else if let Some(name) =
            named(path, "packages/php/").filter(|name| graph.php.contains_key(*name))
        {
            php.insert(name.to_owned());
        } else if let Some(name) =
            named(path, "packages/ts/").filter(|name| graph.ts.contains_key(*name))
        {
            ts.insert(name.to_owned());
        } else if let Some(name) =
            named(path, "vectors/").filter(|name| graph.vectors.contains(*name))
        {
            components.insert(name.to_owned());
        } else {
            return Reach::Everything;
        }
        rules = true;
    }
    let code = dependants(&graph.crates, crates);
    let crates: BTreeSet<String> = graph
        .tests
        .iter()
        .filter(|(_, needs)| !needs.is_disjoint(&code))
        .map(|(name, _)| name.clone())
        .chain(code.iter().cloned())
        .collect();
    components.extend(code.iter().map(|name| component(name).to_owned()));
    // A component's vectors are answered by its own crate's suite, so a
    // change to them reaches that crate and none that depends on it.
    let crates: BTreeSet<String> = crates
        .into_iter()
        .chain(
            rules
                .then(|| RULES.to_owned())
                .filter(|name| graph.crates.contains_key(name)),
        )
        .chain(
            components
                .iter()
                .map(|name| format!("lunarlight-{name}"))
                .filter(|name| graph.crates.contains_key(name)),
        )
        .collect();
    php.extend(
        components
            .iter()
            .filter(|name| graph.php.contains_key(*name))
            .cloned(),
    );
    ts.extend(
        components
            .iter()
            .filter(|name| graph.ts.contains_key(*name))
            .cloned(),
    );
    Reach::Some {
        crates,
        php: dependants(&graph.php, php),
        ts: dependants(&graph.ts, ts),
        vectors: components
            .into_iter()
            .filter(|name| graph.vectors.contains(name))
            .collect(),
    }
}

/// The graph of the workspace in `root`, as `workspace` and the manifests of
/// the packages under `packages/` and the directories of `vectors/` say.
///
/// # Errors
///
/// When a directory or a manifest of a package cannot be read.
pub fn graph(root: &Path, workspace: &Workspace) -> Result<Graph, ReadError> {
    let members: BTreeSet<&str> = workspace
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect();
    let needs = |tests: bool| -> BTreeMap<String, BTreeSet<String>> {
        workspace
            .packages
            .iter()
            .map(|package| {
                let needs = package
                    .dependencies
                    .iter()
                    .filter(|dependency| (dependency.kind == Kind::Dev) == tests)
                    .map(|dependency| dependency.name.as_str())
                    .filter(|name| members.contains(name))
                    .map(str::to_owned)
                    .collect();
                (package.name.clone(), needs)
            })
            .collect()
    };
    Ok(Graph {
        crates: needs(false),
        tests: needs(true),
        php: requires(
            &root.join("packages/php"),
            "composer.json",
            "require",
            "nightworksio/lunarlight-",
        )?,
        ts: requires(
            &root.join("packages/ts"),
            "package.json",
            "dependencies",
            "@nightworksio/lunarlight-",
        )?,
        vectors: entries(&root.join("vectors"))?
            .into_iter()
            .filter(|path| path.is_dir())
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect(),
    })
}

/// Each package below `directory` that has a `manifest`, by its directory's
/// name, with the components the object `key` of its manifest names after
/// `prefix`.
fn requires(
    directory: &Path,
    manifest: &str,
    key: &str,
    prefix: &str,
) -> Result<BTreeMap<String, BTreeSet<String>>, ReadError> {
    let mut found = BTreeMap::new();
    for path in entries(directory)? {
        let file = path.join(manifest);
        if !file.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&file).map_err(|source| ReadError::Io {
            path: file.clone(),
            source,
        })?;
        // A manifest that is no JSON requires nothing here; the package's
        // own checks refuse it.
        let read: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let needs = read
            .get(key)
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flat_map(|object| object.keys())
            .filter_map(|name| name.strip_prefix(prefix))
            .map(str::to_owned)
            .collect();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        found.insert(name, needs);
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
