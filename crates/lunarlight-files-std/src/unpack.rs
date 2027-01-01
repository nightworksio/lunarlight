//! A tar archive unpacked below the directory, entry by entry.

use std::fmt;

use lunarlight_files::{Below, FilesError, Kept, Names, Place, Reading, Separators};
use lunarlight_tar::{Entry, EntryKind, Limits};

use crate::Directory;

/// The bits of a mode that let a file be read, by its owner, its group and
/// anybody.
const READ: u32 = 0o444;

/// What an archive within the limits of tar takes for each entry beside
/// what the entry holds: its header and one of pax's before it, and the
/// fill of the last block of each.
const PER_ENTRY: u64 = 2048;

/// What an archive ends with at most: the blocks of NULs that fill the
/// last record GNU tar writes.
const END: u64 = 10_240;

/// The bits of a mode that let a file be run.
const RUN: u32 = 0o111;

/// What parts the segments of an archive's path: `/` alone on Unix, where
/// any other character is part of a name.
#[cfg(unix)]
const SEPARATORS: Separators = Separators::Slash;

/// What parts the segments of an archive's path: `/` and `\`, as Windows
/// reads a path, so each segment is a name Windows takes as a file's
/// whatever names are asked for.
#[cfg(not(unix))]
const SEPARATORS: Separators = Separators::Both;

/// How an archive is unpacked: within which limits it is read, what its
/// files and directories are made as, and what is done with a name that is
/// taken and with an entry that is neither a file nor a directory.
///
/// As [`Unpack::new`] makes it, an archive is plain tar, read within the
/// limits of `lunarlight-tar`. Its names are held to
/// [`Names::Everywhere`], since an archive's names are a stranger's on
/// every platform. Its files
/// are made as [`Kept::SHARED`] says and only where nothing stands, and
/// an archive that holds a link, a device or a pipe is refused before
/// anything is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unpack {
    limits: Limits,
    kept: Kept,
    names: Names,
    replaces: bool,
    passes: bool,
    strips: usize,
    runs: bool,
    gzip: Option<lunarlight_gzip::Limits>,
}

