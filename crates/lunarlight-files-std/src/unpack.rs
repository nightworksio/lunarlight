//! A tar archive unpacked below the directory, entry by entry.

use std::fmt;

use lunarlight_files::{Below, FilesError, Kept, Names, Place, Reading, Separators};
use lunarlight_tar::{EntryKind, Limits, Others, Part};

use crate::Directory;
use crate::aside::Aside;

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

/// How many bytes of gzip are read out at once, 16 KiB, so that what they hold is
/// never much in memory, however large a piece the caller hands over.
const PIECE: usize = 16_384;

/// The bits of a mode that let a file be run.
const RUN: u32 = 0o111;

/// What parts the segments of an archive's path: `/` alone on Unix, where
/// any other character is part of a name.
#[cfg(unix)]
pub(crate) const SEPARATORS: Separators = Separators::Slash;

/// What parts the segments of an archive's path: `/` and `\`, as Windows
/// reads a path, so each segment is a name Windows takes as a file's
/// whatever names are asked for.
#[cfg(not(unix))]
pub(crate) const SEPARATORS: Separators = Separators::Both;

/// What of an archive's modes is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modes {
    /// Nothing.
    Kept,
    /// Whether a file is run.
    Runs,
    /// Every permission bit, of files and directories.
    Permissions,
}

/// What an archive says of an entry that is given to what is made of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Restores {
    pub(crate) owners: bool,
    pub(crate) times: bool,
}

/// What is done with an entry whose name is no text, as a name on a Unix disk
/// need not be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NoTextNames {
    /// It refuses the archive.
    #[default]
    Refused,
    /// It is passed over, and told in [`Unpacked::passed_over`].
    PassedOver,
    /// It is made under the bytes it has, and told in [`Unpacked::no_text`].
    /// A platform whose names are text refuses the archive, as
    /// [`UnpackError::NoText`].
    Made,
}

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
    pub(crate) limits: Limits,
    pub(crate) kept: Kept,
    pub(crate) names: Names,
    pub(crate) no_text: NoTextNames,
    pub(crate) replaces: bool,
    pub(crate) passes: bool,
    pub(crate) strips: usize,
    pub(crate) modes: Modes,
    pub(crate) restores: Restores,
    pub(crate) gzip: Option<lunarlight_gzip::Limits>,
}

