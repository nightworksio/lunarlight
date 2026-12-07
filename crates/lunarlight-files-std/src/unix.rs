//! The files below a directory on Unix: every step opened through the handle
//! of the one above it, refusing a link and refusing to wait.

use std::fs::File;
use std::io::{Read as _, Write as _};

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept};
use rustix::fd::OwnedFd;
use rustix::fs::{
    AtFlags, CWD, FileType, Mode, OFlags, RawMode, Stat, fchmod, fstat, fsync, mkdirat, openat,
    renameat, unlinkat,
};
use rustix::io::Errno;

use crate::{ATTEMPTS, Directory, failed, larger, staging};

/// How every directory on the way is opened: as a directory, to be read and
/// not written, never waiting on a pipe put where one was, and never left
/// to a child the program starts.
const OPENING: OFlags = OFlags::DIRECTORY
    .union(OFlags::RDONLY)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// How a file is read: never through a link at its name, never waiting on a
/// pipe put there, never taking a terminal for the program's own.
const READING: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOCTTY)
    .union(OFlags::CLOEXEC);

/// How a file is written: made new, so nothing already standing at its name,
/// a link least of all, is written through.
const CREATING: OFlags = OFlags::RDWR
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// What `path` holds below `directory`, as `Files::read` says, with
/// `meanwhile` run between reaching its directory and opening it: nothing
/// in a run, and in a test whatever another writer could do in that moment.
pub(crate) fn read(
    directory: &Directory,
    path: &Below,
    most: u64,
    meanwhile: &dyn Fn(),
) -> Result<Option<Vec<u8>>, FilesError> {
    let Some(here) = found(walked(directory, path, None))? else {
        return Ok(None);
    };
    meanwhile();
    let file = match openat(&here, path.name(), READING, Mode::empty()) {
        Ok(file) => file,
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(opened(path, error)),
    };
    let looked = fstat(&file).map_err(|error| refused(path, error))?;
    if FileType::from_raw_mode(looked.st_mode) != FileType::RegularFile {
        return Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it is not a plain file",
        ));
    }
    if directory.single && looked.st_nlink > 1 {
        return Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it has more than one name",
        ));
    }
    // The size the file says it has is a promise nobody keeps, as one that
    // grows while it is read breaks it: it is read one byte past the bound
    // at most, and refused.
    let mut held = Vec::new();
    File::from(file)
        .take(most.saturating_add(1))
        .read_to_end(&mut held)
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))?;
    if larger(held.len(), most) {
        return Err(FilesError::too_large(path, most));
    }
    Ok(Some(held))
}

/// The calls of a write that the file system of a test cannot be made to
/// refuse: making the hidden file, giving it its mode, and flushing the
/// directory it was renamed in. A run makes them as [`SYSTEM`] does, and a
/// test through calls that fail where it asks.
struct Calls<'a> {
    /// Makes the hidden file a write starts with, in the directory given,
    /// with the mode given.
    create: &'a dyn Fn(&OwnedFd, &str, Mode) -> rustix::io::Result<OwnedFd>,
    /// Gives a file the mode given.
    fchmod: &'a dyn Fn(&OwnedFd, Mode) -> rustix::io::Result<()>,
    /// Flushes a directory.
    fsync: &'a dyn Fn(&OwnedFd) -> rustix::io::Result<()>,
}

/// The calls as the platform makes them.
const SYSTEM: Calls<'static> = Calls {
    create: &|here, name, mode| openat(here, name, CREATING, mode),
    fchmod: &|file, mode| fchmod(file, mode),
    fsync: &|here| fsync(here),
};

/// `contents` put at `path` below `directory`, as `Files::write` says, with
/// `meanwhile` run between reaching its directory and making the new file.
pub(crate) fn write(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<(), FilesError> {
    written(directory, path, contents, kept, meanwhile, &SYSTEM)
}

/// [`write`], through `calls`.
fn written(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<(), FilesError> {
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    let (staged, file) = created(&here, path, kept, calls)?;
    let written = (&file)
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))
        .and_then(|()| {
            renameat(&here, staged.as_str(), &here, path.name())
                .map_err(|error| refused(path, error))
        });
    if let Err(error) = written {
        // The write's own error is the one to report; a hidden file that
        // cannot be taken away either is left for the caller to clear.
        let _ = unlinkat(&here, staged.as_str(), AtFlags::empty());
        return Err(error);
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
    })
}

