//! The files below a directory on Unix: every step opened through the handle
//! of the one above it, refusing a link and refusing to wait.

use std::fs::File;
use std::io::Read as _;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{
    AtFlags, CWD, FileType, Mode, OFlags, RawMode, Stat, fchmod, fstat, fsync, mkdirat, openat,
    renameat, unlinkat,
};
use rustix::io::Errno;

use crate::{ATTEMPTS, Directory, added, failed, found, larger, unready};

mod made;
mod seen;

pub(crate) use made::{create, create_open, make_directory, rename};
pub(crate) use seen::{exists, list, modified};

/// How every directory on the way is opened: as a directory, to be read and
/// not written, never waiting on a pipe put where one was, and never left
/// to a child the program starts.
const OPENING: OFlags = OFlags::DIRECTORY
    .union(OFlags::RDONLY)
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// How each step below the root is opened: as every directory on the way
/// is, and never through a link at its name.
const STEPPING: OFlags = OPENING.union(OFlags::NOFOLLOW);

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

/// The plain file at `path` below `directory`, opened to be read, as
/// `Files::read` reaches one, with `meanwhile` run between reaching its
/// directory and opening it: nothing in a run, and in a test whatever another
/// writer could do in that moment.
pub(crate) fn open(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<File>, FilesError> {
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
    Ok(Some(File::from(file)))
}

/// What `path` holds below `directory`, as `Files::read` says, with
/// `meanwhile` run as [`open`] runs it.
pub(crate) fn read(
    directory: &Directory,
    path: &Below,
    most: u64,
    meanwhile: &dyn Fn(),
) -> Result<Option<Vec<u8>>, FilesError> {
    let Some(file) = open(directory, path, meanwhile)? else {
        return Ok(None);
    };
    // The size the file says it has is a promise nobody keeps, as one that
    // grows while it is read breaks it: it is read one byte past the bound
    // at most, and refused.
    let mut held = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut held)
        .map_err(|error| unready(path, error))?;
    if larger(held.len(), most) {
        return Err(FilesError::too_large(path, most));
    }
    Ok(Some(held))
}

/// The calls of a write that the file system of a test cannot be made to
/// refuse: making the hidden file, giving it its mode, flushing the
/// directory it was renamed in, and the two that put a name only where
/// nothing stands. A run makes them as [`SYSTEM`] does, and a test through
/// calls that fail where it asks.
struct Calls<'a> {
    /// Makes the hidden file a write starts with, in the directory given,
    /// with the mode given.
    create: &'a dyn Fn(&OwnedFd, &str, Mode) -> rustix::io::Result<OwnedFd>,
    /// Gives a file the mode given.
    fchmod: &'a dyn Fn(&OwnedFd, Mode) -> rustix::io::Result<()>,
    /// Flushes a directory.
    fsync: &'a dyn Fn(&OwnedFd) -> rustix::io::Result<()>,
    /// Moves the first name, in the first directory, to the second, in the
    /// second, in one step that refuses to replace what stands there.
    place: &'a dyn Fn(&OwnedFd, &str, &OwnedFd, &str) -> rustix::io::Result<()>,
    /// Gives the file at the first name the second as well, or as its only
    /// name, in the one directory, in one step that refuses to replace
    /// what stands there.
    put: &'a dyn Fn(&OwnedFd, &str, &str) -> rustix::io::Result<()>,
}

/// The calls as the platform makes them.
///
/// Linux and Apple's systems have a rename that refuses to replace,
/// `renameat2` with `RENAME_NOREPLACE` and `renameatx_np` with
/// `RENAME_EXCL`, and both steps are that one: the old name is gone once
/// it answers.
///
/// No other Unix has one. A move there is refused as one the platform has
/// no step for. A file is given its name by a hard link, which every Unix
/// has and which refuses a name that is taken: the file has two names
/// until the caller takes the first away, and a reader that refuses a file
/// with more than one name refuses it for that moment.
const SYSTEM: Calls<'static> = Calls {
    create: &|here, name, mode| openat(here, name, CREATING, mode),
    fchmod: &|file, mode| fchmod(file, mode),
    fsync: &|here| fsync(here),
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    place: &|from, name, to, new| {
        rustix::fs::renameat_with(from, name, to, new, rustix::fs::RenameFlags::NOREPLACE)
    },
    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
    place: &|_, _, _, _| Err(Errno::NOTSUP),
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    put: &|here, name, new| {
        rustix::fs::renameat_with(here, name, here, new, rustix::fs::RenameFlags::NOREPLACE)
    },
    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
    put: &|here, name, new| rustix::fs::linkat(here, name, here, new, AtFlags::empty()),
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
    let mut stage = staged(directory, path, kept, meanwhile, calls)?;
    if let Err(error) = stage.add(path, contents) {
        // The write's own error is the one to report; a hidden file that
        // cannot be taken away either is left for the caller to clear.
        let _ = stage.take_away(path);
        return Err(error);
    }
    stage.landed(path, calls)
}

/// A file being written under a hidden name, in the directory it lands in.
pub(crate) struct Stage {
    /// The directory, held open, so the file lands where it was made whatever
    /// is put on the way to it since.
    here: OwnedFd,
    name: String,
    /// What its pieces are written to.
    pub(crate) file: File,
}

/// A file made for `path` below `directory` under a hidden name beside it, as
/// `StagedFiles::stage` says, with `meanwhile` run between reaching its
/// directory and making it.
pub(crate) fn stage(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
) -> Result<Stage, FilesError> {
    staged(directory, path, kept, meanwhile, &SYSTEM)
}