impl Unpack {
    /// An archive unpacked as the type says.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
            kept: Kept::SHARED,
            names: Names::Everywhere,
            no_text: NoTextNames::Refused,
            replaces: false,
            passes: false,
            strips: 0,
            modes: Modes::Runs,
            restores: Restores {
                owners: false,
                times: false,
            },
            gzip: None,
        }
    }

    /// The same, with the archive read within `limits`: how many entries
    /// it holds, how large one is and all are together, and how long and
    /// how deep a path is.
    ///
    /// What they say of names and of entries that are neither a file nor a
    /// directory is not read: [`no_text`](Self::no_text) and
    /// [`passing_over_others`](Self::passing_over_others) say it here.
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

    /// The same, doing what `no_text` says with an entry whose name is no
    /// text. One that is made is held to every rule of a name that
    /// [`names`](Self::names) asks for, each byte that is no text read as a
    /// `_`.
    #[must_use]
    pub const fn no_text(self, no_text: NoTextNames) -> Self {
        Self { no_text, ..self }
    }

    /// The same, writing a file over whatever stands at its name where
    /// `replaces` says so. Unless it does, a file is made only where
    /// nothing stands, and the first name that is taken ends the
    /// unpacking with nothing made: an archive unpacked into a directory that
    /// holds files changes none of them, and an archive that names one path twice is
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
    ///
    /// A file that went over another is not put back where a later step is
    /// refused.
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
        let modes = if runs { Modes::Runs } else { Modes::Kept };
        Self { modes, ..self }
    }

    /// The same, giving each file and each directory the archive names the
    /// permission bits it says, where `taken` says so, whatever
    /// [`kept`](Self::kept) and the umask say: for an archive of the caller's
    /// own, as a backup. The set-user, set-group and sticky bits are taken
    /// from no archive.
    ///
    /// A directory the archive does not name is made as `kept` says, and one
    /// that was there keeps its mode. Where `taken` is `false`, whether a file
    /// is run is taken, as it is unless the caller says otherwise.
    #[must_use]
    pub const fn permissions(self, taken: bool) -> Self {
        let modes = if taken {
            Modes::Permissions
        } else {
            Modes::Runs
        };
        Self { modes, ..self }
    }

    /// The same, giving each file and each directory the archive names to the
    /// person and the group it says, by their numbers, where `given` says so:
    /// by its own handle, before it is at its place.
    ///
    /// Root alone gives anything away. To any other program it makes no
    /// difference, and what is made is its own, as it is on a platform that
    /// numbers nobody. An entry that says no number is left its maker's. So is
    /// a directory that was there left whose it was.
    #[must_use]
    pub const fn owners(self, given: bool) -> Self {
        let restores = Restores {
            owners: given,
            ..self.restores
        };
        Self { restores, ..self }
    }

    /// The same, giving each file and each directory the archive names the
    /// time it says it was last changed, where `given` says so. An entry that
    /// says none keeps that of its making, and a directory that was there its
    /// own.
    #[must_use]
    pub const fn times(self, given: bool) -> Self {
        let restores = Restores {
            times: given,
            ..self.restores
        };
        Self { restores, ..self }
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
    pub(crate) fn reading(self) -> Reading {
        Reading::new().names(self.names).separators(SEPARATORS)
    }

    /// The limits tar is read within: those asked for, each entry told that is
    /// passed over or refused here by its name.
    fn reads(self) -> Limits {
        let names = if self.no_text == NoTextNames::Refused {
            lunarlight_tar::Names::Text
        } else {
            lunarlight_tar::Names::Bytes
        };
        self.limits.names(names).others(Others::Told)
    }

    /// What is made on the way to an entry is made as: aside, where every
    /// directory on the way is made.
    pub(crate) fn keeps(self) -> Kept {
        self.kept.making(true)
    }

    /// What a file the archive gives `mode` is made as.
    pub(crate) fn file(self, mode: u32) -> Kept {
        let kept = self.keeps();
        match self.modes {
            // Of a mode `Kept` holds the permission bits alone.
            Modes::Permissions => kept.with_file_mode(mode).narrowed_by_umask(false),
            Modes::Runs if mode & RUN != 0 => {
                let own = kept.file_mode();
                // A read bit stands two places above the run bit of the same
                // reader, so a quarter of the read bits is their run bits.
                kept.with_file_mode(own | ((own & READ) / 4))
            }
            Modes::Runs | Modes::Kept => kept,
        }
    }

    /// What a directory the archive gives `mode` is made as.
    pub(crate) fn directory(self, mode: u32) -> Kept {
        let kept = self.keeps();
        if self.modes == Modes::Permissions {
            kept.with_directory_mode(mode).narrowed_by_umask(false)
        } else {
            kept
        }
    }
}

impl Default for Unpack {
    fn default() -> Self {
        Self::new()
    }
}

/// An entry of an archive that was not made: a link, a device, a pipe or
/// another that is not read, one whose name is no text, or one with no segment
/// left of its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub(crate) path: Vec<u8>,
    pub(crate) kind: EntryKind,
}

impl PassedOver {
    /// Its path, as the archive names it; nothing where that is no text.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        str::from_utf8(&self.path).ok()
    }

    /// The bytes of its path, as the archive names it.
    #[must_use]
    pub fn path_bytes(&self) -> &[u8] {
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
    pub(crate) files: Vec<Below>,
    pub(crate) directories: Vec<Below>,
    pub(crate) no_text: Vec<Vec<u8>>,
    pub(crate) passed_over: Vec<PassedOver>,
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

    /// The files and the directories whose path is no text, by its bytes, each
    /// below the root as the others are.
    #[must_use]
    pub fn no_text(&self) -> &[Vec<u8>] {
        &self.no_text
    }

    /// The entries that were not made.
    #[must_use]
    pub fn passed_over(&self) -> &[PassedOver] {
        &self.passed_over
    }
}

