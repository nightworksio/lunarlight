//! Layer 3, edges: the `Files` port of `lunarlight-files` over a directory
//! of the host's file system.
//!
//! [`Directory`] is rooted at a directory the caller names and trusts, and
//! reaches nothing outside it. The root is opened as it is named, links in
//! its own path included; every step below it is opened through the handle
//! of the one above it and never through a link, so a link put on the way,
//! even between one step and the next, is refused rather than followed.
//!
//! - A read opens the file without following a link at its name and without
//!   waiting on a pipe put there, takes it only where it is a plain file,
//!   and reads at most the bound it is handed, refusing a larger file
//!   rather than cutting it short. A file with more than one name is
//!   refused unless the caller lets it be read
//!   ([`Directory::refusing_hard_links`]): a hard link is a way to hand a
//!   reader a file it may read and the link's writer may not.
//! - A write makes a new file under a hidden name of its own beside the
//!   target, gives it its mode exactly, flushes it, renames it over the
//!   target and flushes the directory, so a reader sees the old file or the
//!   new one whole, a crash keeps one of them, and a link standing at the
//!   name is replaced and not written through. A write that fails takes its
//!   own file away. The hidden name is `.<name>.<process>.<count>.writing`;
//!   one left by a process that died mid-write holds a copy of what it was
//!   writing, made as the write asked, and is the caller's to clear.
//! - A removal takes the name away through its directory's handle.
//!
//! # Each platform
//!
//! - **Unix** gets all of the above, through `openat`, `mkdirat`, `renameat`
//!   and `unlinkat` with `O_NOFOLLOW`, `O_NONBLOCK` and `O_CLOEXEC`.
//! - **Windows** has no flag that refuses a link on the way, so each step
//!   there is looked at first and refused where it is a link, a junction
//!   among them: a link put on the way between the look and the open is not
//!   seen. The file a read opens is opened as the link itself where one
//!   stands at its name, and refused, so the last step has no such moment.
//!   A mode means nothing there and is not set, whose a directory is is not
//!   asked, and a file's names are not counted: the access list a file takes
//!   from its directory says who reads it. A rename replaces the target, and
//!   the directory is not flushed, which Windows has no call for.
//! - **Any other platform**, WASI among them, is read the way Windows is,
//!   with no flag for the last step either.
//!
//! # Waiting
//!
//! The work is done when a method of the port is called, on the thread that
//! calls it, and the future it answers is ready: no runtime is named here,
//! so none is asked for a thread of its own. A program on an async runtime
//! that must not hold a worker for a disk's time calls the `…_blocking`
//! methods from its runtime's thread for blocking work.

#![forbid(unsafe_code)]
// A size read from the platform is a stranger's number, and an overflow in a
// sum of it panics in a debug build and wraps in a release one. Each is
// saturating.
#![deny(clippy::arithmetic_side_effects)]

use std::future::ready;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use lunarlight_files::{Below, Files, FilesError, FilesErrorKind, Kept};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as platform;

// Built for the tests on Unix too, which hold it to what it answers on the
// platforms it serves.
#[cfg(any(not(unix), test))]
mod looked;
#[cfg(not(unix))]
use looked as platform;

/// Files below a directory of the host's file system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    root: PathBuf,
    single: bool,
}

impl Directory {
    /// The files below `root`, which is reached as it is named. A file with
    /// more than one name is refused, as [`Directory::refusing_hard_links`]
    /// says why.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            single: true,
        }
    }

    /// The same, refusing to read a file with more than one name, as one
    /// that is a hard link to another, where `refused` says so, which it
    /// does unless the caller says otherwise. Where somebody else can write
    /// in the directory, they can link a file there that the reader may read
    /// and they may not, and the read hands it to them. A caller that alone
    /// writes the directory, or that keeps files linked on purpose, passes
    /// `false`. A platform that does not count a file's names reads it.
    #[must_use]
    pub fn refusing_hard_links(self, refused: bool) -> Self {
        Self {
            single: refused,
            ..self
        }
    }

    /// The directory the files are below.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What [`Files::read`] answers, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Files::read`] says.
    pub fn read_blocking(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        platform::read(self, path, most, &|| ())
    }

    /// What [`Files::write`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Files::write`] says.
    pub fn write_blocking(
        &self,
        path: &Below,
        contents: &[u8],
        kept: Kept,
    ) -> Result<(), FilesError> {
        platform::write(self, path, contents, kept, &|| ())
    }

    /// What [`Files::remove`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Files::remove`] says.
    pub fn remove_blocking(&self, path: &Below) -> Result<bool, FilesError> {
        platform::remove(self, path, &|| ())
    }
}

impl Files for Directory {
    fn read(
        &self,
        path: &Below,
        most: u64,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send {
        ready(self.read_blocking(path, most))
    }

    fn write(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<(), FilesError>> + Send {
        ready(self.write_blocking(path, &contents, kept))
    }

    fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(self.remove_blocking(path))
    }
}

/// Tells the files one process writes apart, so two writes of one file at
/// once never share a hidden name.
static WRITES: AtomicU64 = AtomicU64::new(0);

/// How many hidden names a write tries before it gives up: another is taken
/// only where something already stands at one.
const ATTEMPTS: u32 = 16;

/// A hidden name for a file written beside `name`, unused by any other write
/// of this process: it starts with `.`, so a listing that passes over hidden
/// names passes over it, and it lies in the same directory, so the rename
/// stays on one file system.
fn staging(name: &str) -> String {
    let write = WRITES.fetch_add(1, Ordering::Relaxed);
    format!(".{name}.{}.{write}.writing", std::process::id())
}

/// `path` was refused for `reason`, the platform saying `detail`.
fn failed(reason: FilesErrorKind, path: &Below, detail: impl std::fmt::Display) -> FilesError {
    FilesError::new(reason, path, detail)
}

/// The directory a read or a removal reached, or nothing where a step on
/// the way is not there, which is no file there either: each platform's
/// walk refuses a missing step as absent, and a read or a removal answers
/// it as nothing to read or remove.
fn found<T>(walked: Result<T, FilesError>) -> Result<Option<T>, FilesError> {
    match walked {
        Ok(here) => Ok(Some(here)),
        Err(error) if error.reason() == FilesErrorKind::Absent => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether `length` bytes are more than a read of at most `most` takes.
fn larger(length: usize, most: u64) -> bool {
    u64::try_from(length).map_or(true, |length| length > most)
}

#[cfg(test)]
mod tests;
