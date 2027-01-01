//! What is made below a directory on Unix only where nothing stands: a
//! file, a directory, and a name for what is moved.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Write as _;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept};
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Stat, fstat, statat, unlinkat};
use rustix::io::Errno;

use super::placed::{Hollow, Placed, is_moved, placed, same};
use super::{
    Calls, Making, Reached, SYSTEM, created, making_way, mode, opened, refused, step, walked,
};
use crate::{Directory, below_itself, failed, nameless, unflushed, unready};

/// What a step that refuses to replace answered, or nothing where the name
/// is taken, with nothing changed; its refusal, said of `path`, where it
/// answered anything else.
fn taken<T>(path: &Below, answer: rustix::io::Result<T>) -> Result<Option<T>, FilesError> {
    match answer {
        Ok(made) => Ok(Some(made)),
        Err(Errno::EXIST | Errno::NOTEMPTY) => Ok(None),
        Err(error) => Err(refused(path, error)),
    }
}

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
pub(super) fn created_new(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let making = Making::new(kept, calls);
    let Reached { here, way, .. } = making_way(directory, path, making)?;
    meanwhile();
    // The file is whole under its hidden name before it has the name asked
    // for, so a reader never sees part of it.
    let (staged, file) = created(directory, &here, path, making)?;
    let made = (&file)
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|error| unready(path, error))
        .and_then(|()| {
            let (from, to) = (
                (&here, OsStr::new(&staged)),
                (&here, OsStr::new(path.name())),
            );
            let hollow = if kept.is_named_whole() {
                Hollow::Refused
            } else {
                Hollow::Taken(mode(kept.file_mode()))
            };
            match fstat(&file).and_then(|looked| placed(from, to, &looked, hollow, calls)) {
                Err(Errno::NOTSUP) if kept.is_named_whole() => Err(nameless(path)),
                named => taken(path, named),
            }
        });
    // The hidden name is gone where the step was a rename, and is taken
    // away where it was a link, the name was taken or the step failed.
    let _ = unlinkat(&here, staged.as_str(), AtFlags::empty());
    if made?.is_none() {
        return Ok(false);
    }
    way.and((calls.fsync)(&here))
        .map_err(|error| unflushed(path, &error.into()))?;
    Ok(true)
}

/// The file at `path` below `directory`, made new and empty with the mode
/// `kept` asks for and held open to be written, as
/// `Directory::create_open` says; nothing where something stands at its
/// name.
pub(crate) fn create_open(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<Option<File>, FilesError> {
    opened_new(directory, path, kept, meanwhile, &SYSTEM)
}

/// [`create_open`], through `calls`.
pub(super) fn opened_new(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Option<File>, FilesError> {
    let making = Making::new(kept, calls);
    // Whether any of it is on the disk is not said: see `Directory::create_open`.
    let Reached { here, .. } = making_way(directory, path, making)?;
    meanwhile();
    opened_at(&here, path, making)
}

/// The file at the name of `path` in `here`, as [`opened_new`] makes one.
pub(super) fn opened_at(
    here: &OwnedFd,
    path: &Below,
    making: Making<'_>,
) -> Result<Option<File>, FilesError> {
    // Made new, refusing a link: whatever stands at the name is left.
    let bits = making.kept.file_mode();
    let file = match (making.calls.create)(here, OsStr::new(path.name()), mode(bits)) {
        Ok(file) => file,
        Err(Errno::EXIST) => return Ok(None),
        Err(error) => return Err(opened(path, error)),
    };
    if let Err(error) = making.settle(here, &file, bits) {
        let _ = unlinkat(here, path.name(), AtFlags::empty());
        return Err(refused(path, error));
    }
    Ok(Some(File::from(file)))
}

/// The directory `path` below `directory`, made where it is not there, as
/// `Files::make_directory` says, with `meanwhile` run between reaching the
/// directory it is in and making it.
pub(crate) fn make_directory(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    made_directory(directory, path, kept, meanwhile, &SYSTEM)
}

/// [`make_directory`], through `calls`.
pub(super) fn made_directory(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let making = Making::new(kept, calls);
    let Reached { here, root, way } = making_way(directory, path, making)?;
    meanwhile();
    // The last step is made whatever `kept` says of the ones on the way,
    // and opened as each of those is: a file or a link at its name is
    // refused, and never taken for the directory.
    let last = Some((making, root));
    let (made, named) = step(&here, path.name(), path.into(), last, true)?;
    let Some(named) = named else {
        return Ok(false);
    };
    // Its own mode and its owner go to the disk with it, and nothing is put in
    // it here that would take them there.
    way.and(named)
        .and((calls.fsync)(&made))
        .map_err(|error| unflushed(path, &error.into()))?;
    Ok(true)
}

/// What `looked` is, where it is a plain file or a directory; the refusal
/// of `path` where it is a link or anything else.
pub(super) fn plain(path: &Below, looked: &Stat) -> Result<FileType, FilesError> {
    match FileType::from_raw_mode(looked.st_mode) {
        kind @ (FileType::RegularFile | FileType::Directory) => Ok(kind),
        FileType::Symlink => Err(failed(
            FilesErrorKind::Escaped,
            path,
            "a link stands at its name",
        )),
        _ => Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it is neither a plain file nor a directory",
        )),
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
pub(super) fn renamed(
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
    // Each end is reached from the root one directory at a time, and
    // neither is resolved by its path again after that.
    let source = walked(directory, from)?;
    let looked = statat(&source, from.name(), AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|error| refused(from, error))?;
    plain(from, &looked)?;
    // What is moved stands at its own name, which some systems say they moved
    // it to.
    if from == to {
        return Ok(false);
    }
    let Reached {
        here: target, way, ..
    } = making_way(directory, to, Making::new(kept, calls))?;
    meanwhile();
    let (old, new) = (
        (&source, OsStr::new(from.name())),
        (&target, OsStr::new(to.name())),
    );
    // An empty file that takes the new name first is its mover's alone.
    let hollow = Hollow::Taken(mode(Kept::OWNER.file_mode()));
    let Some(how) = taken(from, placed(old, new, &looked, hollow, calls))? else {
        return Ok(false);
    };
    // What landed is held to what was looked at, which was a plain file or
    // a directory: a link, or anything else, swapped in at the old name
    // between the look and the move is put back where it was and never left
    // under the new name.
    let landed = statat(&target, to.name(), AtFlags::SYMLINK_NOFOLLOW);
    if !landed.is_ok_and(|landed| is_moved(&landed, &looked)) {
        let back = match (how, landed) {
            (Placed::Moved, Ok(landed)) => placed(new, old, &landed, hollow, calls).ok(),
            // It still stands at the old name.
            _ => Some(how),
        };
        if back == Some(Placed::Both) {
            let _ = unlinkat(&target, to.name(), AtFlags::empty());
        }
        return Err(failed(
            FilesErrorKind::Escaped,
            from,
            "something else was put at its name as it was moved",
        ));
    }
    if how == Placed::Both {
        // The old name goes while it is that of what was moved: a file
        // somebody put there since is a new one of theirs, and stays.
        let left = statat(&source, from.name(), AtFlags::SYMLINK_NOFOLLOW);
        if left.is_ok_and(|left| same(&left, &looked))
            && let Err(error) = unlinkat(&source, from.name(), AtFlags::empty())
        {
            let _ = unlinkat(&target, to.name(), AtFlags::empty());
            return Err(refused(from, error));
        }
    }
    way.and((calls.fsync)(&target))
        .and((calls.fsync)(&source))
        .map_err(|error| unflushed(from, &error.into()))?;
    Ok(true)
}

#[cfg(test)]
mod tests;