/// The file `path` is written to first, made new under a hidden name in
/// `here` and given the mode `kept` asks for, and that name.
fn created(
    here: &OwnedFd,
    path: &Below,
    kept: Kept,
    calls: &Calls<'_>,
) -> Result<(String, File), FilesError> {
    let mut attempt = 0;
    loop {
        let staged = staging(path.name());
        match (calls.create)(here, staged.as_str(), mode(kept.file_mode())) {
            Ok(file) => {
                // The umask narrows a mode as a file is made; the file is
                // given the mode asked for exactly, as `Kept` promises.
                if let Err(error) = (calls.fchmod)(&file, mode(kept.file_mode())) {
                    let _ = unlinkat(here, staged.as_str(), AtFlags::empty());
                    return Err(refused(path, error));
                }
                return Ok((staged, File::from(file)));
            }
            Err(Errno::EXIST) if attempt < ATTEMPTS => attempt = attempt.saturating_add(1),
            Err(error) => return Err(opened(path, error)),
        }
    }
}

/// Takes away the file `path` below `directory`, as `Files::remove` says,
/// with `meanwhile` run between reaching its directory and the removal.
pub(crate) fn remove(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None))? else {
        return Ok(false);
    };
    meanwhile();
    match unlinkat(&here, path.name(), AtFlags::empty()) {
        Ok(()) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(error) => Err(refused(path, error)),
    }
}

/// The directory a read or a removal reached, or nothing where a step on
/// the way is not there, which is no file there either.
fn found(walked: Result<OwnedFd, FilesError>) -> Result<Option<OwnedFd>, FilesError> {
    match walked {
        Ok(here) => Ok(Some(here)),
        Err(error) if error.reason() == FilesErrorKind::Absent => Ok(None),
        Err(error) => Err(error),
    }
}

/// The directory `path` is in, held open, each step from the root down
/// opened through the handle of the one above it and never through a link.
/// Where `making` is a write's `Kept`, a missing step is made where it says
/// so, and each is held to be the writer's own where it says that.
fn walked(
    directory: &Directory,
    path: &Below,
    making: Option<Kept>,
) -> Result<OwnedFd, FilesError> {
    let mut here = openat(CWD, directory.root(), OPENING, Mode::empty())
        .map_err(|error| refused(path, error))?;
    for name in path.parents() {
        let made = match making {
            Some(kept) if kept.makes() => {
                match mkdirat(&here, name.as_str(), mode(kept.directory_mode())) {
                    Ok(()) => true,
                    Err(Errno::EXIST) => false,
                    Err(error) => return Err(refused(path, error)),
                }
            }
            _ => false,
        };
        here = openat(
            &here,
            name.as_str(),
            OPENING | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map_err(|error| refused(path, error))?;
        if let Some(kept) = making {
            // What was made is given its mode exactly, as the file is.
            if made {
                fchmod(&here, mode(kept.directory_mode())).map_err(|error| refused(path, error))?;
            }
            if kept.owned() {
                owned(&here, path)?;
            }
        }
    }
    Ok(here)
}

/// Whether the directory `here` holds is the writer's own.
fn owned(here: &OwnedFd, path: &Below) -> Result<(), FilesError> {
    let looked: Stat = fstat(here).map_err(|error| refused(path, error))?;
    if looked.st_uid == rustix::process::geteuid().as_raw() {
        Ok(())
    } else {
        Err(failed(FilesErrorKind::NotOwned, path, ""))
    }
}

/// The refusal of a step on the way to `path`: a link or something other
/// than a directory where one was expected, a step that is not there, or
/// the platform's own.
fn refused(path: &Below, error: Errno) -> FilesError {
    let reason = match error {
        Errno::LOOP | Errno::NOTDIR => FilesErrorKind::Escaped,
        Errno::NOENT => FilesErrorKind::Absent,
        _ => FilesErrorKind::Refused,
    };
    failed(reason, path, std::io::Error::from(error))
}

/// Whether `EMLINK` answers a link at a name opened with `O_NOFOLLOW`, as
/// FreeBSD, and the BSD forked from it, answer it, which opening a file has
/// no other reason to. Linux, macOS and OpenBSD answer `ELOOP`, which
/// [`refused`] reads as an escape; NetBSD answers `EFTYPE`, which it reads as
/// a refusal.
const LINK_IS_MLINK: bool = cfg!(any(target_os = "freebsd", target_os = "dragonfly"));

/// The refusal of opening the file at `path` itself.
fn opened(path: &Below, error: Errno) -> FilesError {
    opened_where(LINK_IS_MLINK, path, error)
}

/// The refusal of opening the file at `path` itself on a system where
/// `link_is_mlink` says what `EMLINK` answers. Every system's reading is
/// tested on each, as only one of them is built on any.
fn opened_where(link_is_mlink: bool, path: &Below, error: Errno) -> FilesError {
    if link_is_mlink && error == Errno::MLINK {
        return failed(FilesErrorKind::Escaped, path, std::io::Error::from(error));
    }
    refused(path, error)
}

/// `bits` as the mode a file or a directory is made with. `Kept` holds no
/// bit beyond `0o777`, which every platform's mode type holds.
fn mode(bits: u32) -> Mode {
    RawMode::try_from(bits).map_or(Mode::empty(), Mode::from_bits_truncate)
}

#[cfg(test)]
mod tests;