/// [`stage`], through `calls`.
fn staged(
    directory: &Directory,
    path: &Below,
    kept: Kept,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Stage, FilesError> {
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    let (name, file) = created(directory, &here, path, kept, calls)?;
    Ok(Stage { here, name, file })
}

impl Stage {
    /// Writes `piece`, of the file for `path`, after what was written.
    pub(crate) fn add(&mut self, path: &Below, piece: &[u8]) -> Result<(), FilesError> {
        added(&mut self.file, path, piece)
    }

    /// Flushes the file and moves it to `path`, and takes it away where
    /// either fails.
    pub(crate) fn land(self, path: &Below) -> Result<(), FilesError> {
        self.landed(path, &SYSTEM)
    }

    /// [`Stage::land`], through `calls`.
    fn landed(self, path: &Below, calls: &Calls<'_>) -> Result<(), FilesError> {
        let synced = self.file.sync_all();
        let placed = synced.map_err(|error| unready(path, error)).and_then(|()| {
            renameat(&self.here, self.name.as_str(), &self.here, path.name())
                .map_err(|error| refused(path, error))
        });
        if let Err(error) = placed {
            let _ = self.take_away(path);
            return Err(error);
        }
        (calls.fsync)(&self.here).map_err(|error| {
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

    /// Takes the hidden file away, which was for `path`.
    pub(crate) fn take_away(self, path: &Below) -> Result<(), FilesError> {
        match unlinkat(&self.here, self.name.as_str(), AtFlags::empty()) {
            Ok(()) | Err(Errno::NOENT) => Ok(()),
            Err(error) => Err(refused(path, error)),
        }
    }
}

/// The file `path` is written to first, made new under a hidden name in
/// `here` and given the mode `kept` asks for, and that name.
fn created(
    directory: &Directory,
    here: &OwnedFd,
    path: &Below,
    kept: Kept,
    calls: &Calls<'_>,
) -> Result<(String, File), FilesError> {
    let mut attempt = 0;
    loop {
        let staged = directory.staging(path.name());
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

/// Takes away the directory `path` below `directory` where it holds
/// nothing, as `Files::remove_directory` says, with `meanwhile` run between
/// reaching the directory it is in and the removal.
pub(crate) fn remove_directory(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None))? else {
        return Ok(false);
    };
    meanwhile();
    // `AT_REMOVEDIR` takes away a directory that holds nothing, in the one
    // call that decides it, and never through a link at its name: a link or
    // a file there is answered `ENOTDIR`, an escape, and a directory that
    // holds anything `ENOTEMPTY`, or `EEXIST` where a system says so, a
    // refusal.
    match unlinkat(&here, path.name(), AtFlags::REMOVEDIR) {
        Ok(()) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(error) => Err(refused(path, error)),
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
    stepped(directory, Place::Below(path), path.parents(), making)
}

/// The directory `names` lead to from the root, held open, as [`walked`]
/// reaches one, a refusal said of `place`.
fn stepped(
    directory: &Directory,
    place: Place<'_>,
    names: &[String],
    making: Option<Kept>,
) -> Result<OwnedFd, FilesError> {
    let mut here = openat(CWD, directory.root(), OPENING, Mode::empty())
        .map_err(|error| refused_at(place, error))?;
    for name in names {
        let makes = making.is_some_and(Kept::makes);
        (here, _) = step(&here, name, place, making, makes)?;
    }
    Ok(here)
}

/// The directory `name` in `here`, held open, opened through the handle of
/// `here` and never through a link, and whether it was made: it is made
/// first where it is missing and `makes` says so, as `making` says, and
/// held to be the writer's own where `making` says that.
fn step(
    here: &OwnedFd,
    name: &str,
    place: Place<'_>,
    making: Option<Kept>,
    makes: bool,
) -> Result<(OwnedFd, bool), FilesError> {
    let made = match making {
        Some(kept) if makes => match mkdirat(here, name, mode(kept.directory_mode())) {
            Ok(()) => true,
            Err(Errno::EXIST) => false,
            Err(error) => return Err(refused_at(place, error)),
        },
        _ => false,
    };
    let below =
        openat(here, name, STEPPING, Mode::empty()).map_err(|error| refused_at(place, error))?;
    if let Some(kept) = making {
        // What was made is given its mode exactly, as the file is.
        if made {
            fchmod(&below, mode(kept.directory_mode()))
                .map_err(|error| refused_at(place, error))?;
        }
        if kept.owned() {
            owned(&below, place)?;
        }
    }
    Ok((below, made))
}

/// Whether the directory `here` holds is the writer's own.
fn owned(here: &OwnedFd, place: Place<'_>) -> Result<(), FilesError> {
    let looked: Stat = fstat(here).map_err(|error| refused_at(place, error))?;
    if looked.st_uid == rustix::process::geteuid().as_raw() {
        Ok(())
    } else {
        Err(FilesError::at(FilesErrorKind::NotOwned, place, ""))
    }
}

/// The refusal of a step on the way to `path`: a link or something other
/// than a directory where one was expected, a step that is not there, a
/// call the system said would wait, cut short or took too long, which is
/// unavailable, or the platform's own.
fn refused(path: &Below, error: Errno) -> FilesError {
    refused_at(Place::Below(path), error)
}

/// [`refused`], of the root or a directory below it.
fn refused_at(place: Place<'_>, error: Errno) -> FilesError {
    let reason = match error {
        Errno::LOOP | Errno::NOTDIR => FilesErrorKind::Escaped,
        Errno::NOENT => FilesErrorKind::Absent,
        Errno::AGAIN | Errno::INTR | Errno::TIMEDOUT => FilesErrorKind::Unavailable,
        _ => FilesErrorKind::Refused,
    };
    FilesError::at(reason, place, std::io::Error::from(error))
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
