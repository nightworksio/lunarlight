//! The rule over the constants a twin reads.
//!
//! A bound, a name or a list a crate declares is written again in its
//! package of another language, and nothing but a test holds the two
//! together. A unit test of the crate writes them into `tables.json` at
//! its root, and a test of the package reads them there (AGENTS.md, rule
//! 4). So every crate that has a package of its name in another language
//! has that file. A package that no crate is named as has no crate to
//! read.
//!
//! A crate that declares no public constant has nothing to write, and a
//! list names it, with why. The list is held as closely as the crates
//! are: a crate on it that has the file, that has no package in another
//! language, or that declares a public constant is named too, so nothing
//! is let off by being listed.
//!
//! A file nobody reads holds nothing together, so a test of each package
//! reads its crate's. Every language's tests read it with a function named
//! for it that takes the component, `tables('http')` in TypeScript and
//! `vectors.Tables(t, "http")` in Go, and that call is what is looked for,
//! in any source of the language: a language may keep the tests of every
//! package in one place. Which constants a package repeats is the
//! package's to say, in the test that reads them.
//!
//! A package that is a layer over the engine may repeat none, and has no
//! constant to hold to its crate's. A second list names those, and one on
//! it that reads the file, or that is no package, is named too. What this
//! cannot see is a constant such a package repeats all the same.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::Path;

use proc_macro2::TokenTree;

use crate::layout::Table;
use crate::source::{collect, flat, read, trees};
use crate::walk;
use crate::workspace::{ReadError, entries};

/// The file a crate's constants are written into, at its root, as
/// testkit's `tables` writes it.
pub const FILE: &str = "tables.json";

/// Where a language keeps its packages, each in a directory of its
/// component's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packages {
    /// The directory they are in, from the root.
    pub directory: &'static str,
    /// The file that makes a directory there a package.
    pub manifest: &'static str,
    /// The extension of a source of the language, tests among them.
    pub extension: &'static str,
}

/// What is let off reading, each held to what its list says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exempt<'a> {
    /// The components whose crate declares no public constant, each without
    /// the table's prefix.
    pub without: &'a [&'a str],
    /// The packages that repeat no constant of their crate, each by its
    /// directory from the root, such as `packages/go/locale`.
    pub repeats_none: &'a [&'a str],
}

/// The constant that holds a crate's messages, which is no constant a twin
/// repeats: a twin's messages are written from the same catalog by the
/// generator, and held to it there.
const CATALOG: &str = "MESSAGES";

/// The name of the first public constant `source` declares: a `pub const`
/// of a module or of a type, named in capitals. One a crate keeps to
/// itself, `const` or `pub(crate) const`, is none, and neither is a
/// `pub const fn` or `MESSAGES`, a catalog. `None` too when the text is not Rust.
#[must_use]
pub fn constant(source: &str) -> Option<String> {
    let names: Vec<String> = flat(&trees(source.parse().ok()?))
        .iter()
        .filter(|tree| matches!(tree, TokenTree::Ident(_)))
        .map(ToString::to_string)
        .collect();
    names.windows(3).find_map(|run| match run {
        [public, kind, name]
            if public == "pub"
                && kind == "const"
                && name != CATALOG
                && name.starts_with(|first: char| first.is_ascii_uppercase()) =>
        {
            Some(name.clone())
        }
        _ => None,
    })
}

/// The first public constant a crate declares under `sources`, as the file
/// it is in and its name.
fn declared(root: &Path, sources: &Path) -> Result<Option<(String, String)>, ReadError> {
    for file in collect(sources)? {
        if let Some(name) = constant(&read(&file)?) {
            return Ok(Some((walk::from(root, &file), name)));
        }
    }
    Ok(None)
}

/// Every component that has a twin: a crate under `root/crates` whose name
/// is `prefix` and the name of a package of one of `languages`, each with
/// its packages in the order of the languages, as they are written from the
/// root. A language whose directory is not there has no package.
fn twinned(
    prefix: &str,
    languages: &[Packages],
    root: &Path,
) -> Result<BTreeMap<String, Vec<String>>, ReadError> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for language in languages {
        let directory = root.join(language.directory);
        if !directory.is_dir() {
            continue;
        }
        for package in entries(&directory)? {
            let name = walk::name(&package);
            let member = root.join("crates").join(format!("{prefix}{name}"));
            if package.join(language.manifest).is_file() && member.is_dir() {
                let twin = format!("{}/{name}", language.directory);
                found.entry(name).or_default().push(twin);
            }
        }
    }
    Ok(found)
}

