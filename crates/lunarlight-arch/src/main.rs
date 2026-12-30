//! Tooling, outside the layers: prints the crate lists the build steps need,
//! from the one table that places every crate.
//!
//! `just wasm` and the CI job build every core crate for wasm32, and the
//! vectors step reads which crates are engines. Both ask here, so a crate
//! that moves in the table moves in every step that reads it. `js` is
//! answered from the manifests too: it names the core crates that declare a
//! `js` feature, which the wasm32 step builds a second time with it on. It
//! reads the workspace in the directory it is started in.
//!
//! `readme <crate directory>` prints the README that the crate doc of the
//! crate in that directory gives, which is what the rules hold its
//! `README.md` to. `vector-schema <component>` prints the JSON Schema of a
//! component's vectors that its row in `vectors/README.md` gives, which is
//! what the rules hold `schemas/vectors/<component>.schema.json` to.
//!
//! `affected` reads the paths a change touched, one to a line, and prints
//! what they reach (`lunarlight_arch::affected`), which CI's jobs follow.
//!
//! `hosts` prints each of Moth's host crates and the target it runs on, a
//! pair to a line, which the CI job of the hosts builds each for.
//!
//! `standalone` prints the name of each workspace of its own under
//! `standalone/`, one to a line, which CI runs a job of the same gates for
//! each of, and `just standalone` runs them over.
//!
//! `clippy --write` writes every crate's own `clippy.toml` again from the
//! workspace's and the crate's row (`lunarlight_arch::clippy`), keeping the
//! comment at its top, and prints each file it wrote, or that it wrote none.
//! `clippy` alone writes nothing and fails naming each file that `--write`
//! would write, which is what the rules hold every file to.
//!
//! `umbrella --write` writes the features, the dependencies and the
//! re-exports of the umbrella crate again from the table and the
//! components' manifests (`lunarlight_arch::umbrella::written`), below the
//! line each file keeps what is its own above, and prints each file it
//! wrote, or that it wrote none. `umbrella` alone writes nothing and fails
//! naming each file that `--write` would write, which is what the rules
//! hold both files to.
//!
//! `versions` prints every place a version is written by hand
//! (`lunarlight_arch::versions`), its file, line and version apart by a
//! tab, which the release writes the next version into.

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use lunarlight_arch::umbrella::written;
use lunarlight_arch::{Workspace, affected, clippy, kinds, readmes, table, versions};

/// The README of the crate in `directory`, as its crate doc gives it, or
/// why it cannot be written.
fn readme(directory: &str) -> Result<String, String> {
    let directory = directory.trim_end_matches('/');
    let read = |file: &str| {
        let path = Path::new(directory).join(file);
        std::fs::read_to_string(&path)
            .map_err(|error| format!("{} could not be read: {error}", path.display()))
    };
    let manifest = read("Cargo.toml")?;
    let name = manifest
        .lines()
        .find_map(|line| line.strip_prefix("name = \"")?.split('"').next())
        .ok_or_else(|| format!("{directory}/Cargo.toml names no package"))?;
    let depth = Path::new(directory).components().count();
    let framework = table::TABLE.in_framework(name);
    Ok(readmes::from_doc(
        name,
        &read("src/lib.rs")?,
        depth,
        framework,
    ))
}

/// The schema of `component`'s vectors, as its row in the README gives it,
/// or why it cannot be written.
fn vector_schema(component: &str) -> Result<String, String> {
    let readme = std::fs::read_to_string(kinds::README)
        .map_err(|error| format!("{} could not be read: {error}", kinds::README))?;
    kinds::rows(&readme)
        .iter()
        .find(|row| row.component == component)
        .map(kinds::schema)
        .ok_or_else(|| format!("{} has no row for `{component}`", kinds::README))
}

/// Every place a version is written by hand in the directory the binary is
/// started in, its file, line and version to a line, or why they cannot be
/// read.
fn stated() -> Result<String, String> {
    let stated = versions::stated(Path::new(".")).map_err(|error| error.to_string())?;
    let mut listed = String::new();
    for place in stated {
        let line = place.line.to_string();
        for part in [place.file.as_str(), "\t", &line, "\t", &place.version, "\n"] {
            listed.push_str(part);
        }
    }
    Ok(listed)
}