/// Why an archive was not unpacked.
///
/// Nothing of it is at its place then, but where [`Files`](Self::Files) is of
/// the kind [`Unflushed`](lunarlight_files::FilesErrorKind::Unflushed): all of
/// it is, and may not survive a power cut.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnpackError {
    /// The bytes are not gzip that is read, where gzip was asked for.
    Gzip(lunarlight_gzip::Error),
    /// The archive is not one that is read.
    Archive(lunarlight_tar::Error),
    /// The archive holds a link, a device, a pipe or another entry that is
    /// neither a file nor a directory, and none is passed over.
    Other {
        /// The entry's path, as the archive names it.
        path: String,
        /// What the entry is.
        kind: EntryKind,
    },
    /// A path is not one the names asked for take.
    Name {
        /// The entry's path, as the archive names it.
        path: String,
        /// Why it is refused.
        error: lunarlight_files::Error,
    },
    /// A path is no text, and was to be made on a platform whose names are.
    NoText {
        /// The entry's path, with a U+FFFD for what is no text.
        path: String,
    },
    /// Something stands where a file was to be made, and is left as it
    /// is.
    Taken(Below),
    /// The file system refused a file or a directory.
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
            Self::NoText { .. } => "no_text",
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
            Self::NoText { path } => {
                write!(f, "`{path}` is no text, as every name here is")
            }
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
            Self::Other { .. } | Self::NoText { .. } | Self::Taken(_) => None,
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

/// An archive unpacked as it arrives, which
/// [`Directory::unpacking`] begins: bytes go in by [`push`](Self::push), and
/// [`finish`](Self::finish) puts what they held in its place.
///
/// Let go of before that, it leaves nothing.
pub struct Unpacking {
    gzip: Option<lunarlight_gzip::Unpacker>,
    tar: lunarlight_tar::Unpacker,
    aside: Aside,
    /// What was refused, which is refused again.
    refused: Option<UnpackError>,
}

/// Nothing of the archive is shown.
impl fmt::Debug for Unpacking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unpacking")
            .field("tar", &self.tar)
            .field("refused", &self.refused.is_some())
            .finish_non_exhaustive()
    }
}

/// Makes what the next `bytes` of an archive hold, `aside`.
fn read(
    tar: &mut lunarlight_tar::Unpacker,
    aside: &mut Aside,
    bytes: &[u8],
) -> Result<(), UnpackError> {
    for part in tar.push(bytes)? {
        match part {
            Part::Entry(head) => aside.entry(&head)?,
            Part::Bytes(bytes) => aside.bytes(bytes)?,
        }
    }
    Ok(())
}

impl Unpacking {
    /// Takes the next `piece` of the archive, of any length, and makes aside
    /// what it holds the whole of.
    ///
    /// # Errors
    ///
    /// As [`Directory::unpack`] refuses the archive, with nothing left of it,
    /// and that again for every call after. What stands in the way at its place
    /// is told by [`finish`](Self::finish).
    pub fn push(&mut self, piece: &[u8]) -> Result<(), UnpackError> {
        if let Some(error) = &self.refused {
            return Err(error.clone());
        }
        let taken = self.taken(piece);
        if let Err(error) = &taken {
            self.refused = Some(error.clone());
            self.aside.given_up();
        }
        taken
    }

    fn taken(&mut self, piece: &[u8]) -> Result<(), UnpackError> {
        let Some(gzip) = &mut self.gzip else {
            return read(&mut self.tar, &mut self.aside, piece);
        };
        for piece in piece.chunks(PIECE) {
            let held = gzip.push(piece)?;
            read(&mut self.tar, &mut self.aside, &held)?;
        }
        Ok(())
    }

