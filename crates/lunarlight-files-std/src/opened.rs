//! A file read a piece at a time through the handle it was opened by, and
//! which version of it that is.

use std::fmt;
use std::fs::{File, Metadata};
use std::future::{Future, ready};
use std::io::{Read as _, Seek as _, SeekFrom};
use std::time::UNIX_EPOCH;

use lunarlight_crypto::Digest;
use lunarlight_files::{
    Below, DynOpened, FilesError, FilesErrorKind, Opened, OpenedFiles, Version,
};

use crate::{Directory, failed, platform};

/// How many bytes of a file are read at once: enough that a disk is asked
/// seldom, and few enough that many files are read at once.
const PIECE: u64 = 256 << 10;

/// The version `looked` says the file at `path` is.
///
/// Its tag is made of when it was last written, as finely as the file system
/// keeps it, of its length and, on Unix, of its number on the disk: a file
/// system's clock may stand still for some milliseconds, and two files that
/// landed one after the other in that time are two versions all the same. It
/// is a digest of them, as nobody is to read the number in it, and says
/// nothing of where the file is.
fn version(path: &Below, looked: &Metadata) -> Result<Version, FilesError> {
    let untold = |error| failed(FilesErrorKind::Unsupported, path, error);
    let at = looked.modified().map_err(untold)?;
    let (before, since) = match at.duration_since(UNIX_EPOCH) {
        Ok(since) => ("", since),
        Err(before) => ("-", before.duration()),
    };
    let length = looked.len();
    Ok(Version {
        length,
        tag: tag(&format!(
            "{before}{}.{length}.{}",
            since.as_nanos(),
            NUMBER(looked)
        )),
        modified: Some(at),
    })
}

/// The tag of what `told` says of a file.
fn tag(told: &str) -> String {
    format!("\"{}\"", Digest::of(told).half_hex())
}

/// The number a file has on the disk, which no other has while it is there.
#[cfg(unix)]
const NUMBER: fn(&Metadata) -> u64 = <Metadata as std::os::unix::fs::MetadataExt>::ino;

/// The number of every file, where the standard library does not tell one: its
/// version is known by its time and its length.
#[cfg(not(unix))]
const NUMBER: fn(&Metadata) -> u64 = |_| 0;

/// A file of a [`Directory`] being read, which [`Directory::open_blocking`]
/// opened, held open until it is let go of.
///
/// Another file moved in its place, as every write here moves one, changes
/// nothing for it: it reads the old one to its end. One written over where it
/// stands, as another program may, is told by when it was last written, as
/// finely as the file system keeps that, and by its length. On Windows those two
/// are all that tells one version from another, so two files of one length that
/// landed in one tick of the file system's clock have one tag.
pub struct OpenedFile {
    path: Below,
    file: File,
    version: Version,
}

impl fmt::Debug for OpenedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenedFile")
            .field("path", &self.path)
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl OpenedFile {
    /// The path it was opened at.
    #[must_use]
    pub const fn path(&self) -> &Below {
        &self.path
    }

    /// Which version it is, as [`Opened::version`] says.
    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    /// What [`Opened::read`] answers, on this thread: 256 KiB at once.
    ///
    /// # Errors
    ///
    /// As [`Opened::read`] says.
    pub fn read_blocking(&mut self, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
        let refused = |error| failed(FilesErrorKind::Refused, &self.path, error);
        let length = self.version.holds(first, most).min(PIECE);
        let mut piece = Vec::new();
        self.file.seek(SeekFrom::Start(first)).map_err(refused)?;
        let mut left = (&self.file).take(length);
        left.read_to_end(&mut piece).map_err(refused)?;
        // It is looked at after the bytes were read, so whatever was written
        // before they were is seen.
        let looked = self.file.metadata().map_err(refused)?;
        let whole = u64::try_from(piece.len()) == Ok(length);
        if !whole || version(&self.path, &looked)? != self.version {
            return Err(failed(FilesErrorKind::Changed, &self.path, ""));
        }
        Ok(piece)
    }
}

impl Opened for OpenedFile {
    fn version(&self) -> Version {
        self.version.clone()
    }

    fn read(
        &mut self,
        first: u64,
        most: u64,
    ) -> impl Future<Output = Result<Vec<u8>, FilesError>> + Send {
        ready(self.read_blocking(first, most))
    }
}

impl Directory {
    /// What [`OpenedFiles::open`] does, on this thread. The file is reached as
    /// [`Files::read`](lunarlight_files::Files::read) reaches it, so what that
    /// refuses, a link, a pipe or a file with more than one name, is not
    /// opened.
    ///
    /// # Errors
    ///
    /// As [`OpenedFiles::open`] says, and [`FilesErrorKind::Unsupported`] where
    /// the platform does not tell when a file was last written.
    pub fn open_blocking(&self, path: &Below) -> Result<Option<OpenedFile>, FilesError> {
        let Some(file) = platform::open(self, path, &|| ())? else {
            return Ok(None);
        };
        let looked = file.metadata();
        let looked = looked.map_err(|error| failed(FilesErrorKind::Refused, path, error))?;
        Ok(Some(OpenedFile {
            path: path.clone(),
            version: version(path, &looked)?,
            file,
        }))
    }
}

impl OpenedFiles for Directory {
    fn open(
        &self,
        path: &Below,
    ) -> impl Future<Output = Result<Option<Box<dyn DynOpened>>, FilesError>> + Send {
        let opened = self.open_blocking(path);
        ready(opened.map(|opened| opened.map(|file| Box::new(file) as Box<dyn DynOpened>)))
    }
}

#[cfg(test)]
mod tests;
