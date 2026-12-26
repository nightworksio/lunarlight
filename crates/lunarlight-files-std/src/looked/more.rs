//! What is made and looked at below a directory where there is no flag
//! that refuses a link on the way: a file made only where none is, a
//! directory, whether something stands at a path, when it was last changed,
//! and the names a directory holds.
//!
//! The standard library has no rename that refuses to replace, so a move
//! is refused as unsupported here, and a file is made only where none is by
//! a hard link from its hidden name: the link is the one step that gives
//! the file its name and refuses one already there.

use std::fs::{File, FileType, Metadata};
use std::io::ErrorKind;
use std::time::SystemTime;

use lunarlight_files::{Below, Entry, EntryKind, FilesError, FilesErrorKind, Kept, Place};

use super::{Calls, SYSTEM, created, io, stepped, synced, walked};
use crate::{Directory, failed, found};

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
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))
        .and_then(|()| taken(path, (calls.link)(&staged, &here.join(path.name()))));
    // The hidden name is taken away whatever the link answered: the file
    // keeps the name it was given, or was not wanted.
    let _ = std::fs::remove_file(&staged);
    standing.map(|standing| !standing)
}

/// Whether the link answered that the name is taken, with nothing changed;
/// its refusal, said of `path`, where it answered anything else. A file
/// system with no hard links is told apart from a refusal: asking again
/// answers the same.
fn taken(path: &Below, answer: std::io::Result<()>) -> Result<bool, FilesError> {
    match answer {
        Ok(()) => Ok(false),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(true),
        Err(error) if error.kind() == ErrorKind::Unsupported => Err(failed(
            FilesErrorKind::Unsupported,
            path,
            format_args!("the file system has no step that refuses to replace: {error}"),
        )),
        Err(error) => Err(failed(FilesErrorKind::Refused, path, error)),
    }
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
        Err(error) => Err(failed(FilesErrorKind::Refused, path, error)),
    }
}

/// A move, refused: the standard library renames over whatever stands at
/// the new name, and a look before it is a second step.
pub(crate) fn rename(
    _: &Directory,
    from: &Below,
    _: &Below,
    _: Kept,
    _: &dyn Fn(),
) -> Result<bool, FilesError> {
    Err(failed(
        FilesErrorKind::Unsupported,
        from,
        "the platform has no rename that refuses to replace",
    ))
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
        Err(error) => Err(failed(FilesErrorKind::Refused, path, error)),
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
    for entry in std::fs::read_dir(&here).map_err(|error| io(place, &error))? {
        let entry = entry.map_err(|error| io(place, &error))?;
        let Ok(name) = entry.file_name().into_string() else {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                place,
                "a name in it is no text",
            ));
        };
        // The bound is held as the names are read, so a directory a
        // stranger filled is not read to its end.
        if entries.len() >= most {
            return Err(FilesError::too_many(place, most));
        }
        // What stands at the name is told by the entry itself, a link as a
        // link: nothing is followed.
        let standing = entry.file_type().map_err(|error| io(place, &error))?;
        entries.push(Entry::new(name, kind(standing)));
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
