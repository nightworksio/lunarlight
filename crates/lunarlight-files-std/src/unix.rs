//! The files below a directory on Unix: every step opened through the handle
//! of the one above it, refusing a link and refusing to wait.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read as _;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{
    AtFlags, CWD, Dir, FileType, Gid, Mode, OFlags, RawMode, Stat, Uid, fchmod, fchown, fstat,
    fsync, mkdirat, openat, renameat, unlinkat,
};
use rustix::io::Errno;

use crate::hidden::writer_of;
use crate::{
    Directory, MOST_ATTEMPTS, added, failed, found, larger, overwritten, unflushed, unready,
};

pub(crate) mod aside;
mod made;
mod placed;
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

/// How a file is written over where it stands: as one is read, but to be
/// written. What it holds is left until it is known to be a plain file.
const OVERWRITING: OFlags = OFlags::WRONLY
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
    opened_as(READING, directory, path, meanwhile)
}

/// `contents` written over the plain file at `path` below `directory`, as
/// `Directory::overwrite_blocking` says, with `meanwhile` run as [`open`]
/// runs it.
pub(crate) fn overwrite(
    directory: &Directory,
    path: &Below,
    contents: &[u8],
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(file) = opened_as(OVERWRITING, directory, path, meanwhile)? else {
        return Ok(false);
    };
    overwritten(file, path, contents)
}

