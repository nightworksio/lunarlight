//! The files below a directory where there is no flag that refuses a link on
//! the way: each step is looked at first and refused where it is a link.
//!
//! A link put on the way between the look and the step is not seen. On
//! Windows the file a read opens is opened as the link itself where one
//! stands at its name, and refused, and a file is made new as the link
//! itself too, which is a name that is taken, so the last step has no such
//! moment.

use std::fs::{File, Metadata, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Component, Path, PathBuf};

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place, Separators};

use crate::{Directory, MOST_ATTEMPTS, added, failed, found, larger, overwritten, unready};

pub(crate) mod aside;
mod more;

// On Unix this module is built for its tests alone, which reach each call
// where it is written. The tests of a walk hold it to this listing too.
pub(crate) use more::list;
#[cfg(not(unix))]
pub(crate) use more::{create, create_open, exists, make_directory, modified, rename};

/// What Windows is asked to open a name as the link standing at it, rather
/// than what the link points at: `FILE_FLAG_OPEN_REPARSE_POINT`.
#[cfg(windows)]
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// The calls of the file system that a test cannot bring a moment between
/// to on every platform, or have refused: looking at what stands at a
/// path, opening a file to read, making a directory, making the hidden
/// file a write starts with, giving a file a second name, and moving what
/// stands at a path. A run makes them as [`SYSTEM`] does, and a test
/// through calls that answer as it asks.
struct Calls<'a> {
    /// What stands at a path, a link as itself.
    look: &'a dyn Fn(&Path) -> std::io::Result<Metadata>,
    /// Opens a file to read, as [`unfollowed`] opens one.
    open: &'a dyn Fn(&Path) -> std::io::Result<File>,
    /// Makes a directory, refusing where something stands at its name.
    make: &'a dyn Fn(&Path) -> std::io::Result<()>,
    /// Makes a new file to write, as [`unfollowed`] opens one, refusing
    /// where something stands at its name.
    create: &'a dyn Fn(&Path) -> std::io::Result<File>,
    /// Gives the file at the first path the second as a name too, refusing
    /// where something stands at it.
    link: &'a dyn Fn(&Path, &Path) -> std::io::Result<()>,
    /// Moves what stands at the first path to the second, over an empty
    /// directory there where it is a directory, and over a file where it is
    /// a file.
    rename: &'a dyn Fn(&Path, &Path) -> std::io::Result<()>,
    /// Whether a name is one step down and nothing else, as [`plain`]
    /// says the platform reads it. Unix reads every name a path may hold
    /// so, and a test there answers as Windows would.
    plain: &'a dyn Fn(&str) -> bool,
}

/// The calls as the platform makes them.
const SYSTEM: Calls<'static> = Calls {
    look: &|at| std::fs::symlink_metadata(at),
    open: &|at| unfollowed(OpenOptions::new().read(true)).open(at),
    make: &|at| std::fs::create_dir(at),
    create: &|at| unfollowed(OpenOptions::new().write(true).create_new(true)).open(at),
    link: &|from, to| std::fs::hard_link(from, to),
    rename: &|from, to| std::fs::rename(from, to),
    plain: &plain,
};

/// The plain file at `path` below `directory`, opened to be read, as
/// `Files::read` reaches one, with `meanwhile` run between reaching its
/// directory and opening it.
pub(crate) fn open(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<File>, FilesError> {
    opening(directory, path, meanwhile, &SYSTEM)
}

/// What `path` holds below `directory`, as `Files::read` says, with
/// `meanwhile` run between reaching its directory and opening it.
pub(crate) fn read(
    directory: &Directory,
    path: &Below,
    most: u64,
    meanwhile: &dyn Fn(),
) -> Result<Option<Vec<u8>>, FilesError> {
    reading(directory, path, most, meanwhile, &SYSTEM)
}

/// The plain file at `path` below `directory`, opened to be read through
/// `calls`.
fn opening(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Option<File>, FilesError> {
    let Some(here) = found(walked(directory, path, None, calls))? else {
        return Ok(None);
    };
    meanwhile();
    let at = here.join(path.name());
    match (calls.look)(&at) {
        Ok(looked) if !looked.is_file() => {
            return Err(failed(
                FilesErrorKind::Escaped,
                path,
                "it is not a plain file",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unready(path, error)),
    }
    let file = match (calls.open)(&at) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unready(path, error)),
    };
    let opened = file.metadata().map_err(|error| unready(path, error))?;
    if !opened.is_file() || opened.file_type().is_symlink() {
        return Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it is not a plain file",
        ));
    }
    Ok(Some(file))
}

