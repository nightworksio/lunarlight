//! What is made and looked at below a directory where there is no flag
//! that refuses a link on the way: a file made only where none is, a
//! directory, whether something stands at a path, when it was last changed,
//! and the names a directory holds.
//!
//! The standard library has no rename that refuses to replace, so the new
//! name is asked for by a call that does refuse, and [`placed`] says which.

use std::fs::{File, FileType, Metadata};
use std::io::ErrorKind;
use std::path::Path;
use std::time::SystemTime;

use lunarlight_files::{Below, Entry, EntryKind, FilesError, FilesErrorKind, Kept, Place};

use super::{Calls, SYSTEM, created, io, stepped, synced, walked};
use crate::{Directory, NoText, below_itself, failed, found, nameless, no_text, unready};

/// `contents` put at `path` below `directory` only where nothing stands
/// there, as `Files::create` says, with `meanwhile` run between reaching
/// its directory and making the new file.
pub(crate) fn create(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    created_new(directory, path, contents, kept, meanwhile, &SYSTEM)
}

/// [`create`], through `calls`.
fn created_new(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let here = walked(directory, path, Some(kept), calls)?;
    meanwhile();
    // The file is whole under its hidden name before it has the name asked
    // for, so a reader never sees part of it.
    let (staged, file) = created(directory, &here, path, calls)?;
    let standing = synced(file, contents)
        .map_err(|error| unready(path, error))
        .and_then(|()| {
            let new = here.join(path.name());
            let what = if kept.is_named_whole() {
                What::Whole
            } else {
                What::File
            };
            match placed(&staged, &new, what, calls) {
                Err(error) if error.kind() == ErrorKind::Unsupported && kept.is_named_whole() => {
                    Err(nameless(path))
                }
                named => taken(path, named),
            }
        });
    // The hidden name is taken away whatever was answered: the file keeps
    // the name it was given, or was not wanted.
    let _ = std::fs::remove_file(&staged);
    Ok(standing?.is_some())
}

/// What a step that refuses to replace answered, or nothing where the name
/// is taken, with nothing changed; its refusal, said of `path`, where it
/// answered anything else.
fn taken<T>(path: &Below, answer: std::io::Result<T>) -> Result<Option<T>, FilesError> {
    match answer {
        Ok(made) => Ok(Some(made)),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(unready(path, error)),
    }
}

/// How what was given a name stands at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placed {
    /// Its old name is gone.
    Moved,
    /// It has its old name as well, which is the caller's to take away.
    Both,
}

/// What is given a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    Directory,
    File,
    /// A file whose name nothing empty may take first.
    Whole,
}

/// Gives `what` stands at `from` the name `to`, where nothing stands there.
///
/// A file is given it by a hard link, which refuses a name that is taken:
/// it is at both names until the old one is taken away. A file system that
/// has no links, and every one for a directory, is asked in two steps. The
/// name is taken first, by an empty file or directory made only where
/// nothing stands, and the rename goes over that.
///
/// # Errors
///
/// [`ErrorKind::AlreadyExists`], or [`ErrorKind::DirectoryNotEmpty`], where
/// something stands at `to`, which is left as it is, and what the system
/// refused otherwise, with nothing at `to`.
pub(super) fn placed(
    from: &Path,
    to: &Path,
    what: What,
    calls: &Calls<'_>,
) -> std::io::Result<Placed> {
    if what == What::Directory {
        // Windows refuses a directory made at any name that is taken. One
        // that is renamed goes over an empty directory alone.
        (calls.make)(to)?;
        return over_empty(from, to, |at| std::fs::remove_dir(at), calls);
    }
    match (calls.link)(from, to) {
        Ok(()) => return Ok(Placed::Both),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Err(error),
        Err(error) if what == What::Whole => {
            // Windows says that it has no links in an error of no kind of its
            // own, so what has one is told as itself.
            let own = matches!(
                error.kind(),
                ErrorKind::NotFound | ErrorKind::StorageFull | ErrorKind::WouldBlock
            );
            return Err(if own {
                error
            } else {
                ErrorKind::Unsupported.into()
            });
        }
        // A file system without links says so in many ways, and whatever
        // else it refused the link for, the next step is refused for too.
        Err(_) => {}
    }
    match (calls.create)(to) {
        // Closed before the rename: Windows replaces no file that is open.
        Ok(file) => drop(file),
        // Windows refuses a file made at the name of a directory as denied
        // and not as taken, so a refusal is asked of what stands there.
        Err(_) if (calls.look)(to).is_ok() => return Err(ErrorKind::AlreadyExists.into()),
        Err(error) => return Err(error),
    }
    if !is_hollow(to) {
        // Somebody wrote there since: it is theirs.
        return Err(ErrorKind::AlreadyExists.into());
    }
    let hollow = |at: &Path| {
        if is_hollow(at) {
            std::fs::remove_file(at)
        } else {
            Ok(())
        }
    };
    over_empty(from, to, hollow, calls)
}