impl Unpack {
    /// An archive unpacked as the type says.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
            kept: Kept::SHARED,
            names: Names::Everywhere,
            replaces: false,
            passes: false,
            strips: 0,
            runs: true,
            gzip: None,
        }
    }

    /// The same, with the archive read within `limits`: how many entries
    /// it holds, how large one is and all are together, and how long and
    /// how deep a path is.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The same, with every file and directory made as `kept` says. The
    /// modes an archive names are a stranger's, and none is taken from it
    /// but whether a file is run, as [`Unpack::executables`] says.
    #[must_use]
    pub const fn kept(self, kept: Kept) -> Self {
        Self { kept, ..self }
    }

    /// The same, with every segment of a path held to `names`.
    ///
    /// Unless the caller says otherwise that is [`Names::Everywhere`]:
    /// a name every platform takes, in any script. An entry named `CON`,
    /// `a.` or `C:x`, which Windows reads as a device, another name or a
    /// place on a drive, is refused before anything is made, on every
    /// platform, so that what is unpacked here can be copied anywhere.
    /// So is one with a control character, or with a character that
    /// turns the direction a name is shown in.
    ///
    /// [`Names::Portable`] is stricter: printable ASCII alone, for what
    /// is unpacked to be checked in or sent on as it is.
    ///
    /// [`Names::Any`] takes any name the platform does. On Unix that is
    /// every name. On any other platform it is still every name Windows
    /// takes as a file's and no other: no drive, no `:`, no device and
    /// none that ends in `.` or a space.
    #[must_use]
    pub const fn names(self, names: Names) -> Self {
        Self { names, ..self }
    }

    /// The same, writing a file over whatever stands at its name where
    /// `replaces` says so. Unless it does, a file is made only where
    /// nothing stands, and the first name that is taken ends the
    /// unpacking: an archive unpacked into a directory that holds files
    /// changes none of them, and an archive that names one path twice is
    /// refused at the second.
    ///
    /// Two names that the disk holds to be one file are one path named
    /// twice: `Readme` and `README` where it tells no case apart, or an
    /// accent written in one letter and in two where it tells those as
    /// one. No name is folded to find them. The file is made by a call
    /// that makes it only where the disk has none, so the disk itself
    /// refuses the second, as [`UnpackError::Taken`]. Where `replaces`
    /// says so, the second is written over the first, as it is for one
    /// path named twice.
    #[must_use]
    pub const fn replacing(self, replaces: bool) -> Self {
        Self { replaces, ..self }
    }

    /// The same, passing over a link, a device and a pipe where `passes`
    /// says so, and telling each in [`Unpacked::passed_over`]. Unless it
    /// does, an archive that holds one is refused before anything is
    /// made: a program that expected a link finds no file there, and that
    /// is the caller's to decide on. Neither way is one made.
    #[must_use]
    pub const fn passing_over_others(self, passes: bool) -> Self {
        Self { passes, ..self }
    }

    /// The same, with the first `strips` segments of every path left out,
    /// as an archive of a release holds everything below one directory
    /// named after it. A directory with no segment left is the place
    /// unpacked into; any other entry with none left is passed over and
    /// told in [`Unpacked::passed_over`].
    #[must_use]
    pub const fn stripping(self, strips: usize) -> Self {
        Self { strips, ..self }
    }

    /// The same, making a file the archive says is run one that is run
    /// where `runs` says so, which it does unless the caller says
    /// otherwise: by whoever may read it as [`Unpack::kept`] makes it, so a
    /// file kept for its owner alone is run by its owner alone. No other
    /// bit of an archive's mode is taken, its setuid bit least of all.
    #[must_use]
    pub const fn executables(self, runs: bool) -> Self {
        Self { runs, ..self }
    }

    /// The same, with the bytes read as gzip first, within `limits`, and
    /// what they hold read as the tar archive: a `.tar.gz` unpacked in
    /// one call.
    ///
    /// No more is read out of the gzip than `limits` let through, nor
    /// than an archive within the tar limits takes: the bytes its entries
    /// may hold together, two headers and their fill for each entry it
    /// may have, and its end. So the tar limits bound what is inflated
    /// before tar reads a byte of it, and hold again as it is read.
    #[must_use]
    pub const fn gzipped(self, limits: lunarlight_gzip::Limits) -> Self {
        Self {
            gzip: Some(limits),
            ..self
        }
    }

    /// The limits gzip is read within: `gzip`'s, with no more bytes read
    /// out than an archive within the tar limits takes.
    fn inflating(self, gzip: lunarlight_gzip::Limits) -> lunarlight_gzip::Limits {
        let entries = u64::try_from(self.limits.most_entries()).unwrap_or(u64::MAX);
        let room = self
            .limits
            .most_total_bytes()
            .saturating_add(entries.saturating_mul(PER_ENTRY))
            .saturating_add(END);
        gzip.output_bytes(gzip.most_output_bytes().min(room))
    }

    /// How a path is read: by the names asked for, and on a platform that
    /// is not Unix by what Windows takes as a file's name whatever is
    /// asked for.
    fn reading(self) -> Reading {
        Reading::new().names(self.names).separators(SEPARATORS)
    }

    /// What a file the archive gives `mode` is made as.
    fn file(self, mode: u32) -> Kept {
        if !self.runs || mode & RUN == 0 {
            return self.kept;
        }
        let own = self.kept.file_mode();
        // A read bit stands two places above the run bit of the same
        // reader, so a quarter of the read bits is their run bits.
        self.kept.with_file_mode(own | ((own & READ) / 4))
    }
}

impl Default for Unpack {
    fn default() -> Self {
        Self::new()
    }
}