/// Every crate's own `clippy.toml` in the workspace the binary is started
/// in, and every workspace beside it, written again where `write` is asked:
/// each file written, a file to a line, or that none was. Asked without
/// `write`, nothing is written or said, and a file that would be written is
/// named as the reason it fails.
fn configs(write: bool) -> Result<String, String> {
    let workspace =
        Workspace::read_every(Path::new("."), &table::TABLE).map_err(|error| error.to_string())?;
    let answer = if write {
        clippy::write(&table::TABLE, &workspace).map(|wrote| clippy::said(&wrote))
    } else {
        clippy::check(&table::TABLE, &workspace).map(|()| String::new())
    };
    answer.map_err(|error| error.to_string())
}

/// The manifest and the library of each whole carrier of the workspace the
/// binary is started in, written again where `write` is asked: each file
/// written, a file to a line, or that none was. Asked without `write`,
/// nothing is written or said, and a file that would be written is named
/// as the reason it fails.
fn umbrellas(write: bool) -> Result<String, String> {
    let workspace =
        Workspace::read_every(Path::new("."), &table::TABLE).map_err(|error| error.to_string())?;
    let (table, carriers) = (&table::TABLE, &table::CARRIERS);
    let answer = if write {
        written::write(table, &workspace, carriers).map(|wrote| written::said(&wrote))
    } else {
        written::check(table, &workspace, carriers).map(|()| String::new())
    };
    answer.map_err(|error| error.to_string())
}

/// Each of Moth's hosts and the target it runs on, a pair to a line.
fn hosts() -> String {
    table::TARGETS
        .iter()
        .flat_map(|(name, target)| [name, " ", target, "\n"])
        .collect()
}

/// What the paths on the standard input reach, in the workspace the binary
/// is started in, or why it cannot be told.
fn reach() -> Result<String, String> {
    let paths = std::io::read_to_string(std::io::stdin())
        .map_err(|error| format!("the paths could not be read: {error}"))?;
    let root = Path::new(".");
    let workspace = Workspace::read(root).map_err(|error| error.to_string())?;
    let graph = affected::graph(root, &workspace).map_err(|error| error.to_string())?;
    let paths: Vec<&str> = paths.lines().filter(|line| !line.is_empty()).collect();
    Ok(affected::reached(&paths, &graph).lines())
}

fn main() -> ExitCode {
    let asked = match (
        std::env::args().nth(1).as_deref(),
        std::env::args().nth(2).as_deref(),
    ) {
        (Some("readme"), Some(directory)) => Some(readme(directory)),
        (Some("vector-schema"), Some(component)) => Some(vector_schema(component)),
        (Some("clippy"), None) => Some(configs(false)),
        (Some("clippy"), Some("--write")) => Some(configs(true)),
        (Some("umbrella"), None) => Some(umbrellas(false)),
        (Some("umbrella"), Some("--write")) => Some(umbrellas(true)),
        (Some("affected"), None) => Some(reach()),
        (Some("hosts"), None) => Some(Ok(hosts())),
        (Some("versions"), None) => Some(stated()),
        _ => None,
    };
    if let Some(asked) = asked {
        return match asked {
            Ok(text) => {
                let written = std::io::stdout().lock().write_all(text.as_bytes());
                ExitCode::from(u8::from(written.is_err()))
            }
            Err(error) => {
                // Nothing is left to do when the reason cannot be written.
                let _ = writeln!(std::io::stderr(), "lunarlight-arch: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let workspace;
    let names: Vec<&str> = match std::env::args().nth(1).as_deref() {
        Some("core") => table::core_crates().collect(),
        Some("engines") => table::engines().collect(),
        Some("standalone") => table::standalone().collect(),
        Some("js") => match Workspace::read(Path::new(".")) {
            Ok(read) => {
                workspace = read;
                workspace.core_with_feature(&table::TABLE, "js")
            }
            Err(error) => {
                // Nothing is left to do when the reason cannot be written.
                let _ = writeln!(std::io::stderr(), "lunarlight-arch: {error}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            let usage = "usage: lunarlight-arch <core|engines|js|hosts|standalone|affected|versions|clippy [--write]|umbrella [--write]|readme <crate directory>|vector-schema <component>>\n";
            // Nothing is left to do when the usage itself cannot be written.
            let _ = std::io::stderr().write_all(usage.as_bytes());
            return ExitCode::from(2);
        }
    };
    let mut out = std::io::stdout().lock();
    let written = names.iter().try_for_each(|name| writeln!(out, "{name}"));
    // A list that was cut short is no list: the step that asked fails.
    ExitCode::from(u8::from(written.is_err()))
}