/// The arguments of every call in `source` of a function that reads a
/// crate's tables, `tables(…)` or `Tables(…)`, as they are written.
fn asked(source: &str) -> impl Iterator<Item = &str> {
    source
        .match_indices("ables(")
        .filter_map(move |(at, called)| {
            let before = source.get(..at)?.strip_suffix(['t', 'T'])?;
            let whole = !before.ends_with(|last: char| last.is_alphanumeric() || last == '_');
            let (given, _) = source.get(at + called.len()..)?.split_once(')')?;
            whole.then_some(given)
        })
}

/// Every component whose tables a source under `root` in one of
/// `languages` reads, as the directory its package is in there: the texts
/// in quotes, of either kind, that such a call is given.
fn read_by(languages: &[Packages], root: &Path) -> Result<BTreeSet<String>, ReadError> {
    let mut found = BTreeSet::new();
    for language in languages {
        let directory = root.join(language.directory);
        if !directory.is_dir() {
            continue;
        }
        for file in walk::ours(&directory)? {
            if file.extension() != Some(OsStr::new(language.extension)) {
                continue;
            }
            found.extend(
                asked(&read(&file)?)
                    .flat_map(|given| given.split(['"', '\'']).skip(1).step_by(2))
                    .map(|component| format!("{}/{component}", language.directory)),
            );
        }
    }
    Ok(found)
}

/// What is wrong with the constants the twins under `root` read, one
/// sentence for each, led by the file it is about.
///
/// A twin is a package of one of `languages` that a crate of `table` is
/// named as, under `crates/`.
///
/// # Errors
///
/// When a directory of packages or a source cannot be read.
pub fn check<L>(
    table: &Table<L>,
    languages: &[Packages],
    exempt: Exempt<'_>,
    root: &Path,
) -> Result<Vec<String>, ReadError> {
    check_by(table.prefix, table.file, languages, exempt, root)
}

/// [`check`], given the table's prefix and its file, which are all of the
/// table it reads.
fn check_by(
    prefix: &str,
    file: &str,
    languages: &[Packages],
    exempt: Exempt<'_>,
    root: &Path,
) -> Result<Vec<String>, ReadError> {
    let twins = twinned(prefix, languages, root)?;
    let mut found = written(prefix, file, &twins, exempt.without, root)?;
    let reading = read_by(languages, root)?;
    for (component, packages) in &twins {
        let tables = format!("crates/{prefix}{component}/{FILE}");
        if !root.join(&tables).is_file() {
            continue;
        }
        for package in packages {
            match (
                reading.contains(package),
                exempt.repeats_none.contains(&package.as_str()),
            ) {
                (false, false) => found.push(format!(
                    "{package} has no test that reads {tables}; read the constants it repeats there, with its language's `tables`, or name `{package}` in the list of {file} where it repeats none"
                )),
                (true, true) => found.push(format!(
                    "{file} lists `{package}` as repeating no constant of its crate, and a test reads {tables} for it; take it off the list"
                )),
                (true, false) | (false, true) => {}
            }
        }
    }
    for package in exempt.repeats_none {
        if !twins.values().flatten().any(|twin| twin == package) {
            found.push(format!(
                "{file} lists `{package}` as repeating no constant of its crate, and there is no such package of a crate; take it off the list"
            ));
        }
    }
    Ok(found)
}

/// What is wrong with the files the crates of `twins` write, and with
/// `without`, the list of those that write none.
fn written(
    prefix: &str,
    file: &str,
    twins: &BTreeMap<String, Vec<String>>,
    without: &[&str],
    root: &Path,
) -> Result<Vec<String>, ReadError> {
    let mut found = Vec::new();
    for (component, packages) in twins {
        let member = format!("crates/{prefix}{component}");
        if !root.join(&member).join(FILE).is_file() && !without.contains(&component.as_str()) {
            let package = packages.first().map(String::as_str).unwrap_or_default();
            found.push(format!(
                "{member}/{FILE} is missing, and {package} is the crate's twin; write the constants the twin repeats into it from a unit test of the crate, with `lunarlight_testkit::tables::Tables`, for a test of the twin to read, or name `{component}` in the list of {file} where the crate declares no public constant"
            ));
        }
    }
    for component in without {
        let member = format!("crates/{prefix}{component}");
        if !twins.contains_key(*component) {
            found.push(format!(
                "{file} lists `{component}` as a twin with no constants, and {member} has no package in another language; take it off the list"
            ));
        } else if root.join(&member).join(FILE).is_file() {
            found.push(format!(
                "{file} lists `{component}` as having no constants, and {member}/{FILE} holds them; take it off the list"
            ));
        } else if let Some((source, name)) = declared(root, &root.join(&member).join("src"))? {
            found.push(format!(
                "{source} declares `{name}`, a public constant, and {file} lists `{component}` as having none; write the crate's constants into {member}/{FILE} and take it off the list"
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