/// An entry of an archive that was not made: a link, a device or a pipe,
/// or an entry with no segment left of its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    path: String,
    kind: EntryKind,
}

impl PassedOver {
    /// Its path, as the archive names it.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.kind
    }
}

/// What unpacking an archive made, each in the order of the archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Unpacked {
    files: Vec<Below>,
    directories: Vec<Below>,
    passed_over: Vec<PassedOver>,
}

impl Unpacked {
    /// The files that were written.
    #[must_use]
    pub fn files(&self) -> &[Below] {
        &self.files
    }

    /// The directories the archive names, each made or already there.
    #[must_use]
    pub fn directories(&self) -> &[Below] {
        &self.directories
    }

    /// The entries that were not made.
    #[must_use]
    pub fn passed_over(&self) -> &[PassedOver] {
        &self.passed_over
    }
}

/// Why an archive was not unpacked, or not all of it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnpackError {
    /// The bytes are not gzip that is read, where gzip was asked for.
    /// Nothing was made.
    Gzip(lunarlight_gzip::Error),
    /// The archive is not one that is read. Nothing was made.
    Archive(lunarlight_tar::Error),
    /// The archive holds a link, a device or a pipe, and none is passed
    /// over. Nothing was made.
    Other {
        /// The entry's path, as the archive names it.
        path: String,
        /// What the entry is.
        kind: EntryKind,
    },
    /// A path is not one the names asked for take. Nothing was made.
    Name {
        /// The entry's path, as the archive names it.
        path: String,
        /// Why it is refused.
        error: lunarlight_files::Error,
    },
    /// Something stands where a file was to be made, and is left as it
    /// is. What was made before it stays.
    Taken(Below),
    /// The file system refused a file or a directory. What was made before
    /// it stays.
    Files(FilesError),
}

impl UnpackError {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Gzip(_) => "gzip",
            Self::Archive(_) => "archive",
            Self::Other { .. } => "other",
            Self::Name { .. } => "name",
            Self::Taken(_) => "taken",
            Self::Files(_) => "files",
        }
    }
}

impl fmt::Display for UnpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gzip(error) => write!(f, "the archive is not read out of gzip: {error}"),
            Self::Archive(error) => write!(f, "the archive is not read: {error}"),
            Self::Other { path, kind } => write!(
                f,
                "`{path}` is a {}, which is neither a file nor a directory",
                kind.name()
            ),
            Self::Name { path, error } => write!(f, "`{path}` is not unpacked: {error}"),
            Self::Taken(path) => write!(f, "something stands at `{path}`"),
            Self::Files(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for UnpackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Gzip(error) => Some(error),
            Self::Archive(error) => Some(error),
            Self::Name { error, .. } => Some(error),
            Self::Files(error) => Some(error),
            Self::Other { .. } | Self::Taken(_) => None,
        }
    }
}

impl From<lunarlight_tar::Error> for UnpackError {
    fn from(error: lunarlight_tar::Error) -> Self {
        Self::Archive(error)
    }
}

impl From<lunarlight_gzip::Error> for UnpackError {
    fn from(error: lunarlight_gzip::Error) -> Self {
        Self::Gzip(error)
    }
}

impl From<FilesError> for UnpackError {
    fn from(error: FilesError) -> Self {
        Self::Files(error)
    }
}

/// What is made for one entry.
enum Step<'a> {
    Directory(Below),
    File(Below, &'a [u8], Kept),
}