/// The plain file at `path` below `directory`, opened as `how` says.
fn opened_as(
    how: OFlags,
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<Option<File>, FilesError> {
    let Some(here) = found(walked(directory, path))? else {
        return Ok(None);
    };
    meanwhile();
    let file = match openat(&here, path.name(), how, Mode::empty()) {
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
    // A file with another name may be somebody's other file, so none is written
    // over, whatever that name is.
    let lands = how == READING;
    if directory.single
        && count(looked.st_nlink) > 1
        && !(lands
            && is_landing(&here, path, &file, &looked).map_err(|error| refused(path, error))?)
    {
        return Err(failed(
            FilesErrorKind::Escaped,
            path,
            "it has more than one name",
        ));
    }
    Ok(Some(File::from(file)))
}

/// How many names a look at a hidden name's directory reads at most.
const MOST_NAMES: usize = 10_000;

/// `number`, in whichever type a platform counts a file's names.
fn count(number: impl TryInto<u64>) -> u64 {
    number.try_into().unwrap_or(u64::MAX)
}

/// Whether every other name of `file`, which is at `path` in `here` and was
/// `looked` at, is a hidden name it was written under there: one it has
/// beside its own for a moment where the file system names a file by a link,
/// and until a sweep where the writer died in that moment.
///
/// A link somebody made to a file elsewhere has that file's own name beside
/// it, which is in no list of hidden names, so it is still refused. A hidden
/// name is itself never read so.
///
/// That holds where nobody else may put a name in `here`. Somebody who may
/// could have a link of theirs counted as a hidden name and take it away
/// before the names are counted, so a file there with two names is refused
/// whatever they are.
fn is_landing(
    here: &OwnedFd,
    path: &Below,
    file: &OwnedFd,
    looked: &Stat,
) -> rustix::io::Result<bool> {
    if writer_of(path.name()).is_some() {
        return Ok(false);
    }
    let shared = fstat(here)?;
    let owner = Uid::from_raw_unchecked(shared.st_uid);
    let others = Mode::WGRP.union(Mode::WOTH);
    if Mode::from_raw_mode(shared.st_mode).intersects(others)
        || !(owner.is_root() || owner == rustix::process::geteuid())
    {
        return Ok(false);
    }
    let mut hidden = 0_u64;
    for entry in Dir::read_from(here)?.take(MOST_NAMES) {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_ok_and(|name| writer_of(name).is_some())
            && rustix::fs::statat(here, name, AtFlags::SYMLINK_NOFOLLOW)
                .is_ok_and(|at| placed::same(&at, looked))
        {
            hidden = hidden.saturating_add(1);
        }
    }
    // Counted after the names were read: a hidden one may have been taken
    // away since the first look.
    let names = count(fstat(file)?.st_nlink);
    Ok(names.saturating_sub(hidden) <= 1)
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
/// refuse, or that only root may make: making a file or a directory, giving
/// it its owner and its mode, flushing a directory something was made in,
/// renamed in or taken out of, and
/// the two that put a name only where nothing stands. A run makes them as
/// [`SYSTEM`] does, and a test through calls that fail where it asks.
struct Calls<'a> {
    /// Makes a file where nothing stands, in the directory given, with the
    /// mode given.
    create: &'a dyn Fn(&OwnedFd, &OsStr, Mode) -> rustix::io::Result<OwnedFd>,
    /// Makes a directory where nothing stands, in the one given, with the
    /// mode given.
    make: &'a dyn Fn(&OwnedFd, &OsStr, Mode) -> rustix::io::Result<()>,
    /// Who the program writes as.
    writer: &'a dyn Fn() -> Uid,
    /// Gives a file the owner and the group given.
    fchown: &'a dyn Fn(&OwnedFd, Uid, Gid) -> rustix::io::Result<()>,
    /// Gives a file the mode given.
    fchmod: &'a dyn Fn(&OwnedFd, Mode) -> rustix::io::Result<()>,
    /// Flushes a directory.
    fsync: &'a dyn Fn(&OwnedFd) -> rustix::io::Result<()>,
    /// Moves the first name, in the first directory, to the second, in the
    /// second, in one step that refuses to replace what stands there.
    place: &'a Names<'a>,
    /// Gives the file at the first name the second as well, in one step that
    /// refuses to replace what stands there.
    link: &'a Names<'a>,
}

/// A call that is handed a name in a directory and another in another.
type Names<'a> = dyn Fn(&OwnedFd, &OsStr, &OwnedFd, &OsStr) -> rustix::io::Result<()> + 'a;

/// The calls as the platform makes them.
///
/// Linux and Apple's systems have a rename that refuses to replace,
/// `renameat2` with `RENAME_NOREPLACE` and `renameatx_np` with
/// `RENAME_EXCL`, where the file system has it too. No other Unix has one,
/// and its answer is that of a file system without.
const SYSTEM: Calls<'static> = Calls {
    create: &|here, name, mode| openat(here, name, CREATING, mode),
    make: &|here, name, mode| mkdirat(here, name, mode),
    writer: &rustix::process::geteuid,
    fchown: &|file, owner, group| fchown(file, Some(owner), Some(group)),
    fchmod: &|file, mode| fchmod(file, mode),
    fsync: &|here| fsync(here),
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    place: &|from, name, to, new| {
        rustix::fs::renameat_with(from, name, to, new, rustix::fs::RenameFlags::NOREPLACE)
    },
    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
    place: &|_, _, _, _| Err(Errno::NOTSUP),
    // A link at the old name is named itself, and not what it points at.
    link: &|from, name, to, new| rustix::fs::linkat(from, name, to, new, AtFlags::empty()),
};

/// What a write makes on its way and at its end, and the calls it makes it
/// by.
#[derive(Clone, Copy)]
struct Making<'a> {
    kept: Kept,
    calls: &'a Calls<'a>,
    /// Who what is made is given to, where that is not the owner of the
    /// directory it is made in.
    heir: Option<(Uid, Gid)>,
}

impl<'a> Making<'a> {
    const fn new(kept: Kept, calls: &'a Calls<'a>) -> Self {
        Self {
            kept,
            calls,
            heir: None,
        }
    }

    /// Whether what is made is given to the owner of its directory: where it
    /// is asked for, and the program is root, which alone may.
    fn gives(self) -> bool {
        self.kept.inherits_owner() && (self.calls.writer)().is_root()
    }

    /// Whether a directory of `owner`'s is the writer's own, below a root that
    /// is `root`'s: theirs, or that of who owns the root, which is beside it,
    /// where the writer gives what it makes away.
    fn trusts(self, owner: Uid, root: Uid) -> bool {
        owner == (self.calls.writer)() || (self.gives() && owner == root)
    }

