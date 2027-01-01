//! What stands below a directory on Unix, looked at through its
//! directory's handle and never opened: whether something is there, when it
//! was last changed, and the names a directory holds.

use std::ffi::CString;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{Below, Entry, EntryKind, FilesError, FilesErrorKind, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, Dir, FileType, Stat, statat};
use rustix::io::Errno;

use super::made::plain;
use super::{refused, refused_at, stepped, walked};
use crate::{Directory, NoText, failed, found, no_text};

/// Whether a plain file or a directory stands at `path` below `directory`,
/// as `Files::exists` says, with `meanwhile` run between reaching its
/// directory and looking at it.
pub(crate) fn exists(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    Ok(looked(directory, path, meanwhile)?.is_some())
}

/// When what stands at `path` below `directory` was last changed, as
/// `Files::modified` says, with `meanwhile` run between reaching its
/// directory and looking at it.
pub(crate) fn modified(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<SystemTime>, FilesError> {
    let Some(looked) = looked(directory, path, meanwhile)? else {
        return Ok(None);
    };
    told(path, whole(looked.st_mtime), whole(looked.st_mtime_nsec)).map(Some)
}

/// What stands at `path`, a plain file or a directory, looked at and not
/// opened, so a pipe or a device put there is never waited on; nothing
/// where nothing stands there or a directory on the way is missing.
fn looked(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<Stat>, FilesError> {
    let Some(here) = found(walked(directory, path))? else {
        return Ok(None);
    };
    meanwhile();
    match statat(&here, path.name(), AtFlags::SYMLINK_NOFOLLOW) {
        Ok(looked) => plain(path, &looked).map(|_| Some(looked)),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(refused(path, error)),
    }
}

/// `number` as the type a time is counted in, where it fits: each platform
/// counts seconds and their parts in types of its own.
fn whole<N: TryInto<W>, W>(number: N) -> Option<W> {
    number.try_into().ok()
}

/// The time `seconds` and `nanos` after 1970, or the refusal of `path`
/// where either did not fit or the time is none the platform's clock
/// holds.
fn told(path: &Below, seconds: Option<i64>, nanos: Option<u32>) -> Result<SystemTime, FilesError> {
    at(seconds, nanos).ok_or_else(|| {
        failed(
            FilesErrorKind::Refused,
            path,
            "the platform tells a time no clock holds",
        )
    })
}

/// The time `seconds` after 1970, before it where they are negative, and
/// `nanos` after that.
fn at(seconds: Option<i64>, nanos: Option<u32>) -> Option<SystemTime> {
    let (seconds, nanos) = (seconds?, nanos?);
    let second = match u64::try_from(seconds) {
        Ok(after) => UNIX_EPOCH.checked_add(Duration::from_secs(after))?,
        Err(_) => UNIX_EPOCH.checked_sub(Duration::from_secs(seconds.unsigned_abs()))?,
    };
    second.checked_add(Duration::new(0, nanos))
}

/// When what was `looked` at was last changed; nothing where that is a time
/// no clock holds.
pub(super) fn changed(looked: &Stat) -> Option<SystemTime> {
    at(whole(looked.st_mtime), whole(looked.st_mtime_nsec))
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
    let Some(reached) = found(stepped(directory, place, place.segments(), None))? else {
        return Ok(None);
    };
    let here = reached.here;
    meanwhile();
    let mut names: Vec<CString> = Vec::new();
    // Every name that is read, one that is passed over among them.
    let mut read = 0_usize;
    for entry in Dir::read_from(&here).map_err(|error| refused_at(place, error))? {
        let entry = entry.map_err(|error| refused_at(place, error))?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        if name.to_str().is_err() && directory.no_text == NoText::Refused {
            return Err(no_text(place));
        }
        // The bound is held as the names are read, so a directory a
        // stranger filled is not read to its end.
        if read >= most {
            return Err(FilesError::too_many(place, most));
        }
        read = read.saturating_add(1);
        if name.to_str().is_ok() || directory.no_text == NoText::Told {
            names.push(name.to_owned());
        }
    }
    entered(&here, place, names).map(Some)
}

/// Each of `names` in `here` with what stands at it, looked at and never
/// followed. A name taken away since it was read is not there to list.
///
/// Each is looked at by its bytes, and told as what is shown of them where
/// they are no text.
fn entered(
    here: &OwnedFd,
    place: Place<'_>,
    names: Vec<CString>,
) -> Result<Vec<Entry>, FilesError> {
    let mut entries = Vec::with_capacity(names.len());
    for name in names {
        match statat(here, name.as_c_str(), AtFlags::SYMLINK_NOFOLLOW) {
            Ok(looked) => entries.push(match name.to_str() {
                Ok(text) => Entry::new(text, kind(&looked)),
                Err(_) => Entry::no_text(name.to_string_lossy(), kind(&looked)),
            }),
            Err(Errno::NOENT) => {}
            Err(error) => return Err(refused_at(place, error)),
        }
    }
    entries.sort();
    Ok(entries)
}

/// What `looked` is, as a listing names it.
fn kind(looked: &Stat) -> EntryKind {
    match FileType::from_raw_mode(looked.st_mode) {
        FileType::RegularFile => EntryKind::File,
        FileType::Directory => EntryKind::Directory,
        _ => EntryKind::Other,
    }
}

#[cfg(test)]
mod tests;
