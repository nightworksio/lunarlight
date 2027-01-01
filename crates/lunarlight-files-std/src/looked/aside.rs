//! What is made aside until all of it is there, where there is no handle to
//! reach a directory by: each name is looked at, as every step is there.
//!
//! No directory is flushed, as [`looked`](super) says, and neither an owner nor
//! a mode is given.

use std::fs::{File, FileTimes};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place};

use super::more::{self, Placed, What, placed};
use super::{Calls, SYSTEM, io, stepped, walked};
use crate::aside::{Misplaced, Plan, joined};
use crate::{Directory, found, unready};

/// The directory `path`, made where it is not there.
pub(crate) fn make_directory(
    directory: &Directory,
    path: &Below,
    kept: Kept,
) -> Result<bool, FilesError> {
    more::make_directory(directory, path, kept, &|| ())
}

/// The file `path`, made new and held open; nothing where its name is taken.
pub(crate) fn create_open(
    directory: &Directory,
    path: &Below,
    kept: Kept,
) -> Result<Option<File>, FilesError> {
    more::create_open(directory, path, kept, &|| ())
}

/// Takes the file `path` away.
pub(crate) fn remove(directory: &Directory, path: &Below) -> Result<bool, FilesError> {
    super::remove(directory, path, &|| ())
}

/// Takes away the directory `path` with all it holds, following no link, and
/// answers whether one was there.
pub(crate) fn take_tree(directory: &Directory, path: &Below) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None, &SYSTEM))? else {
        return Ok(false);
    };
    match std::fs::remove_dir_all(here.join(path.name())) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(unready(path, error)),
    }
}

/// When the newest of the directory `path` and all it holds was last changed;
/// nothing where it is not there.
pub(crate) fn newest(
    directory: &Directory,
    path: &Below,
) -> Result<Option<SystemTime>, FilesError> {
    let Some(here) = found(walked(directory, path, None, &SYSTEM))? else {
        return Ok(None);
    };
    match changed(&here.join(path.name())) {
        Ok(newest) => Ok(Some(newest)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unready(path, error)),
    }
}