    /// Holds that the archive ended, puts all it held in its place, and
    /// answers what that is.
    ///
    /// # Errors
    ///
    /// As [`Directory::unpack`] says, and what [`push`](Self::push) refused.
    pub fn finish(self) -> Result<Unpacked, UnpackError> {
        if let Some(error) = self.refused {
            return Err(error);
        }
        if let Some(gzip) = self.gzip {
            gzip.finish()?;
        }
        self.tar.finish()?;
        self.aside.placed()
    }
}

impl Directory {
    /// Unpacks the tar archive `archive` below `into`, on this thread, and
    /// answers what it made: all of it, or nothing.
    ///
    /// The archive is read whole first, by `lunarlight-tar` and within the
    /// limits `how` names: one with a path that leaves its directory, a
    /// header that does not hold, a size it does not have or more than a
    /// limit lets through is refused before anything is made. So is one
    /// with a link, a device or a pipe unless `how` passes those over.
    ///
    /// Then each entry is made under a hidden directory, where nobody else
    /// reads it, through the calls every write here goes through, so no step
    /// on the way is a link. No link is made and none is followed. Once every
    /// entry is there, every name is looked at where it is to go, and then
    /// each is moved there: a directory that is not there whole, in one step,
    /// and one that is there gone into. So an archive unpacked into a
    /// directory that is not there yet appears in one step.
    ///
    /// Where a step is refused, what was moved is moved back and the hidden
    /// directory is taken away. A process that dies leaves the hidden
    /// directory to a [sweep](Self::sweep_blocking), and what it had moved. A
    /// disk below the directory, mounted there, takes nothing by a move, so
    /// an archive that goes into one is refused.
    ///
    /// The bytes are a tar archive's, or gzip that holds one where `how`
    /// says so, read out within bounds before tar reads it.
    ///
    /// Every path is held to the names `how` asks for, ones every
    /// platform takes unless it says otherwise.
    ///
    /// # Errors
    ///
    /// As [`UnpackError`] says.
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
        let mut aside = Aside::new(self, into, how);
        for entry in lunarlight_tar::read(archive, how.reads())? {
            aside.entry(entry.head())?;
            aside.bytes(entry.bytes())?;
        }
        aside.placed()
    }

    /// Begins to unpack an archive below `into` as it arrives, as
    /// [`unpack`](Self::unpack) unpacks a whole one and by the same rules: for
    /// one too large to hold, which comes over a network or off a disk.
    ///
    /// A piece is made aside as it comes, and nothing is at its place before
    /// [`Unpacking::finish`] has seen the archive's end. So it takes as much
    /// of the disk as the archive holds, and of memory what one header says
    /// and the paths of what it made.
    ///
    /// ```
    /// use lunarlight_files::{Below, Place};
    /// use lunarlight_files_std::{Directory, Unpack};
    /// use lunarlight_tar::{Entry, write};
    ///
    /// # let made = lunarlight_testkit::Scratch::new("lunarlight-unpacking")?;
    /// # let root = made.path();
    /// let notes = Entry::file("notes.txt", 0o644, b"one line").map_err(|kind| kind.to_string())?;
    /// let archive = write(&[notes]);
    /// let into = Below::new("restored")?;
    /// let mut unpacking = Directory::new(root).unpacking(Place::Below(&into), Unpack::new());
    /// for piece in archive.chunks(100) {
    ///     unpacking.push(piece)?;
    /// }
    /// let unpacked = unpacking.finish()?;
    /// assert_eq!(unpacked.files(), [Below::new("restored/notes.txt")?]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn unpacking(&self, into: Place<'_>, how: Unpack) -> Unpacking {
        Unpacking {
            gzip: how
                .gzip
                .map(|limits| lunarlight_gzip::Unpacker::new(how.inflating(limits))),
            tar: lunarlight_tar::Unpacker::new(how.reads()),
            aside: Aside::new(self, into, how),
            refused: None,
        }
    }
}

#[cfg(test)]
mod tests;
