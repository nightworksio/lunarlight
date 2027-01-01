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

use std::collections::BTreeMap;
use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};

use crate::layout::Table;
use crate::source::{collect, read};
use crate::spec::Language;
use crate::workspace::{ReadError, entries};

/// The file a crate's constants are written into, at its root, as
/// testkit's `tables` writes it.
pub const FILE: &str = "tables.json";

/// The constant that holds a crate's messages, which is no constant a twin
/// repeats: a twin's messages are written from the same catalog by the
/// generator, and held to it there.
const CATALOG: &str = "MESSAGES";

/// Every identifier of a source in the order it is written, wherever it is
/// nested, onto `into`.
fn identifiers(stream: TokenStream, into: &mut Vec<String>) {
    for tree in stream {
        match tree {
            TokenTree::Group(inner) => identifiers(inner.stream(), into),
            TokenTree::Ident(name) => into.push(name.to_string()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
}

/// The name of the first public constant `source` declares: a `pub const`
/// of a module or of a type, named in capitals. One a crate keeps to
/// itself, `const` or `pub(crate) const`, is none, and neither is a
/// `pub const fn` or `MESSAGES`, a catalog. `None` too when the text is not Rust.
#[must_use]
pub fn constant(source: &str) -> Option<String> {
    let mut names = Vec::new();
    identifiers(source.parse().ok()?, &mut names);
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

/// `path` as it is written from `root`, with `/` between its parts, for a
/// sentence.
fn written_from(root: &Path, path: &Path) -> String {
    let below = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<_> = below
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

/// The first public constant a crate declares under `sources`, as the file
/// it is in and its name.
fn declared(root: &Path, sources: &Path) -> Result<Option<(String, String)>, ReadError> {
    let mut files = Vec::new();
    collect(sources, &mut files)?;
    for file in files {
        if let Some(name) = constant(&read(&file)?) {
            return Ok(Some((written_from(root, &file), name)));
        }
    }
    Ok(None)
}

/// Every component that has a twin: a crate under `root/crates` whose name
/// is `prefix` and the name of a package of one of `languages`, each with
/// the first such package, as it is written from the root. A language
/// whose directory is not there has no package.
fn twinned(
    prefix: &str,
    languages: &[Language],
    root: &Path,
) -> Result<BTreeMap<String, String>, ReadError> {
    let mut found = BTreeMap::new();
    for language in languages {
        let directory = root.join(language.directory);
        if !directory.is_dir() {
            continue;
        }
        for package in entries(&directory)? {
            let name = package
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let member = root.join("crates").join(format!("{prefix}{name}"));
            if package.join(language.manifest).is_file() && member.is_dir() {
                let twin = format!("{}/{name}", language.directory);
                found.entry(name).or_insert(twin);
            }
        }
    }
    Ok(found)
}

/// What is wrong with the constants the twins under `root` read, one
/// sentence for each, led by the file it is about.
///
/// A twin is a package of one of `languages` that a crate of `table` is
/// named as, under `crates/`. `without` names the components whose crate
/// declares no public constant, each without the table's prefix.
///
/// # Errors
///
/// When a directory of packages or a source cannot be read.
pub fn check<L>(
    table: &Table<L>,
    languages: &[Language],
    without: &[&str],
    root: &Path,
) -> Result<Vec<String>, ReadError> {
    check_by(table.prefix, table.file, languages, without, root)
}

/// [`check`], given the table's prefix and the file its lists are written
/// in, which are all of the table it reads.
fn check_by(
    prefix: &str,
    file: &str,
    languages: &[Language],
    without: &[&str],
    root: &Path,
) -> Result<Vec<String>, ReadError> {
    let twins = twinned(prefix, languages, root)?;
    let mut found = Vec::new();
    for (component, package) in &twins {
        let member = format!("crates/{prefix}{component}");
        if !root.join(&member).join(FILE).is_file() && !without.contains(&component.as_str()) {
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
