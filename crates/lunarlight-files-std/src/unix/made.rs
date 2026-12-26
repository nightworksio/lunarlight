//! What is made below a directory on Unix only where nothing stands: a
//! file, a directory, and a name for what is moved.

use std::fs::File;
use std::io::Write as _;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept};
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Stat, statat, unlinkat};
use rustix::io::Errno;

use super::{Calls, SYSTEM, created, mode, opened, refused, step, walked};
use crate::{Directory, failed};

/// Whether a step that refuses to replace answered that the name is taken,
/// with nothing changed; its refusal, said of `path`, where it answered
/// anything else.
/// A file system that does not know the step answers that it is not valid
/// or not there, which is told apart from a refusal: asking again answers
/// the same.
fn taken(path: &Below, answer: rustix::io::Result<()>) -> Result<bool, FilesError> {
    match answer {
        Ok(()) => Ok(false),
        Err(Errno::EXIST | Errno::NOTEMPTY) => Ok(true),
        Err(error @ (Errno::INVAL | Errno::NOSYS | Errno::NOTSUP)) => Err(failed(
            FilesErrorKind::Unsupported,
            path,
            format_args!(
                "the file system has no step that refuses to replace: {}",
                std::io::Error::from(error)
            ),
        )),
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
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    // The file is whole under its hidden name before it has the name asked
    // for, so a reader never sees part of it.
    let (staged, file) = created(directory, &here, path, kept, calls)?;
    let standing = (&file)
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))
        .and_then(|()| taken(path, (calls.put)(&here, staged.as_str(), path.name())));
    // The hidden name is gone where the step was a rename, and is taken
    // away where it was a link, the name was taken or the step failed.
    let _ = unlinkat(&here, staged.as_str(), AtFlags::empty());
    if standing? {
        return Ok(false);
    }
    (calls.fsync)(&here).map_err(|error| {
        failed(
            FilesErrorKind::Refused,
            path,
            format_args!(
                "the file is in place, and its directory was not flushed: {}",
                std::io::Error::from(error)
            ),
        )
    })?;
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
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    // Made new, refusing a link: whatever stands at the name is left.
    let file = match (calls.create)(&here, path.name(), mode(kept.file_mode())) {
        Ok(file) => file,
        Err(Errno::EXIST) => return Ok(None),
        Err(error) => return Err(opened(path, error)),
    };
    // The umask narrows a mode as a file is made; the file is given the
    // mode asked for exactly, as `Kept` promises.
    if let Err(error) = (calls.fchmod)(&file, mode(kept.file_mode())) {
        let _ = unlinkat(&here, path.name(), AtFlags::empty());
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
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    // The last step is made whatever `kept` says of the ones on the way,
    // and opened as each of those is: a file or a link at its name is
    // refused, and never taken for the directory.
    let (_, made) = step(&here, path.name(), path.into(), Some(kept), true)?;
    Ok(made)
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

/// Whether two looks are of one file: the same device and the same number
/// on it.
fn same(one: &Stat, other: &Stat) -> bool {
    one.st_dev == other.st_dev && one.st_ino == other.st_ino
}

/// Whether `to` lies below `from`: a directory is not moved into itself.
fn below_itself(from: &Below, to: &Below) -> bool {
    to.segments().len() > from.segments().len() && to.segments().starts_with(from.segments())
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
    let source = walked(directory, from, None)?;
    let looked = statat(&source, from.name(), AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|error| refused(from, error))?;
    plain(from, &looked)?;
    let target = walked(directory, to, Some(kept))?;
    meanwhile();
    if taken(
        from,
        (calls.place)(&source, from.name(), &target, to.name()),
    )? {
        return Ok(false);
    }
    // What landed is held to what was looked at, which was a plain file or
    // a directory: a link, or anything else, swapped in at the old name
    // between the look and the move is put back where it was and never left
    // under the new name.
    let landed = statat(&target, to.name(), AtFlags::SYMLINK_NOFOLLOW);
    if !landed.is_ok_and(|landed| same(&landed, &looked)) {
        let _ = (calls.place)(&target, to.name(), &source, from.name());
        return Err(failed(
            FilesErrorKind::Escaped,
            from,
            "something else was put at its name as it was moved",
        ));
    }
    flushed(from, &target, calls)?;
    flushed(from, &source, calls)?;
    Ok(true)
}

/// `here` flushed, so the move in it survives a crash.
fn flushed(from: &Below, here: &OwnedFd, calls: &Calls<'_>) -> Result<(), FilesError> {
    (calls.fsync)(here).map_err(|error| {
        failed(
            FilesErrorKind::Refused,
            from,
            format_args!(
                "it is moved, and a directory was not flushed: {}",
                std::io::Error::from(error)
            ),
        )
    })
}

#[cfg(test)]
mod tests;