/// [`read`], through `calls`.
fn reading(
    directory: &Directory,
    path: &Below,
    most: u64,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<Option<Vec<u8>>, FilesError> {
    let Some(file) = opening(directory, path, meanwhile, calls)? else {
        return Ok(None);
    };
    // The size the file says it has is a promise nobody keeps: it is read
    // one byte past the bound at most, and refused.
    let mut held = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut held)
        .map_err(|error| unready(path, error))?;
    if larger(held.len(), most) {
        return Err(FilesError::too_large(path, most));
    }
    Ok(Some(held))
}

/// `contents` written over the plain file at `path` below `directory`, as
/// `Directory::overwrite_blocking` says, with `meanwhile` run between
/// reaching its directory and opening it.
pub(crate) fn overwrite(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    // Opened as a read opens it, but to be written, and held to the same.
    let calls = Calls {
        open: &|at| unfollowed(OpenOptions::new().write(true)).open(at),
        ..SYSTEM
    };
    let Some(file) = opening(directory, path, meanwhile, &calls)? else {
        return Ok(false);
    };
    overwritten(file, path, contents)
}

/// `options`, opening a name as the link itself where one stands at it,
/// which Windows alone has a flag for. A read then holds the link and
/// refuses it, and a file made new finds its name taken. Followed, a link
/// that points at nothing would have the file made where it points,
/// outside the directory.
fn unfollowed(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        options.custom_flags(OPEN_REPARSE_POINT);
    }
    options
}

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
        // The write's own error is the one to report.
        let _ = stage.take_away(path);
        return Err(error);
    }
    stage.land(path)
}

/// `contents` written whole into `file` and on to the disk, and the file
/// closed as it is taken: Windows renames no file that is still open.
fn synced(mut file: File, contents: &[u8]) -> std::io::Result<()> {
    file.write_all(contents)?;
    file.sync_all()
}

/// A file being written under a hidden name, beside where it lands.
pub(crate) struct Stage {
    staged: PathBuf,
    target: PathBuf,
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
    let here = walked(directory, path, Some(kept), calls)?;
    meanwhile();
    let (staged, file) = created(directory, &here, path, calls)?;
    Ok(Stage {
        staged,
        target: here.join(path.name()),
        file,
    })
}

impl Stage {
    /// Writes `piece`, of the file for `path`, after what was written.
    pub(crate) fn add(&mut self, path: &Below, piece: &[u8]) -> Result<(), FilesError> {
        added(&mut self.file, path, piece)
    }

    /// Flushes the file and moves it to `path`, and takes it away where
    /// either fails. It is closed first: Windows renames no file that is
    /// still open.
    pub(crate) fn land(self, path: &Below) -> Result<(), FilesError> {
        let Self {
            staged,
            target,
            file,
        } = self;
        let synced = file.sync_all();
        drop(file);
        synced
            .and_then(|()| std::fs::rename(&staged, target))
            .map_err(|error| {
                let _ = std::fs::remove_file(&staged);
                unready(path, error)
            })
    }

    /// Takes the hidden file away, which was for `path`, once it is closed.
    pub(crate) fn take_away(self, path: &Below) -> Result<(), FilesError> {
        drop(self.file);
        match std::fs::remove_file(&self.staged) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(unready(path, error)),
            _ => Ok(()),
        }
    }
}

/// The file `path` is written to first, made new under a hidden name in
/// `here`, and where it is. A name something stands at is passed over for
/// the next, [`MOST_ATTEMPTS`] times at most.
fn created(
    directory: &Directory,
    here: &Path,
    path: &Below,
    calls: &Calls<'_>,
) -> Result<(PathBuf, File), FilesError> {
    let mut taken = std::io::Error::from(ErrorKind::AlreadyExists);
    for _ in 0..=MOST_ATTEMPTS {
        let staged = here.join(directory.staging(path.name()));
        match (calls.create)(&staged) {
            Ok(file) => return Ok((staged, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => taken = error,
            Err(error) => return Err(unready(path, error)),
        }
    }
    Err(failed(FilesErrorKind::Refused, path, taken))
}

/// Takes away the file `path` below `directory`, as `Files::remove` says.
pub(crate) fn remove(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None, &SYSTEM))? else {
        return Ok(false);
    };
    meanwhile();
    match std::fs::remove_file(here.join(path.name())) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(unready(path, error)),
    }
}

/// Takes away the directory `path` below `directory` where it holds
/// nothing, as `Files::remove_directory` says, with `meanwhile` run between
/// reaching the directory it is in and looking at its name.
pub(crate) fn remove_directory(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    removed_directory(directory, path, meanwhile, &SYSTEM)
}

