//! The workspace as the rules read it: its packages, what each declares and
//! reaches, and where its sources are.
//!
//! A repository may hold more Cargo workspaces than the one at its root: a
//! crate that builds only with a tool the others do not ask for, or whose
//! dependencies the root's lockfile cannot hold, is a workspace of its own.
//! [`Workspace::read_every`] reads the root's and each one the table lists
//! as one set of packages, so a rule cannot tell which lockfile a crate is
//! under, and [`unlisted`] names a workspace on disk the table leaves out.
//!
//! What a package reaches is read from the one graph `cargo metadata`
//! resolves for the whole workspace, where a feature one crate turns on is
//! on for every crate that shares the dependency. That union holds each
//! crate to what any of them asks for, which is the stricter reading.
//! [`Workspace::alone`] reads instead what each crate reaches when it is
//! built on its own, as an application takes it: a workspace whose binary
//! turns on a runtime feature of a dependency its core crates share opts in
//! there, so the rules judge each crate by its own manifest.
//! [`Workspace::alone_through`] reads the same over the build-dependencies
//! too ([`Edges`]), for a workspace that holds what its build scripts run
//! to the same rules as what its crates ship.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use cargo_metadata::{DependencyKind, Metadata, MetadataCommand, Node, PackageId, TargetKind};

use crate::layout::{Facts, Table};

/// How a package depends on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A dependency of the package's own code.
    Normal,
    /// A dependency of its tests, examples and benchmarks only.
    Dev,
    /// A dependency of its build script.
    Build,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Normal => "a normal dependency",
            Self::Dev => "a dev-dependency",
            Self::Build => "a build-dependency",
        })
    }
}

/// Which dependencies a package built alone is followed through
/// ([`Workspace::alone_through`]).
///
/// What a crate ships is what its normal dependencies reach, which is what
/// the rules judge by default. A build script also runs code, on the
/// machine that builds the crate: a runtime there ships in nothing, but a
/// build-dependency that opens sockets or links a native library is a
/// build a sandbox refuses, so a workspace that vets everything its crates
/// run follows those edges too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Edges {
    /// Normal dependencies alone, at every depth: the code a crate ships.
    #[default]
    Normal,
    /// Normal dependencies and build-dependencies, at every depth, so a
    /// dependency's build script is followed as the crate's own is.
    NormalAndBuild,
}

impl Edges {
    /// The edges as `cargo tree --edges` names them.
    const fn cargo(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::NormalAndBuild => "normal,build",
        }
    }
}

/// One dependency a workspace package declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The depended-on package's name.
    pub name: String,
    /// How it is depended on.
    pub kind: Kind,
    /// Whether only a feature turns it on.
    pub optional: bool,
}

/// One package of the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Package {
    /// The package's name.
    pub name: String,
    /// The dependencies it declares.
    pub dependencies: Vec<Dependency>,
    /// Every package its normal dependencies reach, transitively, each with
    /// the chain of packages that leads to it, so a violation can say which
    /// dependency to look at. Read through [`Edges::NormalAndBuild`], what
    /// its build-dependencies reach is here too.
    pub reaches: BTreeMap<String, Vec<String>>,
    /// The directory its manifest is in.
    pub directory: PathBuf,
    /// The directory of the workspace it is a member of, which is where its
    /// lockfile and the lints it inherits are.
    pub workspace: PathBuf,
    /// The root source file of its library and of each of its binaries.
    pub roots: Vec<PathBuf>,
    /// The root source file of its library, when it has one: where its
    /// crate doc is.
    pub library: Option<PathBuf>,
    /// Whether its directory carries a `clippy.toml` of its own.
    pub own_clippy_config: bool,
    /// The features its manifest declares, an optional dependency's among
    /// them, each with what it turns on as the manifest writes it:
    /// another feature, `dep:<crate>`, or `<crate>/<feature>`.
    pub features: BTreeMap<String, Vec<String>>,
    /// Whether cargo would publish it to some registry.
    pub publishable: bool,
}

/// The workspace's packages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Workspace {
    /// The directory the workspace's manifest is in.
    pub root: PathBuf,
    /// Every member of the workspace.
    pub packages: Vec<Package>,
}

