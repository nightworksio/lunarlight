//! The files below a directory where there is no flag that refuses a link on
//! the way: each step is looked at first and refused where it is a link.
//!
//! A link put on the way between the look and the step is not seen. On
//! Windows the file a read opens is opened as the link itself where one
//! stands at its name, and refused, so the last step has no such moment.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept};

use crate::{ATTEMPTS, Directory, failed, larger, staging};

/// What Windows is asked to open a name as the link standing at it, rather
/// than what the link points at: `FILE_FLAG_OPEN_REPARSE_POINT`.
#[cfg(windows)]
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// What `path` holds below `directory`, as `Files::read` says, with
/// `meanwhile` run between reaching its directory and opening it.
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
    let at = here.join(path.name());
    match std::fs::symlink_metadata(&at) {
        Ok(looked) if !looked.is_file() => {
            return Err(failed(
                FilesErrorKind::Escaped,
                path,
                "it is not a plain file",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(FilesErrorKind::Refused, path, error)),
    }
    let file = match unfollowed().open(&at) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(FilesErrorKind::Refused, path, error)),
    };
    let opened = file
        .metadata()
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))?;
    if !opened.is_file() || opened.file_type().is_symlink() {
        return Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it is not a plain file",
        ));
    }
    // The size the file says it has is a promise nobody keeps: it is read
    // one byte past the bound at most, and refused.
    let mut held = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut held)
        .map_err(|error| failed(FilesErrorKind::Refused, path, error))?;
    if larger(held.len(), most) {
        return Err(FilesError::too_large(path, most));
    }
    Ok(Some(held))
}

/// How a file is opened to be read: on Windows as the link itself where one
/// stands at its name.
fn unfollowed() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, OPEN_REPARSE_POINT);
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
    let here = walked(directory, path, Some(kept))?;
    meanwhile();
    let (staged, mut file) = created(&here, path)?;
    let written = file
        .write_all(contents)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            std::fs::rename(&staged, here.join(path.name()))
        });
    written.map_err(|error| {
        // The write's own error is the one to report.
        let _ = std::fs::remove_file(&staged);
        failed(FilesErrorKind::Refused, path, error)
    })
}

/// The file `path` is written to first, made new under a hidden name in
/// `here`, and where it is.
fn created(here: &Path, path: &Below) -> Result<(PathBuf, File), FilesError> {
    let mut attempt = 0;
    loop {
        let staged = here.join(staging(path.name()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)
        {
            Ok(file) => return Ok((staged, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists && attempt < ATTEMPTS => {
                attempt = attempt.saturating_add(1);
            }
            Err(error) => return Err(failed(FilesErrorKind::Refused, path, error)),
        }
    }
}

/// Takes away the file `path` below `directory`, as `Files::remove` says.
pub(crate) fn remove(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None))? else {
        return Ok(false);
    };
    meanwhile();
    match std::fs::remove_file(here.join(path.name())) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(failed(FilesErrorKind::Refused, path, error)),
    }
}

/// The directory a read or a removal reached, or nothing where a step on
/// the way is not there.
fn found(walked: Result<PathBuf, FilesError>) -> Result<Option<PathBuf>, FilesError> {
    match walked {
        Ok(here) => Ok(Some(here)),
        Err(error) if error.reason() == FilesErrorKind::Absent => Ok(None),
        Err(error) => Err(error),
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
) -> Result<PathBuf, FilesError> {
    let mut here = directory.root().to_path_buf();
    match std::fs::metadata(&here) {
        Ok(root) if root.is_dir() => {}
        Ok(_) => {
            return Err(failed(
                FilesErrorKind::Escaped,
                path,
                "its root is not a directory",
            ));
        }
        Err(error) => return Err(io(path, &error)),
    }
    for name in path.parents() {
        here.push(name);
        match std::fs::symlink_metadata(&here) {
            Ok(looked) if looked.is_dir() => {}
            Ok(_) => {
                return Err(failed(
                    FilesErrorKind::Escaped,
                    path,
                    "a link or something other than a directory stands on the way",
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => match making {
                Some(kept) if kept.makes() => match std::fs::create_dir(&here) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                        return Err(failed(
                            FilesErrorKind::Escaped,
                            path,
                            "something was put on the way as it was made",
                        ));
                    }
                    Err(error) => return Err(io(path, &error)),
                },
                _ => return Err(io(path, &error)),
            },
            Err(error) => return Err(io(path, &error)),
        }
    }
    Ok(here)
}

/// The refusal of a step on the way to `path`, in the platform's words.
fn io(path: &Below, error: &std::io::Error) -> FilesError {
    let reason = if error.kind() == ErrorKind::NotFound {
        FilesErrorKind::Absent
    } else {
        FilesErrorKind::Refused
    };
    failed(reason, path, error)
}