/// Moves `from` over the empty file or directory that took the name `to`,
/// which `take_away` takes away where that is refused.
fn over_empty(
    from: &Path,
    to: &Path,
    take_away: impl Fn(&Path) -> std::io::Result<()>,
    calls: &Calls<'_>,
) -> std::io::Result<Placed> {
    let moved = (calls.rename)(from, to);
    if moved.is_err() {
        // The refusal of the move is the one to report.
        let _ = take_away(to);
    }
    moved.map(|()| Placed::Moved)
}

/// Whether an empty plain file stands at `at`.
fn is_hollow(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|standing| standing.is_file() && standing.len() == 0)
}

/// The file at `path` below `directory`, made new and empty and held open
/// to be written, as `Directory::create_open` says; nothing where something
/// stands at its name. A mode means nothing here and is not set.
pub(crate) fn create_open(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<Option<File>, FilesError> {
    opened_new(directory, path, kept, meanwhile, &SYSTEM)
}

/// [`create_open`], through `calls`.
fn opened_new(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Option<File>, FilesError> {
    let here = walked(directory, path, Some(kept), calls)?;
    meanwhile();
    let at = here.join(path.name());
    match (calls.create)(&at) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(None),
        // Windows refuses a file made at the name of a directory as denied
        // and not as taken, so a refusal is asked of what stands there.
        Err(_) if (calls.look)(&at).is_ok() => Ok(None),
        Err(error) => Err(unready(path, error)),
    }
}

/// Moves what stands at `from` below `directory` to `to`, only where
/// nothing stands there, as `Files::rename` says, with `meanwhile` run
/// between looking at what is moved and moving it.
pub(crate) fn rename(
    directory: &Directory,
    from: &Below,
    to: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    renamed(directory, from, to, kept, meanwhile, &SYSTEM)
}

/// [`rename`], through `calls`.
fn renamed(
    directory: &Directory,
    from: &Below,
    to: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    if below_itself(from, to) {
        return Err(failed(
            FilesErrorKind::Refused,
            from,
            "a directory is not moved into itself",
        ));
    }
    let old = walked(directory, from, None, calls)?.join(from.name());
    let looked = (calls.look)(&old).map_err(|error| io(from.into(), &error))?;
    if !looked.is_file() && !looked.is_dir() {
        return Err(failed(
            FilesErrorKind::Escaped,
            from,
            "a link, or something that is neither a plain file nor a directory, stands at its name",
        ));
    }
    let new = walked(directory, to, Some(kept), calls)?.join(to.name());
    meanwhile();
    let what = if looked.is_dir() {
        What::Directory
    } else {
        What::File
    };
    let Some(how) = taken(from, placed(&old, &new, what, calls))? else {
        return Ok(false);
    };
    if how == Placed::Both
        && let Err(error) = std::fs::remove_file(&old)
    {
        // Another program has it open and lets nobody take its name away:
        // it stays where it was, and there alone.
        let _ = std::fs::remove_file(&new);
        return Err(unready(from, error));
    }
    Ok(true)
}

/// The directory `path` below `directory`, made where it is not there, as
/// `Files::make_directory` says, with `meanwhile` run between reaching the
/// directory it is in and looking at its name.
pub(crate) fn make_directory(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    made(directory, path, kept, meanwhile, &SYSTEM)
}

/// [`make_directory`], through `calls`.
fn made(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let here = walked(directory, path, Some(kept), calls)?;
    meanwhile();
    let at = here.join(path.name());
    match (calls.look)(&at) {
        Ok(looked) if looked.is_dir() => Ok(false),
        Ok(_) => Err(failed(
            FilesErrorKind::Escaped,
            path,
            "a file or a link stands at its name",
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => match (calls.make)(&at) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(failed(
                FilesErrorKind::Escaped,
                path,
                "something was put at its name as it was made",
            )),
            Err(error) => Err(io(path.into(), &error)),
        },
        Err(error) => Err(io(path.into(), &error)),
    }
}

/// Whether a plain file or a directory stands at `path` below `directory`,
/// as `Files::exists` says.
pub(crate) fn exists(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    Ok(seen(directory, path, meanwhile, &SYSTEM)?.is_some())
}

/// When what stands at `path` below `directory` was last changed, as
/// `Files::modified` says.
pub(crate) fn modified(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<SystemTime>, FilesError> {
    let Some(looked) = seen(directory, path, meanwhile, &SYSTEM)? else {
        return Ok(None);
    };
    told(path, looked.modified()).map(Some)
}

/// The time the platform told, or the refusal of `path` where it tells
/// none.
fn told(path: &Below, time: std::io::Result<SystemTime>) -> Result<SystemTime, FilesError> {
    time.map_err(|error| {
        failed(
            FilesErrorKind::Unsupported,
            path,
            format_args!("the platform tells no time a file was changed: {error}"),
        )
    })
}

/// What stands at `path`, a plain file or a directory, looked at as itself
/// where it is a link, and refused then; nothing where nothing stands
/// there or a directory on the way is missing.
fn seen(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Option<Metadata>, FilesError> {
    let Some(here) = found(walked(directory, path, None, calls))? else {
        return Ok(None);
    };
    meanwhile();
    match (calls.look)(&here.join(path.name())) {
        Ok(looked) if looked.is_file() || looked.is_dir() => Ok(Some(looked)),
        Ok(_) => Err(failed(
            FilesErrorKind::Escaped,
            path,
            "a link, or something that is neither a plain file nor a directory, stands at its name",
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unready(path, error)),
    }
}

/// The names `place` below `directory` holds and what stands at each, as
/// `Files::list` says, with `meanwhile` run between reaching the directory
/// and reading it.
pub(crate) fn list(
    directory: &Directory,
    place: Place<'_>,
    most: usize,
    meanwhile: &dyn Fn(),
) -> Result<Option<Vec<Entry>>, FilesError> {
    let Some(here) = found(stepped(directory, place, place.segments(), None, &SYSTEM))? else {
        return Ok(None);
    };
    meanwhile();
    let mut entries = Vec::new();
    // Every name that is read, one that is passed over among them.
    let mut read = 0_usize;
    for entry in std::fs::read_dir(&here).map_err(|error| io(place, &error))? {
        let entry = entry.map_err(|error| io(place, &error))?;
        let name = entry.file_name();
        if name.to_str().is_none() && directory.no_text == NoText::Refused {
            return Err(no_text(place));
        }
        // The bound is held as the names are read, so a directory a
        // stranger filled is not read to its end.
        if read >= most {
            return Err(FilesError::too_many(place, most));
        }
        read = read.saturating_add(1);
        // What stands at the name is told by the entry itself, a link as a
        // link: nothing is followed.
        let standing = entry.file_type().map_err(|error| io(place, &error))?;
        match name.to_str() {
            Some(text) => entries.push(Entry::new(text, kind(standing))),
            None if directory.no_text == NoText::Told => {
                entries.push(Entry::no_text(name.to_string_lossy(), kind(standing)));
            }
            None => {}
        }
    }
    entries.sort();
    Ok(Some(entries))
}

/// What `standing` is, as a listing names it.
fn kind(standing: FileType) -> EntryKind {
    if standing.is_file() {
        EntryKind::File
    } else if standing.is_dir() {
        EntryKind::Directory
    } else {
        EntryKind::Other
    }
}

#[cfg(test)]
mod tests;