/// [`newest`], of what stands at `at`.
fn changed(at: &Path) -> std::io::Result<SystemTime> {
    let looked = std::fs::symlink_metadata(at)?;
    let mut newest = looked.modified()?;
    if looked.is_dir() {
        for name in names(at)? {
            match changed(&at.join(name)) {
                Ok(inner) => newest = newest.max(inner),
                // Taken away since its name was read.
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(newest)
}

/// The names the directory `at` holds, in order. Each is text: none that is
/// not is made aside here.
fn names(at: &Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(at)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// Puts all that the hidden directory `aside` holds into `into`, which is
/// there, as `plan` says, and takes `aside` away, as the way of Unix does. No
/// directory is flushed, so it never says that one was not.
///
/// # Errors
///
/// What was refused, and of which name.
pub(crate) fn put(
    directory: &Directory,
    aside: &Below,
    into: Place<'_>,
    plan: &Plan,
) -> Result<Option<String>, Misplaced> {
    put_through(directory, aside, into, plan, &SYSTEM).map(|()| None)
}

/// [`put`], through `calls`.
fn put_through(
    directory: &Directory,
    aside: &Below,
    into: Place<'_>,
    plan: &Plan,
    calls: &Calls<'_>,
) -> Result<(), Misplaced> {
    let from = stepped(directory, aside.into(), aside.segments(), None, calls)?;
    let to = stepped(directory, into, into.segments(), None, calls)?;
    let merge = Merge { plan, calls };
    merge.settled(&from, &[])?;
    merge.checked(&from, &to)?;
    let mut moved = Vec::new();
    if let Err(misplaced) = merge.merged(&from, &to, &mut moved) {
        merge.undone(&moved);
        return Err(misplaced);
    }
    // All of it is in its place: what is left aside is for a sweep.
    let _ = take_tree(directory, aside);
    Ok(())
}

/// What was moved: where it stood, where it stands, and what it is.
type Moved = (PathBuf, PathBuf, What);

/// One putting in place.
struct Merge<'a> {
    plan: &'a Plan,
    calls: &'a Calls<'a>,
}

/// What the platform refused, of no name yet.
fn broke(error: &Error) -> Misplaced {
    io(Place::Root, error).into()
}

/// The refusal of a directory whose name a file or a link has.
fn no_directory() -> Misplaced {
    Misplaced::refused(
        FilesErrorKind::Escaped,
        "a file or a link stands at its name",
    )
}

/// `FILE_WRITE_ATTRIBUTES`, the one right that setting a time asks for.
#[cfg(windows)]
const WRITE_ATTRIBUTES: u32 = 0x0100;

/// `FILE_FLAG_BACKUP_SEMANTICS`, by which alone Windows opens a directory.
#[cfg(windows)]
const BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// The directory `at`, opened so that its time can be set.
#[cfg(windows)]
fn held(at: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .access_mode(WRITE_ATTRIBUTES)
        .custom_flags(BACKUP_SEMANTICS | super::OPEN_REPARSE_POINT)
        .open(at)
}

/// The directory `at`, opened so that its time can be set.
#[cfg(not(windows))]
fn held(at: &Path) -> std::io::Result<File> {
    File::open(at)
}

/// Whether `error` says that something stands at a name.
fn is_taken(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty
    )
}

/// Gives `what` stands at `from` the name `to` and that name alone, where
/// nothing stands there.
fn moved_to(from: &Path, to: &Path, what: What, calls: &Calls<'_>) -> std::io::Result<()> {
    if placed(from, to, what, calls)? == Placed::Both
        && let Err(error) = std::fs::remove_file(from)
    {
        let _ = std::fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

impl Merge<'_> {
    /// Gives each directory in `here`, whose path is `path`, the time it is to
    /// have, the innermost first, and then `here` its own.
    fn settled(&self, here: &Path, path: &[u8]) -> Result<(), Misplaced> {
        for name in names(here).map_err(|error| broke(&error))? {
            let at = here.join(&name);
            if at.is_dir() {
                self.settled(&at, &joined(path, name.as_bytes()))
                    .map_err(|misplaced| misplaced.under(name))?;
            }
        }
        let restored = self.plan.directories.get(path);
        if let Some(modified) = restored.and_then(|restored| restored.modified) {
            let times = FileTimes::new().set_modified(modified);
            held(here)
                .and_then(|held| held.set_times(times))
                .map_err(|error| broke(&error))?;
        }
        Ok(())
    }

    /// Holds that nothing stands in the way of what `from` holds in `to`.
    fn checked(&self, from: &Path, to: &Path) -> Result<(), Misplaced> {
        for name in names(from).map_err(|error| broke(&error))? {
            let (old, new) = (from.join(&name), to.join(&name));
            let standing = match (self.calls.look)(&new) {
                Ok(standing) => standing,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => return Err(broke(&error).under(name)),
            };
            let way = match (old.is_dir(), standing.is_dir()) {
                (true, true) => self.checked(&old, &new),
                (true, false) => Err(no_directory()),
                (false, _) if !self.plan.replaces => Err(Misplaced::taken()),
                (false, true) => Err(broke(&ErrorKind::IsADirectory.into())),
                (false, false) => Ok(()),
            };
            way.map_err(|misplaced| misplaced.under(name))?;
        }
        Ok(())
    }

    /// Moves all that `from` holds into `to`, and notes in `moved` what was
    /// moved whole.
    fn merged(&self, from: &Path, to: &Path, moved: &mut Vec<Moved>) -> Result<(), Misplaced> {
        for name in names(from).map_err(|error| broke(&error))? {
            self.merged_one(&from.join(&name), &to.join(&name), moved)
                .map_err(|misplaced| misplaced.under(name))?;
        }
        Ok(())
    }

    /// [`merged`](Self::merged), of what stands at `old` alone.
    fn merged_one(&self, old: &Path, new: &Path, moved: &mut Vec<Moved>) -> Result<(), Misplaced> {
        let what = if old.is_dir() {
            What::Directory
        } else {
            What::File
        };
        match moved_to(old, new, what, self.calls) {
            Ok(()) => {
                moved.push((old.to_path_buf(), new.to_path_buf(), what));
                Ok(())
            }
            Err(error) if !is_taken(&error) => Err(broke(&error)),
            Err(_) if what == What::Directory => match (self.calls.look)(new) {
                Ok(standing) if standing.is_dir() => self.merged(old, new, moved),
                _ => Err(no_directory()),
            },
            Err(_) if self.plan.replaces => {
                (self.calls.rename)(old, new).map_err(|error| broke(&error))
            }
            Err(_) => Err(Misplaced::taken()),
        }
    }

    /// Moves back what was `moved`, the last first. What cannot be moved back
    /// stays.
    fn undone(&self, moved: &[Moved]) {
        for (old, new, what) in moved.iter().rev() {
            let _ = moved_to(new, old, *what, self.calls);
        }
    }
}

#[cfg(test)]
mod tests;