/// Why the workspace could not be read.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReadError {
    /// `cargo metadata` did not answer.
    Metadata(cargo_metadata::Error),
    /// `cargo tree` did not answer for one package, built alone.
    Tree {
        /// The package.
        package: String,
        /// What cargo said.
        said: String,
    },
    /// A file or directory the rules read could not be read.
    Io {
        /// What was being read.
        path: PathBuf,
        /// What the operating system said.
        source: std::io::Error,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Metadata(error) => write!(f, "cargo metadata did not answer: {error}"),
            Self::Tree { package, said } => {
                write!(f, "cargo tree did not answer for {package}: {said}")
            }
            Self::Io { path, source } => {
                write!(f, "{} could not be read: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for ReadError {}

impl Workspace {
    /// The workspace whose manifest is in `root`, as `cargo metadata`
    /// describes it.
    ///
    /// The lockfile is not rewritten: a rule is judged against the graph
    /// that is committed.
    ///
    /// # Errors
    ///
    /// When `cargo metadata` fails, which it does when the lockfile is
    /// missing or behind the manifests.
    pub fn read(root: &Path) -> Result<Self, ReadError> {
        Self::described(root, "--locked")
    }

    /// The workspace whose manifest is in `root`, and with its packages
    /// those of every workspace `table` lists below it.
    ///
    /// A listed workspace that commits no lockfile is read without its
    /// graph, so none of its packages reaches anything: [`crate::manifests`]
    /// names the missing lockfile, and every rule that reads no graph holds
    /// in the meantime.
    ///
    /// # Errors
    ///
    /// When `cargo metadata` fails for one of them, which it does when a
    /// lockfile is behind its manifests, or the root's is missing.
    pub fn read_every<L>(root: &Path, table: &Table<L>) -> Result<Self, ReadError> {
        Self::read_with(root, table.workspaces)
    }

    /// [`Workspace::read_every`], over the table's list.
    fn read_with(root: &Path, beside: &[&str]) -> Result<Self, ReadError> {
        let mut workspace = Self::read(root)?;
        for directory in beside {
            let directory = root.join(directory);
            let graph = if directory.join("Cargo.lock").is_file() {
                "--locked"
            } else {
                "--no-deps"
            };
            workspace
                .packages
                .extend(Self::described(&directory, graph)?.packages);
        }
        Ok(workspace)
    }

    /// What `cargo metadata` describes in `root`, asked with `option`.
    fn described(root: &Path, option: &str) -> Result<Self, ReadError> {
        let metadata = MetadataCommand::new()
            .manifest_path(root.join("Cargo.toml"))
            .other_options(vec![option.to_owned()])
            .exec()
            .map_err(ReadError::Metadata)?;
        Ok(Self::from_metadata(&metadata))
    }

    /// The workspace `metadata` describes.
    #[must_use]
    pub fn from_metadata(metadata: &Metadata) -> Self {
        let names: BTreeMap<&PackageId, String> = metadata
            .packages
            .iter()
            .map(|package| (&package.id, package.name.to_string()))
            .collect();
        let nodes: BTreeMap<&PackageId, &Node> = metadata
            .resolve
            .iter()
            .flat_map(|resolve| &resolve.nodes)
            .map(|node| (&node.id, node))
            .collect();
        let packages = metadata
            .workspace_packages()
            .into_iter()
            .map(|package| Package {
                name: package.name.to_string(),
                dependencies: package
                    .dependencies
                    .iter()
                    .map(|dependency| Dependency {
                        name: dependency.name.clone(),
                        kind: kind(dependency.kind),
                        optional: dependency.optional,
                    })
                    .collect(),
                reaches: reaches(&package.id, &nodes, &names),
                directory: package
                    .manifest_path
                    .parent()
                    .map(|directory| directory.as_std_path().to_path_buf())
                    .unwrap_or_default(),
                workspace: metadata.workspace_root.as_std_path().to_path_buf(),
                roots: package
                    .targets
                    .iter()
                    .filter(|target| target.kind.iter().any(shipped))
                    .map(|target| target.src_path.as_std_path().to_path_buf())
                    .collect(),
                library: package
                    .targets
                    .iter()
                    .find(|target| target.kind.iter().any(library))
                    .map(|target| target.src_path.as_std_path().to_path_buf()),
                own_clippy_config: package
                    .manifest_path
                    .parent()
                    .is_some_and(|directory| directory.join("clippy.toml").is_file()),
                features: package.features.clone().into_iter().collect(),
                // `publish = false` reads as an empty list of registries,
                // and no list at all as every registry.
                publishable: package
                    .publish
                    .as_ref()
                    .is_none_or(|registries| !registries.is_empty()),
            })
            .collect();
        Self {
            root: metadata.workspace_root.as_std_path().to_path_buf(),
            packages,
        }
    }

    /// The workspace with what each package reaches read as it is when the
    /// package is built alone, with its default features, rather than from
    /// the graph of the whole workspace.
    ///
    /// Cargo turns a dependency's features on for the whole workspace at
    /// once, so a feature that a binary asks of a dependency is on for each
    /// core crate that shares it, and the union charges the binary's
    /// runtime to them. Built alone, a crate has only what its own manifest
    /// asks for, which is what an application that takes that crate gets.
    /// The union is a superset of each crate's own reach, so a workspace
    /// whose crates turn on nothing for each other gains nothing by this,
    /// and Lunarlight's own rules read the union.
    ///
    /// It asks `cargo tree` once for each package, over its normal
    /// dependencies on every target, against the committed lockfile. A
    /// package of a workspace that commits no lockfile keeps the empty
    /// reach it was read with.
    ///
    /// # Errors
    ///
    /// [`ReadError::Tree`] when `cargo tree` fails for a package, which it
    /// does when a lockfile is behind its manifests, and [`ReadError::Io`]
    /// when cargo cannot be started.
    pub fn alone(self) -> Result<Self, ReadError> {
        self.alone_through(Edges::Normal)
    }

    /// [`Workspace::alone`], following each package's `edges`: its normal
    /// dependencies, or those and its build-dependencies, at every depth.
    ///
    /// Through [`Edges::NormalAndBuild`] a package reaches what a build
    /// script of its own or of any dependency runs, `cc` and the like
    /// among them, each with the chain that leads to it, so a rule over
    /// what a crate reaches holds its build to the same list as its code.
    ///
    /// # Errors
    ///
    /// As [`Workspace::alone`].
    pub fn alone_through(self, edges: Edges) -> Result<Self, ReadError> {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        self.alone_by(&cargo, edges)
    }

    /// [`Workspace::alone_through`], asking `cargo` for each tree.
    fn alone_by(mut self, cargo: &OsStr, edges: Edges) -> Result<Self, ReadError> {
        for package in &mut self.packages {
            let manifest = package.workspace.join("Cargo.toml");
            if package.workspace.join("Cargo.lock").is_file() {
                package.reaches = tree(cargo, &manifest, &package.name, edges)?;
            }
        }
        Ok(self)
    }

    /// The core crates of `table` that declare `feature`, in the
    /// workspace's order.
    ///
    /// A core crate builds for wasm32 with its default features, and a
    /// feature that changes what it is there (`js`, which reaches the
    /// JavaScript host) is code no default build compiles. The wasm32 step
    /// asks here which crates have one, so the next crate to grow the
    /// feature is built with it without a list being edited.
    #[must_use]
    pub fn core_with_feature<L>(&self, table: &Table<L>, feature: &str) -> Vec<&str> {
        self.core_with_feature_by(&table.facts(), feature)
    }

    /// [`Workspace::core_with_feature`], over the table's facts.
    fn core_with_feature_by(&self, table: &Facts, feature: &str) -> Vec<&str> {
        self.packages
            .iter()
            .filter(|package| {
                table
                    .row(&package.name)
                    .is_some_and(|row| row.role.is_core())
            })
            .filter(|package| package.features.contains_key(feature))
            .map(|package| package.name.as_str())
            .collect()
    }

    /// `path` as it is written from the workspace's root, for a message.
    #[must_use]
    pub fn label(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

/// Whether a manifest takes the workspace's lints, which is how a crate
/// comes under `unsafe_code = "forbid"` and the bans on `unwrap` and its kin.
#[must_use]
pub fn inherits_lints(manifest: &str) -> bool {
    let mut lines = manifest
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[lints]");
    lines.next().is_some()
        && lines
            .take_while(|line| !line.starts_with('['))
            .any(|line| line.replace(' ', "") == "workspace=true")
}

fn kind(kind: DependencyKind) -> Kind {
    match kind {
        DependencyKind::Development => Kind::Dev,
        DependencyKind::Build => Kind::Build,
        _ => Kind::Normal,
    }
}

/// Whether a target is code the crate ships, rather than a test, an example,
/// a benchmark or a build script.
fn shipped(kind: &TargetKind) -> bool {
    !matches!(
        kind,
        TargetKind::Test | TargetKind::Example | TargetKind::Bench | TargetKind::CustomBuild
    )
}

/// Whether a target is a library, of whatever kind it is linked as.
fn library(kind: &TargetKind) -> bool {
    matches!(
        kind,
        TargetKind::Lib
            | TargetKind::RLib
            | TargetKind::DyLib
            | TargetKind::CDyLib
            | TargetKind::StaticLib
            | TargetKind::ProcMacro
    )
}

fn reaches(
    root: &PackageId,
    nodes: &BTreeMap<&PackageId, &Node>,
    names: &BTreeMap<&PackageId, String>,
) -> BTreeMap<String, Vec<String>> {
    let mut seen: BTreeSet<&PackageId> = BTreeSet::new();
    let mut found = BTreeMap::new();
    let mut queue: Vec<(&PackageId, Vec<String>)> = vec![(root, Vec::new())];
    while let Some((id, chain)) = queue.pop() {
        for dependency in nodes.get(id).into_iter().flat_map(|node| &node.deps) {
            let normal = dependency
                .dep_kinds
                .iter()
                .any(|info| info.kind == DependencyKind::Normal);
            // Every package the graph resolves has a name, so only an edge
            // that is not normal, or one already followed, is passed over.
            let (true, Some(name)) = (
                normal && seen.insert(&dependency.pkg),
                names.get(&dependency.pkg),
            ) else {
                continue;
            };
            let mut chain = chain.clone();
            chain.push(name.clone());
            found.insert(name.clone(), chain.clone());
            queue.push((&dependency.pkg, chain));
        }
    }
    found
}

/// What `name`, a member of the workspace of `manifest`, reaches through
/// `edges` when it is built alone, as `cargo tree`, asked of `cargo`,
/// resolves it.
fn tree(
    cargo: &OsStr,
    manifest: &Path,
    name: &str,
    edges: Edges,
) -> Result<BTreeMap<String, Vec<String>>, ReadError> {
    let output = std::process::Command::new(cargo)
        .arg("tree")
        .arg("--manifest-path")
        .arg(manifest)
        .args(["--locked", "--package", name, "--edges", edges.cargo()])
        .args(["--target", "all", "--prefix", "depth", "--format", "{p}"])
        .output()
        .map_err(|source| ReadError::Io {
            path: manifest.to_path_buf(),
            source,
        })?;
    if !output.status.success() {
        return Err(ReadError::Tree {
            package: name.to_owned(),
            said: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    Ok(reaches_in_tree(&String::from_utf8_lossy(&output.stdout)))
}

/// Every package a tree printed with its depth before each line reaches,
/// each with the chain that first leads to it.
///
/// A line is the depth and then the package, its name first: `0app v0.1.0
/// (/path)`, `1lib v0.1.0 (/path)`. A crate's name cannot start with a
/// digit, so the depth ends where the name starts. The root, at depth 0,
/// reaches itself only through a cycle, which cargo does not resolve, so it
/// is not one of the packages it reaches.
fn reaches_in_tree(printed: &str) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    let mut path: Vec<String> = Vec::new();
    for line in printed.lines() {
        let named = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let depth = line.strip_suffix(named).map(str::parse::<usize>);
        let (Some(Ok(depth)), Some(name)) = (depth, named.split_whitespace().next()) else {
            continue;
        };
        path.truncate(depth);
        path.push(name.to_owned());
        if let Some(chain) = path.get(1..)
            && !chain.is_empty()
        {
            found
                .entry(name.to_owned())
                .or_insert_with(|| chain.to_vec());
        }
    }
    found
}

/// The directories that hold nothing of the repository's own: what a build
/// writes, and what a package manager fetches.
pub(crate) const NOT_OURS: &[&str] = &["target", "dist", "node_modules", "vendor"];

/// Every way the workspaces on disk under `root` and the list in `table`
/// differ, one sentence for each: a manifest with a `[workspace]` table
/// that the list leaves out, whose crates no rule would read, and a listed
/// directory that holds no such manifest.
///
/// A directory whose name starts with a dot is not looked in, nor is one
/// named `target`, `dist`, `node_modules` or `vendor`.
///
/// # Errors
///
/// When a directory or a manifest cannot be read.
pub fn unlisted<L>(table: &Table<L>, root: &Path) -> Result<Vec<String>, ReadError> {
    unlisted_by(table.workspaces, table.file, root)
}

/// [`unlisted`], over the table's list and the file it is written in.
fn unlisted_by(listed: &[&str], file: &str, root: &Path) -> Result<Vec<String>, ReadError> {
    let mut on_disk = Vec::new();
    for path in entries(root)? {
        if path.is_dir() {
            workspaces(&path, &mut on_disk)?;
        }
    }
    let label = |path: &Path| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string()
    };
    let on_disk: Vec<String> = on_disk.iter().map(|path| label(path)).collect();
    let mut found: Vec<String> = on_disk
        .iter()
        .filter(|directory| !listed.contains(&directory.as_str()))
        .map(|directory| {
            format!(
                "{directory}/Cargo.toml is a workspace of its own that no rule reads; list `{directory}` in the workspaces of {file}, with rows for its crates"
            )
        })
        .collect();
    found.extend(
        listed
            .iter()
            .filter(|directory| !on_disk.iter().any(|there| there == *directory))
            .map(|directory| {
                format!(
                    "{file} lists the workspace `{directory}`, which holds no manifest with a `[workspace]` table; remove it from the list"
                )
            }),
    );
    Ok(found)
}

/// Every directory at or under `directory` whose manifest opens a workspace.
fn workspaces(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), ReadError> {
    let name = directory.file_name().and_then(OsStr::to_str);
    if name.is_none_or(|name| name.starts_with('.') || NOT_OURS.contains(&name)) {
        return Ok(());
    }
    let manifest = directory.join("Cargo.toml");
    if manifest.is_file() {
        let text = std::fs::read_to_string(&manifest).map_err(|source| ReadError::Io {
            path: manifest.clone(),
            source,
        })?;
        if opens_workspace(&text) {
            found.push(directory.to_path_buf());
        }
    }
    for path in entries(directory)? {
        if path.is_dir() {
            workspaces(&path, found)?;
        }
    }
    Ok(())
}

/// Whether a manifest has a `[workspace]` table, or one below it, and so is
/// the root of a workspace.
#[must_use]
pub fn opens_workspace(manifest: &str) -> bool {
    manifest
        .lines()
        .map(str::trim)
        .any(|line| line == "[workspace]" || line.starts_with("[workspace."))
}

/// Everything directly in `directory`, sorted, so a rule names what it
/// finds in the same order on every machine.
pub(crate) fn entries(directory: &Path) -> Result<Vec<PathBuf>, ReadError> {
    let failed = |source| ReadError::Io {
        path: directory.to_path_buf(),
        source,
    };
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(directory).map_err(failed)? {
        paths.push(entry.map_err(failed)?.path());
    }
    paths.sort();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::{
        Edges, Kind, Package, ReadError, Workspace, inherits_lints, opens_workspace,
        reaches_in_tree,
    };
    use crate::table::TABLE;

    /// A workspace of one package `name`, of the workspace at `root`, that
    /// reaches `serde` by its own word.
    fn one(root: PathBuf, name: &str) -> Workspace {
        Workspace {
            root: root.clone(),
            packages: vec![Package {
                name: name.to_owned(),
                reaches: [("serde".to_owned(), vec!["serde".to_owned()])].into(),
                workspace: root,
                ..Package::default()
            }],
        }
    }

    #[test]
    fn a_package_of_a_workspace_with_no_lockfile_keeps_what_it_reached() {
        let unlocked = one(PathBuf::from("/no/such/workspace"), "lib");
        let read = unlocked
            .clone()
            .alone_by(OsStr::new("/no/such/cargo"), Edges::NormalAndBuild)
            .unwrap();
        assert_eq!(read, unlocked);
    }

    #[test]
    fn a_cargo_that_cannot_be_started_is_said_to_be_unread_by_its_manifest() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let refused = one(root.clone(), "lunarlight-arch")
            .alone_by(OsStr::new("/no/such/cargo"), Edges::Normal)
            .unwrap_err();
        assert!(
            matches!(&refused, ReadError::Io { path, .. } if *path == root.join("Cargo.toml")),
            "{refused}"
        );
        assert!(
            refused.to_string().starts_with(&format!(
                "{} could not be read: ",
                root.join("Cargo.toml").display()
            )),
            "{refused}"
        );
    }

    #[test]
    fn only_a_core_crate_that_declares_the_feature_is_named_for_it() {
        let package = |name: &str, features: &[&str]| Package {
            name: name.to_owned(),
            features: features
                .iter()
                .map(|name| ((*name).to_owned(), Vec::new()))
                .collect(),
            ..Package::default()
        };
        let workspace = Workspace {
            root: "/workspace".into(),
            packages: vec![
                package("lunarlight-clock", &["default", "js"]),
                package("lunarlight-http", &["problem"]),
                package("lunarlight-egress-fetch", &["js"]),
                package("lunarlight-unplaced", &["js"]),
                package("lunarlight-rand", &["js"]),
                package("lunarlight-files-s3", &["js"]),
                package("lunarlight-secret", &[]),
            ],
        };
        assert_eq!(
            workspace.core_with_feature(&TABLE, "js"),
            ["lunarlight-clock", "lunarlight-rand", "lunarlight-files-s3"],
            "an adapter is built for its own platform, not by the wasm32 step, and a backend by it as a core crate is"
        );
        assert_eq!(
            workspace.core_with_feature(&TABLE, "problem"),
            ["lunarlight-http"]
        );
        assert_eq!(workspace.core_with_feature(&TABLE, "json").len(), 0);
    }

    #[test]
    fn a_printed_tree_reaches_each_package_by_the_chain_first_printed() {
        let printed = "0app v0.1.0 (/w/app)\n1lib v0.1.0 (/w/lib)\n2deep v1.0.0\n3leaf v1.0.0\n1derive v1.0.0 (proc-macro)\n2deep v1.0.0 (*)\n\n1other v2.0.0\n";
        let found = reaches_in_tree(printed);
        let chain = |name: &str| found.get(name).map(|chain| chain.join(" -> "));
        assert_eq!(chain("lib").as_deref(), Some("lib"));
        assert_eq!(chain("deep").as_deref(), Some("lib -> deep"));
        assert_eq!(chain("leaf").as_deref(), Some("lib -> deep -> leaf"));
        assert_eq!(chain("derive").as_deref(), Some("derive"));
        assert_eq!(
            chain("other").as_deref(),
            Some("other"),
            "a blank line is passed over"
        );
        assert!(
            !found.contains_key("app"),
            "the root is not what it reaches"
        );
        assert_eq!(found.len(), 5);
        assert!(
            reaches_in_tree("app v0.1.0\n").is_empty(),
            "a line with no depth is passed over"
        );
        assert!(
            reaches_in_tree("0\n").is_empty(),
            "a line with no package is passed over"
        );
    }

    #[test]
    fn each_kind_of_dependency_is_named_in_a_message() {
        assert_eq!(Kind::Normal.to_string(), "a normal dependency");
        assert_eq!(Kind::Dev.to_string(), "a dev-dependency");
        assert_eq!(Kind::Build.to_string(), "a build-dependency");
    }

    #[test]
    fn a_manifest_with_the_lints_table_inherits() {
        assert!(inherits_lints(
            "[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n"
        ));
        assert!(inherits_lints(
            "[lints]\n# why\nworkspace=true\n[features]\n"
        ));
    }

    #[test]
    fn a_manifest_without_it_does_not() {
        assert!(!inherits_lints("[package]\nname = \"a\"\n"));
        assert!(!inherits_lints(
            "[lints]\n\n[dependencies]\nworkspace = true\n"
        ));
        assert!(!inherits_lints("[lints.rust]\nunsafe_code = \"allow\"\n"));
        assert!(!inherits_lints("# [lints]\n# workspace = true\n"));
    }

    #[test]
    fn a_manifest_opens_a_workspace_by_its_table_or_one_below_it() {
        assert!(opens_workspace("[package]\nname = \"a\"\n\n[workspace]\n"));
        assert!(opens_workspace("  [workspace.package]\nversion = \"1\"\n"));
        assert!(!opens_workspace("[package]\nname = \"a\"\n"));
        assert!(!opens_workspace(
            "# [workspace]\n[lints]\nworkspace = true\n"
        ));
        assert!(!opens_workspace("[workspaces]\n"));
    }
}