/// What is made for each entry of an archive, worked out before any of it
/// is, so that an archive refused for one entry leaves nothing of the
/// others.
fn plan<'a>(
    entries: &[Entry<'a>],
    into: Place<'_>,
    how: Unpack,
) -> Result<(Vec<Step<'a>>, Vec<PassedOver>), UnpackError> {
    let mut steps = Vec::new();
    let mut passed_over = Vec::new();
    for entry in entries {
        // Every name is text: the archive was read so.
        let path = entry.path().unwrap_or_default();
        let kind = entry.kind();
        let made = matches!(kind, EntryKind::File | EntryKind::Directory);
        if !made && !how.passes {
            return Err(UnpackError::Other {
                path: path.to_owned(),
                kind,
            });
        }
        let left: Vec<&str> = path.split('/').skip(how.strips).collect();
        if left.is_empty() && kind == EntryKind::Directory {
            continue;
        }
        if left.is_empty() || !made {
            passed_over.push(PassedOver {
                path: path.to_owned(),
                kind,
            });
            continue;
        }
        let mut segments: Vec<&str> = into.segments().iter().map(String::as_str).collect();
        segments.extend(left);
        let at =
            Below::with(&segments.join("/"), how.reading()).map_err(|error| UnpackError::Name {
                path: path.to_owned(),
                error,
            })?;
        steps.push(if kind == EntryKind::Directory {
            Step::Directory(at)
        } else {
            Step::File(at, entry.bytes(), how.file(entry.mode()))
        });
    }
    Ok((steps, passed_over))
}

impl Directory {
    /// Unpacks the tar archive `archive` below `into`, on this thread, and
    /// answers what it made.
    ///
    /// The archive is read whole first, by `lunarlight-tar` and within the
    /// limits `how` names: one with a path that leaves its directory, a
    /// header that does not hold, a size it does not have or more than a
    /// limit lets through is refused before anything is made, and so is one
    /// with a link, a device or a pipe unless `how` passes those over.
    ///
    /// Then each entry is made in the archive's order, through the calls
    /// every write here goes through, so no step on the way is a link: a
    /// directory as [`Files::make_directory`](lunarlight_files::Files::make_directory)
    /// makes one, and a file as [`Files::create`](lunarlight_files::Files::create)
    /// makes one, whole or not at all and only where nothing stands, or as
    /// [`Files::write`](lunarlight_files::Files::write) does where `how`
    /// replaces. No link is made and none is followed.
    ///
    /// Unpacking stops at the first entry that is refused, and what was
    /// made before it stays. A caller that wants all of an archive or none
    /// unpacks into a directory of its own and moves that into place.
    ///
    /// The bytes are a tar archive's, or gzip that holds one where `how`
    /// says so, read out within bounds before tar reads it.
    ///
    /// Every path is held to the names `how` asks for, ones every
    /// platform takes unless it says otherwise, before anything is made.
    ///
    /// # Errors
    ///
    /// As [`UnpackError`] says, each kind with whether anything was made.
    pub fn unpack(
        &self,
        archive: &[u8],
        into: Place<'_>,
        how: Unpack,
    ) -> Result<Unpacked, UnpackError> {
        let inflated;
        let archive = match how.gzip {
            Some(limits) => {
                inflated = lunarlight_gzip::read(archive, how.inflating(limits))?;
                inflated.as_slice()
            }
            None => archive,
        };
        // No path names what is no text, whatever the limits let through.
        let limits = how
            .limits
            .names(lunarlight_tar::Names::Text)
            .others(lunarlight_tar::Others::Told);
        let entries = lunarlight_tar::read(archive, limits)?;
        let (steps, passed_over) = plan(&entries, into, how)?;
        let mut unpacked = Unpacked {
            passed_over,
            ..Unpacked::default()
        };
        for step in steps {
            match step {
                Step::Directory(at) => {
                    self.make_directory_blocking(&at, how.kept)?;
                    unpacked.directories.push(at);
                }
                Step::File(at, bytes, kept) => {
                    if how.replaces {
                        self.write_blocking(&at, bytes, kept)?;
                    } else if !self.create_blocking(&at, bytes, kept)? {
                        return Err(UnpackError::Taken(at));
                    }
                    unpacked.files.push(at);
                }
            }
        }
        Ok(unpacked)
    }
}

#[cfg(test)]
mod tests;