/// [`remove_directory`], through `calls`.
fn removed_directory(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None, calls))? else {
        return Ok(false);
    };
    meanwhile();
    let at = here.join(path.name());
    match (calls.look)(&at) {
        Ok(looked) if looked.is_dir() => {}
        Ok(_) => {
            return Err(failed(
                FilesErrorKind::Escaped,
                path,
                "a file or a link stands at its name",
            ));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(failed(FilesErrorKind::Refused, path, error)),
    }
    // The platform takes away a directory only where it holds nothing, and
    // follows no link: one put at the name after the look is not seen, and
    // where the platform takes it away, it takes the link itself and
    // nothing it points at.
    match std::fs::remove_dir(&at) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(failed(FilesErrorKind::Refused, path, error)),
    }
}

/// The directory `path` is in, each step from the root down looked at
/// first and refused where it is a link or not a directory, and made where
/// it is missing and `making` says so. Modes and whose a directory is are
/// not asked here.
fn walked(
    directory: &Directory,
    path: &Below,
    making: Option<Kept>,
    calls: &Calls<'_>,
) -> Result<PathBuf, FilesError> {
    stepped(directory, Place::Below(path), path.parents(), making, calls)
}

/// Whether the platform reads `name` as one step down and nothing else:
/// not a drive, as Windows reads `C:`, not a drive and a name, as it reads
/// `C:x`, and not two steps, as it reads `a\b`. On a platform that is not
/// Unix it is also a name Windows takes as a file's, as [`named`] says.
pub(crate) fn plain(name: &str) -> bool {
    let mut read = Path::new(name).components();
    let one = matches!(read.next(), Some(Component::Normal(step)) if step == name);
    one && read.next().is_none() && (cfg!(unix) || named(name))
}

/// Whether Windows takes `name` as the name of a file. It reads a `:` as
/// what parts a file from a stream of it, so `kept.json:hidden` is kept
/// where no listing names it and `kept.json::$DATA` is `kept.json`. It
/// opens a device in place of a file named as one in any directory, as
/// `NUL`, `COM1` and `con.txt` are. And it drops a `.` or a space that
/// ends a name, so `kept.json.` is `kept.json`. None of those is one name
/// below its directory, and a path whose `\` parts it holds none of them.
fn named(name: &str) -> bool {
    Below::with(name, Separators::Both).is_ok_and(|read| read.as_str() == name)
}

/// The directory `names` lead to from the root, as [`walked`] reaches one,
/// a refusal said of `place`.
fn stepped(
    directory: &Directory,
    place: Place<'_>,
    names: &[String],
    making: Option<Kept>,
    calls: &Calls<'_>,
) -> Result<PathBuf, FilesError> {
    // A path is checked as it is made, and held again here to what the
    // platform reads of it: a name the platform reads as a drive, as two
    // steps or as none is never joined to the root.
    if !place.segments().iter().all(|name| (calls.plain)(name)) {
        return Err(FilesError::at(
            FilesErrorKind::Escaped,
            place,
            "a segment is not one name below its directory",
        ));
    }
    let mut here = directory.root().to_path_buf();
    match std::fs::metadata(&here) {
        Ok(root) if root.is_dir() => {}
        Ok(_) => {
            return Err(FilesError::at(
                FilesErrorKind::Escaped,
                place,
                "its root is not a directory",
            ));
        }
        Err(error) => return Err(io(place, &error)),
    }
    for name in names {
        here.push(name);
        match (calls.look)(&here) {
            Ok(looked) if looked.is_dir() => {}
            Ok(_) => {
                return Err(FilesError::at(
                    FilesErrorKind::Escaped,
                    place,
                    "a link or something other than a directory stands on the way",
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => match making {
                Some(kept) if kept.makes() => match (calls.make)(&here) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                        return Err(FilesError::at(
                            FilesErrorKind::Escaped,
                            place,
                            "something was put on the way as it was made",
                        ));
                    }
                    Err(error) => return Err(io(place, &error)),
                },
                _ => return Err(io(place, &error)),
            },
            Err(error) => return Err(io(place, &error)),
        }
    }
    Ok(here)
}

/// The refusal of a step on the way to `place`, in the platform's words.
fn io(place: Place<'_>, error: &std::io::Error) -> FilesError {
    let reason = if error.kind() == ErrorKind::NotFound {
        FilesErrorKind::Absent
    } else {
        FilesErrorKind::Refused
    };
    FilesError::at(reason, place, error)
}

#[cfg(test)]
mod tests;
