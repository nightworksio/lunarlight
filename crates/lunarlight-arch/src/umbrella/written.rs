//! The lists of a whole carrier, written from the table.
//!
//! An umbrella crate names each component in its default or its layer's
//! feature, as a feature of its own, in the features that reach across the
//! components, as a dependency and as a re-export, and each part of it as
//! a feature beside it. Every one of them follows from the table and the
//! components' manifests, so a list kept by hand is the table written out
//! a second time, and a new component is as many edits, which the rules
//! then check. So the lists are written instead.
//!
//! What a file keeps of its own is what stands above a line that names the
//! command, [`MANIFEST`] in the manifest and [`LIBRARY`] in the library:
//! the package, its tests and its lints, and the crate doc. Everything
//! below that line is written, each list by the components' short names.
//! `lunarlight-arch umbrella --write` writes the files again ([`write()`]),
//! `lunarlight-arch umbrella` names each that is not what it would write
//! ([`check`]), and [`findings`] holds both files to it as a rule.

use std::fmt::{self, Write as _};
use std::path::PathBuf;

use super::{Carriers, over_each};
use crate::layout::Table;
use crate::workspace::{ReadError, Workspace};

/// The line that ends what a manifest keeps of its own: what follows it is
/// written.
pub const MANIFEST: &str = "# What follows is written by `lunarlight-arch umbrella --write` from the table and the components' manifests.";

/// The line that ends what a library keeps of its own: what follows it is
/// written.
pub const LIBRARY: &str =
    "// What follows is written by `lunarlight-arch umbrella --write` from the table.";

/// The comment and the header of the dependencies that are named off
/// wasm32 alone.
const NATIVE: &str = "# The components that reach a runtime or a C library no wasm32 target has,
# named off wasm32 alone, so the default builds on every target.
[target.'cfg(not(target_family = \"wasm\"))'.dependencies]
";

/// One component as a whole carrier names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Named<'a> {
    /// Its package name.
    pub(super) name: &'a str,
    /// Its short name, which its feature and its re-export are named by.
    pub(super) short: &'a str,
    /// The feature of its layer, which turns it on, for a core crate or a
    /// backend of a layer that has one.
    pub(super) layer: Option<&'a str>,
    /// Whether it is named off wasm32 alone.
    pub(super) native: bool,
    /// Whether its crate has a default, which the carrier leaves out so
    /// that each part can be left out with it.
    pub(super) defaults: bool,
    /// The features of its crate that are its parts, by name.
    pub(super) parts: Vec<&'a str>,
    /// Those of its parts that a build asks for by name, which the default
    /// leaves out.
    pub(super) opt_in: Vec<&'a str>,
    /// The features that reach across the components that its crate
    /// declares, its own name not among them.
    pub(super) across: Vec<&'a str>,
}

/// `own` up to the line `mark`, each line with its end: what a file keeps
/// of its own. A file without the line keeps all of it, and is written
/// below it.
#[must_use]
pub fn kept(own: &str, mark: &str) -> String {
    own.lines()
        .take_while(|line| *line != mark)
        .flat_map(|line| [line, "\n"])
        .collect()
}

/// `key = [...]` of `entries`, on one line where there is at most one.
fn listed(key: &str, entries: &[String]) -> String {
    match entries {
        [] => format!("{key} = []\n"),
        [entry] => format!("{key} = [\"{entry}\"]\n"),
        _ => {
            let mut text = format!("{key} = [\n");
            for entry in entries {
                text.push_str("  \"");
                text.push_str(entry);
                text.push_str("\",\n");
            }
            text.push_str("]\n");
            text
        }
    }
}

