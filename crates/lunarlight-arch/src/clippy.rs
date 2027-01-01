//! The `clippy.toml` of a crate's own, written from the workspace's.
//!
//! Clippy reads the nearest `clippy.toml` and no other, so a crate that
//! lifts a ban carries a file of its own, and that file repeats every other
//! ban and every setting of the workspace's, or they are not in force there.
//! A copy kept by hand misses the next ban or name the workspace's file
//! gains, so each is written from two things: the workspace's file, and
//! what the crate's row says of its bans ([`Bans`]).
//!
//! What a file keeps of its own is the comment at its top, which says why
//! the crate lifts what it lifts. [`WRITTEN`] ends that comment, and
//! [`written`] is the whole of what follows it. `lunarlight-arch clippy
//! --write` writes every file again ([`write()`]), `lunarlight-arch clippy`
//! names each that is not what it would write ([`check`]), and
//! [`crate::manifests`] holds every file to [`written`] as a rule.

use std::fmt;
use std::path::PathBuf;

use crate::layout::{Bans, Facts, Table};
use crate::manifests::banned;
use crate::source::read;
use crate::workspace::{ReadError, Workspace};

/// The line that ends a file's own comment: what follows it is written.
pub const WRITTEN: &str = "# What follows is written by `lunarlight-arch clippy --write` from the workspace's clippy.toml and this crate's row.";

/// The comment at the top of a crate's own file: its lines up to the first
/// that is no comment, or up to [`WRITTEN`]. It says why the crate lifts the
/// bans it lifts, which neither the workspace's file nor the row can.
#[must_use]
pub fn reason(own: &str) -> String {
    own.lines()
        .take_while(|line| line.starts_with('#') && *line != WRITTEN)
        .flat_map(|line| [line, "\n"])
        .collect()
}

/// The file of a crate whose row says `bans`, with `reason` at its top,
/// given `workspace`, the workspace's file. A crate under every ban carries
/// no file of its own, so there is none to write for it.
///
/// Every setting of the workspace's file is kept as it is written, with
/// the comments above it. Every ban is kept but those the row lifts, and
/// none is where the row lifts them all. The comment above a list of bans
/// says why the workspace holds them, and `reason` says it for the crate,
/// so that comment is left out.
#[must_use]
pub fn written(workspace: &str, reason: &str, bans: Bans) -> Option<String> {
    let (every, lifted): (bool, &[&str]) = match bans {
        Bans::Workspace => return None,
        Bans::Lifts(lifted) => (false, lifted),
        Bans::Own => (true, &[]),
    };
    let mut made = format!("{reason}{WRITTEN}\n");
    let mut keep = |line: &str| {
        made.push_str(line);
        made.push('\n');
    };
    // The blank lines and comments read since the last setting, which go
    // with the line that follows them.
    let mut above: Vec<&str> = Vec::new();
    // Whether the lines read are the items of a list of bans.
    let mut within = false;
    for line in workspace.lines() {
        if within {
            within = !line.starts_with(']');
            let lifts = banned(line).iter().any(|path| lifted.contains(path));
            if !every && !lifts {
                keep(line);
            }
        } else if line.trim().is_empty() || line.starts_with('#') {
            above.push(line);
        } else {
            let lists = line.starts_with("disallowed-");
            for held in above.drain(..) {
                if !lists || (!every && held.trim().is_empty()) {
                    keep(held);
                }
            }
            within = lists && line.trim_end().ends_with('[');
            if !lists || !every {
                keep(line);
            }
        }
    }
    above.into_iter().for_each(keep);
    Some(made)
}

/// How a crate's own file `own` differs from what [`written`] makes of it,
/// one sentence for each difference. `table` is the file the crate's row is
/// written in, which a sentence names.
#[must_use]
pub fn differences(workspace: &str, own: &str, bans: Bans, table: &str) -> Vec<String> {
    let mut found = Vec::new();
    if let Bans::Lifts(lifted) = bans {
        let kept = banned(workspace);
        found.extend(lifted.iter().filter(|path| !kept.contains(*path)).map(|path| {
            format!(
                "is allowed {path} by the table, which the workspace's clippy.toml does not ban; drop it from the row in {table}"
            )
        }));
    }
    let reason = reason(own);
    if reason.is_empty() {
        found.push(format!(
            "says not why the crate lifts the bans its row in {table} lifts; say it in a comment at its top"
        ));
    }
    if written(workspace, &reason, bans).is_some_and(|text| text != own) {
        found.push(format!(
            "is not what the workspace's clippy.toml and the crate's row in {table} write; write it again with `cargo run -p lunarlight-arch -- clippy --write`"
        ));
    }
    found
}

/// Every crate's own file in `workspace` that is not what [`written`] makes
/// of it, with the text it is to hold. A crate under every ban is passed
/// over: [`crate::manifests`] names its file, which is to be deleted.
///
/// # Errors
///
/// When the workspace's `clippy.toml`, or a crate's own, cannot be read.
pub fn stale<L>(
    table: &Table<L>,
    workspace: &Workspace,
) -> Result<Vec<(PathBuf, String)>, ReadError> {
    stale_by(&table.facts(), workspace)
}

/// [`stale`], over the table's facts.
fn stale_by(table: &Facts, workspace: &Workspace) -> Result<Vec<(PathBuf, String)>, ReadError> {
    let shared = read(&workspace.root.join("clippy.toml"))?;
    let mut found = Vec::new();
    for package in workspace
        .packages
        .iter()
        .filter(|package| package.own_clippy_config)
    {
        let file = package.directory.join("clippy.toml");
        let own = read(&file)?;
        if let Some(text) = written(&shared, &reason(&own), table.bans(&package.name))
            && text != own
        {
            found.push((file, text));
        }
    }
    Ok(found)
}

/// Why the files are not all as [`written`] makes them, or could not be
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
    /// These files, as written from the workspace's root, are not what
    /// [`written`] makes of them.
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
                "not what `lunarlight-arch clippy --write` writes: {}",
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

/// Whether every file is what [`written`] makes of it, which is what
/// `lunarlight-arch clippy` asks.
///
/// # Errors
///
/// [`Error::Stale`], naming each file [`stale`] names, when there is one,
/// and [`Error::Read`] when a file cannot be read.
pub fn check<L>(table: &Table<L>, workspace: &Workspace) -> Result<(), Error> {
    let files: Vec<String> = stale(table, workspace)?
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
pub fn write<L>(table: &Table<L>, workspace: &Workspace) -> Result<Vec<String>, Error> {
    let mut wrote = Vec::new();
    for (path, text) in stale(table, workspace)? {
        if let Err(source) = std::fs::write(&path, text) {
            return Err(Error::Write { path, source });
        }
        wrote.push(workspace.label(&path));
    }
    Ok(wrote)
}

/// What `lunarlight-arch clippy --write` says of the files [`write()`] wrote:
/// each, a file to a line, or that none needed it.
#[must_use]
pub fn said(wrote: &[String]) -> String {
    if wrote.is_empty() {
        return "nothing to write: every crate's own clippy.toml is as written\n".to_owned();
    }
    wrote
        .iter()
        .flat_map(|file| [file.as_str(), "\n"])
        .collect()
}

#[cfg(test)]
mod tests;