    /// Gives `made`, which was made new in `here`, the owner it is to have,
    /// and then the mode `bits`: each by its own handle, so nothing put at
    /// its name since is given either.
    fn settle(self, here: &OwnedFd, made: &OwnedFd, bits: u32) -> rustix::io::Result<()> {
        if self.gives() {
            let (user, group) = match self.heir {
                Some(heir) => heir,
                None => owners(here)?,
            };
            (self.calls.fchown)(made, user, group)?;
        }
        if self.kept.is_narrowed_by_umask() {
            // The system narrowed it as it was made.
            return Ok(());
        }
        // The umask narrows a mode as a file is made; the file is given the
        // mode asked for exactly, as `Kept` promises.
        (self.calls.fchmod)(made, mode(bits))
    }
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
    /// Whether each directory made on the way to it is on the disk.
    way: Flushed,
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
    let making = Making::new(kept, calls);
    let Reached { here, way, .. } = making_way(directory, path, making)?;
    meanwhile();
    let (name, file) = created(directory, &here, path, making)?;
    Ok(Stage {
        here,
        way,
        name,
        file,
    })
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
        let named = (calls.fsync)(&self.here);
        self.way
            .and(named)
            .map_err(|error| unflushed(path, &error.into()))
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
/// `here` and given the owner and the mode `making` asks for, and that name.
fn created(
    directory: &Directory,
    here: &OwnedFd,
    path: &Below,
    making: Making<'_>,
) -> Result<(String, File), FilesError> {
    let bits = making.kept.file_mode();
    let mut attempt = 0;
    loop {
        let staged = directory.staging(path.name());
        match (making.calls.create)(here, OsStr::new(&staged), mode(bits)) {
            Ok(file) => {
                if let Err(error) = making.settle(here, &file, bits) {
                    let _ = unlinkat(here, staged.as_str(), AtFlags::empty());
                    return Err(refused(path, error));
                }
                return Ok((staged, File::from(file)));
            }
            Err(Errno::EXIST) if attempt < MOST_ATTEMPTS => attempt = attempt.saturating_add(1),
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
    removed(directory, path, AtFlags::empty(), meanwhile, &SYSTEM)
}

/// Takes away the directory `path` below `directory` where it holds
/// nothing, as `Files::remove_directory` says, with `meanwhile` run between
/// reaching the directory it is in and the removal.
///
/// `AT_REMOVEDIR` takes away a directory that holds nothing, in the one
/// call that decides it, and never through a link at its name: a link or
/// a file there is answered `ENOTDIR`, an escape, and a directory that
/// holds anything `ENOTEMPTY`, or `EEXIST` where a system says so, a
/// refusal.
pub(crate) fn remove_directory(
    directory: &Directory,
    path: &Below,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    removed(directory, path, AtFlags::REMOVEDIR, meanwhile, &SYSTEM)
}

/// Takes away what stands at `path`, as `how` says, through `calls`, and
/// flushes the directory it was in: until then a power cut may bring it back.
fn removed(
    directory: &Directory,
    path: &Below,
    how: AtFlags,
    meanwhile: &dyn Fn(),
    calls: &Calls<'_>,
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path))? else {
        return Ok(false);
    };
    meanwhile();
    match unlinkat(&here, path.name(), how) {
        Ok(()) => {}
        Err(Errno::NOENT) => return Ok(false),
        Err(error) => return Err(refused(path, error)),
    }
    (calls.fsync)(&here).map_err(|error| unflushed(path, &error.into()))?;
    Ok(true)
}

/// The directory `path` is in, held open, each step from the root down
/// opened through the handle of the one above it and never through a link.
fn walked(directory: &Directory, path: &Below) -> Result<OwnedFd, FilesError> {
    stepped(directory, Place::Below(path), path.parents(), None).map(|reached| reached.here)
}

/// Whether what was made on a way is on the disk: the first refusal to flush
/// a directory something was made in.
type Flushed = rustix::io::Result<()>;

/// A directory that was reached, held open.
struct Reached {
    here: OwnedFd,
    /// Who owns the root.
    root: Uid,
    /// Whether each directory made on the way is on the disk.
    way: Flushed,
}

/// The directory `path` is in for a write, as [`walked`] reaches one: a
/// missing step is made where the `Kept` of `making` says so, and each is held
/// to be the writer's own where it says that.
fn making_way(
    directory: &Directory,
    path: &Below,
    making: Making<'_>,
) -> Result<Reached, FilesError> {
    stepped(directory, Place::Below(path), path.parents(), Some(making))
}

/// Who owns what `here` holds open, and its group.
fn owners(here: &OwnedFd) -> rustix::io::Result<(Uid, Gid)> {
    let looked = fstat(here)?;
    Ok((
        Uid::from_raw_unchecked(looked.st_uid),
        Gid::from_raw_unchecked(looked.st_gid),
    ))
}

/// The directory `names` lead to from the root, held open, as [`walked`]
/// reaches one, or [`making_way`] where there is a `making`, a refusal said of
/// `place`.
fn stepped(
    directory: &Directory,
    place: Place<'_>,
    names: &[String],
    making: Option<Making<'_>>,
) -> Result<Reached, FilesError> {
    let here = openat(CWD, directory.root(), OPENING, Mode::empty())
        .map_err(|error| refused_at(place, error))?;
    let root = owner(&here, place)?;
    stepped_from(here, root, place, names, making)
}

/// [`stepped`], from the directory `here`, below a root that is `root`'s.
fn stepped_from(
    mut here: OwnedFd,
    root: Uid,
    place: Place<'_>,
    names: &[String],
    making: Option<Making<'_>>,
) -> Result<Reached, FilesError> {
    let mut way = Ok(());
    for name in names {
        let makes = making.is_some_and(|making| making.kept.makes());
        let (below, made) = step(
            &here,
            name,
            place,
            making.map(|making| (making, root)),
            makes,
        )?;
        here = below;
        way = way.and(made.unwrap_or(Ok(())));
    }
    Ok(Reached { here, root, way })
}

/// The directory `name` in `here`, held open, opened through the handle of
/// `here` and never through a link, and where it was made, whether `here` was
/// flushed since: it is made
/// first where it is missing and `makes` says so, as `making` says, and
/// held to be the writer's own where `making` says that, or that of who owns
/// the root, which is beside it, where the writer gives what it makes away.
fn step(
    here: &OwnedFd,
    name: &str,
    place: Place<'_>,
    making: Option<(Making<'_>, Uid)>,
    makes: bool,
) -> Result<(OwnedFd, Option<Flushed>), FilesError> {
    let made = match making {
        Some((making, _)) if makes => {
            let bits = mode(making.kept.directory_mode());
            match (making.calls.make)(here, OsStr::new(name), bits) {
                Ok(()) => true,
                Err(Errno::EXIST) => false,
                Err(error) => return Err(refused_at(place, error)),
            }
        }
        _ => false,
    };
    let below =
        openat(here, name, STEPPING, Mode::empty()).map_err(|error| refused_at(place, error))?;
    let mut flushed = None;
    if let Some((making, root)) = making {
        if made {
            // A directory has no handle until it is opened by its name, so
            // whoever owns `here` may have put one of root's there since.
            // One that holds anything is not the one that was made.
            if making.gives() && !is_empty(&below).map_err(|error| refused_at(place, error))? {
                return Err(FilesError::at(
                    FilesErrorKind::Escaped,
                    place,
                    "another directory was put on the way as one was made",
                ));
            }
            making
                .settle(here, &below, making.kept.directory_mode())
                .map_err(|error| refused_at(place, error))?;
            // What goes into it is lost with it where its own name is.
            flushed = Some((making.calls.fsync)(here));
        }
        if making.kept.owned() {
            let owner = owner(&below, place)?;
            if !making.trusts(owner, root) {
                return Err(FilesError::at(FilesErrorKind::NotOwned, place, ""));
            }
        }
    }
    Ok((below, flushed))
}

/// Who owns what `here` holds open.
fn owner(here: &OwnedFd, place: Place<'_>) -> Result<Uid, FilesError> {
    let looked: Stat = fstat(here).map_err(|error| refused_at(place, error))?;
    Ok(Uid::from_raw_unchecked(looked.st_uid))
}

/// Whether the directory `here` holds nothing.
fn is_empty(here: &OwnedFd) -> rustix::io::Result<bool> {
    for entry in Dir::read_from(here)? {
        if !matches!(entry?.file_name().to_bytes(), b"." | b"..") {
            return Ok(false);
        }
    }
    Ok(true)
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