/// The weak entry `<crate>?/<feature>` of each component of `named` that
/// declares `feature`.
fn reached(named: &[Named<'_>], feature: &str) -> Vec<String> {
    named
        .iter()
        .filter(|one| one.across.contains(&feature))
        .map(|one| format!("{}?/{feature}", one.name))
        .collect()
}

/// The line that names `one` as a dependency.
fn dependency(one: &Named<'_>) -> String {
    let defaults = if one.defaults {
        ", default-features = false"
    } else {
        ""
    };
    format!(
        "{} = {{ workspace = true, optional = true{defaults} }}\n",
        one.name
    )
}

/// What a whole carrier's manifest holds below [`MANIFEST`], from the
/// components it carries, `named` by their short names, the features of
/// the `layers` in their order, and the features that reach `across`.
///
/// The default turns on each layer's feature, each component that is in
/// none, and each part but those a build asks for by name. A layer's feature turns on its components, and a
/// feature that reaches across, its feature in each component that has
/// it. A component's feature turns on its crate alone, and each part the
/// component and that feature of its crate; a component whose name is a
/// feature that reaches across turns it on in the others too. The
/// dependencies follow, the ones named off wasm32 in a section of their
/// own.
pub(super) fn manifest(named: &[Named<'_>], layers: &[&str], across: &[&str]) -> String {
    let part = |one: &Named<'_>, feature: &str| format!("{}-{feature}", one.short);
    let mut default: Vec<String> = layers.iter().map(|layer| (*layer).to_owned()).collect();
    default.extend(
        named
            .iter()
            .filter(|one| one.layer.is_none())
            .map(|one| one.short.to_owned()),
    );
    default.extend(named.iter().flat_map(|one| {
        one.parts
            .iter()
            .filter(|name| !one.opt_in.contains(name))
            .map(move |name| part(one, name))
    }));
    let mut text = format!("{MANIFEST}\n\n[features]\n");
    text.push_str(&listed("default", &default));
    for layer in layers {
        let core: Vec<String> = named
            .iter()
            .filter(|one| one.layer == Some(*layer))
            .map(|one| one.short.to_owned())
            .collect();
        text.push_str(&listed(layer, &core));
    }
    for feature in across {
        if !named.iter().any(|one| one.short == *feature) {
            text.push_str(&listed(feature, &reached(named, feature)));
        }
    }
    for one in named {
        let mut own = vec![format!("dep:{}", one.name)];
        if across.contains(&one.short) {
            own.extend(reached(named, one.short));
        }
        text.push_str(&listed(one.short, &own));
        for name in &one.parts {
            let turns = [one.short.to_owned(), format!("{}?/{name}", one.name)];
            text.push_str(&listed(&part(one, name), &turns));
        }
    }
    text.push_str("\n[dependencies]\n");
    let (native, everywhere): (Vec<&Named<'_>>, Vec<&Named<'_>>) =
        named.iter().partition(|one| one.native);
    text.extend(everywhere.into_iter().map(dependency));
    if !native.is_empty() {
        text.push('\n');
        text.push_str(NATIVE);
        text.extend(native.into_iter().map(dependency));
    }
    text
}

/// What a whole carrier's library holds below [`LIBRARY`]: each component
/// of `named` re-exported under its short name behind its feature, and off
/// wasm32 alone where it is named so.
pub(super) fn library(named: &[Named<'_>]) -> String {
    let mut text = format!("{LIBRARY}\n");
    for one in named {
        let feature = format!("feature = \"{}\"", one.short);
        let cfg = if one.native {
            format!("all({feature}, not(target_family = \"wasm\"))")
        } else {
            feature
        };
        let (path, alias) = (one.name.replace('-', "_"), one.short.replace('-', "_"));
        // A text takes whatever is written to it.
        let _ = writeln!(text, "\n#[cfg({cfg})]\npub use {path} as {alias};");
    }
    text
}

/// Every file of a whole carrier of `carriers` that is not what the table
/// and the components' manifests write, with the text it is to hold.
///
/// # Errors
///
/// When a carrier's manifest or library cannot be read.
pub fn stale<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<Vec<(PathBuf, String)>, ReadError> {
    over_each(table, workspace, carriers, &|judged, carrier| {
        judged.unwritten(carrier)
    })
}

/// Each file [`stale`] names, as a sentence that says how to mend it.
///
/// # Errors
///
/// When a carrier's manifest or library cannot be read.
pub fn findings<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<Vec<String>, ReadError> {
    Ok(stale(table, workspace, carriers)?
        .iter()
        .map(|(path, _)| {
            format!(
                "{} is not what the table and the components' manifests write; write it again with `cargo run -p lunarlight-arch -- umbrella --write`",
                workspace.label(path)
            )
        })
        .collect())
}

/// Why the files are not all as the table writes them, or could not be
/// made so.
#[derive(Debug)]
pub enum Error {
    /// A file they are written from could not be read.
    Read(ReadError),
    /// A file could not be written.
    Write {
        /// The file.
        path: PathBuf,
        /// What the operating system said.
        source: std::io::Error,
    },
    /// These files, as written from the workspace's root, are not what the
    /// table writes.
    Stale(Vec<String>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => fmt::Display::fmt(error, f),
            Self::Write { path, source } => {
                write!(f, "{} could not be written: {source}", path.display())
            }
            Self::Stale(files) => write!(
                f,
                "not what `lunarlight-arch umbrella --write` writes: {}",
                files.join(", ")
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<ReadError> for Error {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}

/// Whether every file is as the table writes it, which is what
/// `lunarlight-arch umbrella` asks.
///
/// # Errors
///
/// [`Error::Stale`], naming each file [`stale`] names, when there is one,
/// and [`Error::Read`] when a file cannot be read.
pub fn check<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<(), Error> {
    let files: Vec<String> = stale(table, workspace, carriers)?
        .iter()
        .map(|(path, _)| workspace.label(path))
        .collect();
    if files.is_empty() {
        return Ok(());
    }
    Err(Error::Stale(files))
}

/// Writes every file [`stale`] names with the text it is to hold, and
/// answers each it wrote, as written from the workspace's root.
///
/// # Errors
///
/// When a file cannot be read, or cannot be written.
pub fn write<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<Vec<String>, Error> {
    let mut wrote = Vec::new();
    for (path, text) in stale(table, workspace, carriers)? {
        if let Err(source) = std::fs::write(&path, text) {
            return Err(Error::Write { path, source });
        }
        wrote.push(workspace.label(&path));
    }
    Ok(wrote)
}

/// What `lunarlight-arch umbrella --write` says of the files [`write()`]
/// wrote: each, a file to a line, or that none needed it.
#[must_use]
pub fn said(wrote: &[String]) -> String {
    if wrote.is_empty() {
        return "nothing to write: every whole carrier's manifest and library are as written\n"
            .to_owned();
    }
    wrote
        .iter()
        .flat_map(|file| [file.as_str(), "\n"])
        .collect()
}

#[cfg(test)]
mod tests;
