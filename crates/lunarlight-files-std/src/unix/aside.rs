//! What is made aside on Unix until all of it is there, and how it goes to its
//! place: by the handles of the two directories alone, and by the bytes of
//! each name, which need be no text.

use std::collections::BTreeMap;
use std::ffi::{CString, OsStr};
use std::fs::{File, FileTimes};
use std::os::unix::ffi::OsStrExt as _;
use std::time::SystemTime;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place};
use rustix::fd::OwnedFd;
use rustix::fs::{
    AtFlags, Dir, FileType, Gid, Mode, Stat, Uid, fstat, openat, renameat, statat, unlinkat,
};
use rustix::io::Errno;

use super::made::opened_at;
use super::placed::{At, Hollow, Placed, is_moved, placed, same};
use super::{
    Calls, Flushed, Making, Reached, STEPPING, SYSTEM, is_empty, mode, owners, refused_at, seen,
    step, stepped, stepped_from, walked,
};
use crate::aside::{Misplaced, OWNERS, Plan, Restored, joined};
use crate::{Directory, failed, found};

/// The calls by which what is aside is made. Each directory in it is flushed
/// once, when all it holds is there, and not for each name.
const ASIDE: Calls<'static> = Calls {
    fsync: &|_| Ok(()),
    ..SYSTEM
};

/// How deep a tree is gone into that is taken away, which a stranger may have
/// made: each level holds a handle open.
const DEEPEST: usize = 1024;

/// The hidden directory an archive is made in, and the directory it was made
/// in, which the archive goes into: both held open from then on.
///
/// Whoever may write the one above can rename the hidden one and put another
/// at its name. So that name is used once more, to take the directory away,
/// and only where it is still this one's. It is its maker's alone, `0700`, and
/// stays so until it is gone, so nobody reaches what is in it, whomever that
/// was given to.
pub(crate) struct Hidden {
    above: OwnedFd,
    name: String,
    here: OwnedFd,
    /// Who owns the root.
    root: Uid,
    /// What the directories that are gone into are held to.
    kept: Kept,
    /// Who what is made is given to, where that is asked: the owner of the
    /// directory above, as the hidden one is root's.
    heir: Option<(Uid, Gid)>,
    /// How many steps of the way to the archive's place were there.
    pub(crate) stood: usize,
}

impl Hidden {
    /// A directory made under a hidden name in the deepest on the way to
    /// `into` that is there; nothing where that name is taken.
    pub(crate) fn make(
        directory: &Directory,
        into: Place<'_>,
        kept: Kept,
    ) -> Result<Option<Self>, FilesError> {
        Self::make_through(directory, into, kept, &SYSTEM)
    }

    /// [`Hidden::make`], through `calls`.
    fn make_through(
        directory: &Directory,
        into: Place<'_>,
        kept: Kept,
        calls: &Calls<'_>,
    ) -> Result<Option<Self>, FilesError> {
        let refusal = |error| refused_at(into, error);
        let making = Making::new(kept, calls);
        let Reached {
            here: mut above,
            root,
            ..
        } = stepped(directory, into, &[], None)?;
        let mut stood = 0_usize;
        for name in into.segments() {
            match step(&above, name, into, Some((making, root)), false) {
                Ok((below, _)) => above = below,
                Err(error) if error.reason() == FilesErrorKind::Absent && kept.makes() => break,
                Err(error) => return Err(error),
            }
            stood = stood.saturating_add(1);
        }
        let heir = if making.gives() {
            Some(owners(&above).map_err(refusal)?)
        } else {
            None
        };
        let name = directory.staging("unpacked");
        match (calls.make)(&above, OsStr::new(&name), mode(OWNERS)) {
            Ok(()) => {}
            Err(Errno::EXIST) => return Ok(None),
            Err(error) => return Err(refusal(error)),
        }
        // A directory has no handle until it is opened by its name, so one
        // somebody put there since is told by whose it is and by what it holds,
        // which is looked at again once nobody else can put anything in it.
        let here = open((&above, OsStr::new(&name))).map_err(refusal)?;
        let (owner, _) = owners(&here).map_err(refusal)?;
        let ours = owner == (calls.writer)() && is_empty(&here).map_err(refusal)? && {
            (calls.fchmod)(&here, mode(OWNERS)).map_err(refusal)?;
            is_empty(&here).map_err(refusal)?
        };
        if !ours {
            return Err(FilesError::at(
                FilesErrorKind::Escaped,
                into,
                "another directory was put at a hidden name as one was made",
            ));
        }
        Ok(Some(Self {
            above,
            name,
            here,
            root,
            kept,
            heir,
            stood,
        }))
    }

    /// How what is in it is made, as `kept` says.
    fn making(&self, kept: Kept) -> Making<'static> {
        Making {
            heir: self.heir,
            ..Making::new(kept, &ASIDE)
        }
    }

    /// The directory `path` is in, below this one.
    fn reached(&self, path: &Below, making: Making<'static>) -> Result<OwnedFd, FilesError> {
        let here = copied(&self.here).map_err(|error| refused_at(path.into(), error))?;
        stepped_from(here, self.root, path.into(), path.parents(), Some(making))
            .map(|reached| reached.here)
    }

    /// The directory `path` in it, made where it is not there.
    pub(crate) fn make_directory(&self, path: &Below, kept: Kept) -> Result<(), FilesError> {
        let making = self.making(kept);
        let here = self.reached(path, making)?;
        let last = Some((making, self.root));
        step(&here, path.name(), path.into(), last, true).map(|_| ())
    }

    /// The file `path` in it, made new and held open; nothing where its name
    /// is taken.
    pub(crate) fn create(&self, path: &Below, kept: Kept) -> Result<Option<File>, FilesError> {
        let making = self.making(kept);
        opened_at(&self.reached(path, making)?, path, making)
    }

    /// Takes the file `path` in it away.
    pub(crate) fn remove(&self, path: &Below) -> Result<(), FilesError> {
        let here = self.reached(path, self.making(self.kept))?;
        unlinkat(&here, path.name(), AtFlags::empty())
            .map_err(|error| refused_at(path.into(), error))
    }

    /// Has it changed a moment ago, by a directory `name` that comes and goes.
    pub(crate) fn touch(&self, name: &str) -> Result<(), FilesError> {
        (SYSTEM.make)(&self.here, OsStr::new(name), mode(OWNERS))
            .and_then(|()| unlinkat(&self.here, name, AtFlags::REMOVEDIR))
            .map_err(|error| refused_at(Place::Root, error))
    }

    /// Takes it away with all it holds.
    pub(crate) fn take_away(self) {
        // Nobody is left to tell: a sweep takes away what this cannot.
        let _ = taken_away((&self.above, OsStr::new(&self.name)), &self.here);
    }

    /// Puts all it holds into the directory above it, as `plan` says, and
    /// takes it away.
    ///
    /// A directory that is not at its place yet is moved there whole, and one
    /// that is there is gone into. Nothing is moved before every name was
    /// looked at. A refusal after that moves back what was moved, but for a
    /// file that went over another.
    ///
    /// It answers what was said where a directory was not flushed, or was no
    /// longer found, with all of it in its place.
    ///
    /// # Errors
    ///
    /// What was refused, and of which name.
    pub(crate) fn put(self, plan: &Plan) -> Result<Option<String>, Misplaced> {
        self.put_through(plan, &SYSTEM)
    }

    /// [`Hidden::put`], through `calls`.
    fn put_through(self, plan: &Plan, calls: &Calls<'_>) -> Result<Option<String>, Misplaced> {
        let merge = Merge {
            plan,
            kept: self.kept,
            root: self.root,
            calls,
        };
        let mut shut = Shut::new();
        let ready = merge
            .settled(&self.here, &[], &mut shut)
            .and_then(|settled| {
                merge
                    .checked(&self.here, &self.above, &[])
                    .map(|()| settled)
            });
        let settled = match ready {
            Ok(settled) => settled,
            Err(misplaced) => {
                self.take_away();
                return Err(misplaced);
            }
        };
        let mut moved = Vec::new();
        let merged = match merge.merged(&self.here, &self.above, &[], &mut moved) {
            Ok(merged) => merged,
            Err(misplaced) => {
                // What is somebody else's is never taken away with it.
                if merge.undone(&self.here, &self.above, &moved) {
                    self.take_away();
                }
                return Err(misplaced);
            }
        };
        let tightened = merge.tightened(&self.above, &moved, &shut);
        // All of it is in its place: what is left aside is for a sweep.
        self.take_away();
        let flushed = settled.and(merged).and(tightened);
        Ok(flushed
            .err()
            .map(|error| std::io::Error::from(error).to_string()))
    }
}

/// Another handle of what `here` holds open.
fn copied(here: &OwnedFd) -> rustix::io::Result<OwnedFd> {
    here.try_clone()
        .map_err(|error| Errno::from_io_error(&error).unwrap_or(Errno::MFILE))
}

/// Gives `file` to `owner`, a person and a group, where the program is root.
pub(crate) fn give(file: File, owner: (u32, u32)) -> std::io::Result<File> {
    let held = OwnedFd::from(file);
    hand(&held, owner, &SYSTEM)?;
    Ok(File::from(held))
}

/// [`give`], through `calls`.
fn hand(held: &OwnedFd, (person, group): (u32, u32), calls: &Calls<'_>) -> rustix::io::Result<()> {
    if !(calls.writer)().is_root() {
        return Ok(());
    }
    let (person, group) = (
        Uid::from_raw_unchecked(person),
        Gid::from_raw_unchecked(group),
    );
    (calls.fchown)(held, person, group)
}

/// The names `here` holds, in the order of their bytes.
fn names(here: &OwnedFd) -> rustix::io::Result<Vec<CString>> {
    let mut names = Vec::new();
    for entry in Dir::read_from(here)? {
        let entry = entry?;
        if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
            names.push(entry.file_name().to_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// What stands at `at`, a link as itself.
fn look(at: At<'_>) -> rustix::io::Result<Stat> {
    statat(at.0, at.1, AtFlags::SYMLINK_NOFOLLOW)
}

fn is_directory(looked: &Stat) -> bool {
    FileType::from_raw_mode(looked.st_mode) == FileType::Directory
}

/// The directory at `at`, held open, and never through a link.
fn open(at: At<'_>) -> rustix::io::Result<OwnedFd> {
    openat(at.0, at.1, STEPPING, Mode::empty())
}

/// Takes away the directory `here` with all it holds, which is at `at`.
///
/// What it holds is reached by its handle. Its own name is looked at as the
/// last step, and one that is of another directory by then is refused and left,
/// as no call takes a directory away by its handle. What is put there after
/// that look is taken away only where it is an empty directory.
fn taken_away(at: At<'_>, here: &OwnedFd) -> rustix::io::Result<()> {
    emptied(here, DEEPEST)?;
    if !same(&look(at)?, &fstat(here)?) {
        return Err(Errno::STALE);
    }
    unlinkat(at.0, at.1, AtFlags::REMOVEDIR)
}

/// Takes away all that `here` holds, through no link and no more than `deep`
/// levels down.
fn emptied(here: &OwnedFd, deep: usize) -> rustix::io::Result<()> {
    let deep = deep.checked_sub(1).ok_or(Errno::NAMETOOLONG)?;
    for name in names(here)? {
        let at = (here, OsStr::from_bytes(name.to_bytes()));
        if is_directory(&look(at)?) {
            emptied(&open(at)?, deep)?;
            unlinkat(at.0, at.1, AtFlags::REMOVEDIR)?;
        } else {
            unlinkat(at.0, at.1, AtFlags::empty())?;
        }
    }
    Ok(())
}

/// Takes away the directory `path` with all it holds where the newest of that
/// was changed before `before`, and answers whether it did: one directory,
/// looked at and emptied by one handle.
pub(crate) fn take_old(
    directory: &Directory,
    path: &Below,
    before: SystemTime,
) -> Result<bool, FilesError> {
    take_old_through(directory, path, before, &|| ())
}

/// [`take_old`], with `meanwhile` run between looking at it and emptying it.
fn take_old_through(
    directory: &Directory,
    path: &Below,
    before: SystemTime,
    meanwhile: &dyn Fn(),
) -> Result<bool, FilesError> {
    let Some(above) = found(walked(directory, path))? else {
        return Ok(false);
    };
    let at = (&above, OsStr::new(path.name()));
    let old = open(at).and_then(|here| {
        if newest(&here, DEEPEST)?.is_none_or(|newest| newest >= before) {
            return Ok(false);
        }
        meanwhile();
        taken_away(at, &here).map(|()| true)
    });
    match old {
        Ok(old) => Ok(old),
        Err(Errno::NOENT) => Ok(false),
        Err(Errno::STALE) => Err(failed(
            FilesErrorKind::Escaped,
            path,
            "another directory was put at its name as it was taken away",
        )),
        Err(error) => Err(refused_at(path.into(), error)),
    }
}

/// When the newest of `here` and all it holds was last changed, no more than
/// `deep` levels down.
fn newest(here: &OwnedFd, deep: usize) -> rustix::io::Result<Option<SystemTime>> {
    let deep = deep.checked_sub(1).ok_or(Errno::NAMETOOLONG)?;
    let mut newest_yet = seen::changed(&fstat(here)?);
    for name in names(here)? {
        let at = (here, OsStr::from_bytes(name.to_bytes()));
        let inner = look(at).and_then(|looked| {
            if is_directory(&looked) {
                newest(&open(at)?, deep)
            } else {
                Ok(seen::changed(&looked))
            }
        });
        match inner {
            Ok(inner) => newest_yet = newest_yet.max(inner),
            // Taken away since its name was read.
            Err(Errno::NOENT) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(newest_yet)
}

/// What was moved to its place: its path, and what it is.
type Moved = (Vec<u8>, Stat);

/// The directories whose owner is to have fewer rights than a move asks for, by
/// their path, each as it was settled.
type Shut = BTreeMap<Vec<u8>, Stat>;

/// One putting in place.
struct Merge<'a> {
    plan: &'a Plan,
    /// What the directories that are gone into are held to.
    kept: Kept,
    /// Who owns the root.
    root: Uid,
    calls: &'a Calls<'a>,
}

/// What the system refused, of no name yet.
fn broke(error: Errno) -> Misplaced {
    refused_at(Place::Root, error).into()
}

/// How a name is shown.
fn shown(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// An empty file that takes a name first is its mover's alone.
fn hollow() -> Hollow {
    Hollow::Taken(mode(Kept::OWNER.file_mode()))
}

/// Gives what stands at `from`, which was `looked` at, the name `to` and that
/// name alone, where nothing stands there.
fn moved_to(from: At<'_>, to: At<'_>, looked: &Stat, calls: &Calls<'_>) -> rustix::io::Result<()> {
    if placed(from, to, looked, hollow(), calls)? == Placed::Both
        && let Err(error) = unlinkat(from.0, from.1, AtFlags::empty())
    {
        let _ = unlinkat(to.0, to.1, AtFlags::empty());
        return Err(error);
    }
    Ok(())
}

/// The directory the last segment of `path` is in, below `top`, and that
/// segment: no step through a link.
fn reached<'p>(top: &OwnedFd, path: &'p [u8]) -> rustix::io::Result<(OwnedFd, &'p OsStr)> {
    let mut here = copied(top)?;
    let mut segments = path.split(|byte| *byte == b'/');
    let last = segments.next_back().unwrap_or_default();
    for segment in segments {
        here = open((&here, OsStr::from_bytes(segment)))?;
    }
    Ok((here, OsStr::from_bytes(last)))
}

/// Whether `path` is `above`, or lies below it.
fn lies_in(path: &[u8], above: &[u8]) -> bool {
    path.strip_prefix(above)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
}

impl Merge<'_> {
    /// Ends what is in the directory `here`, whose path is `path`, and then
    /// the directory: each directory in it first, each name that is no text
    /// given, its owner, its mode and its time, and its names on the disk.
    ///
    /// A mode that takes its owner's own rights away is given once it is at
    /// its place, by [`tightened`](Self::tightened): a directory nobody may
    /// write is not moved.
    fn settled(&self, here: &OwnedFd, path: &[u8], shut: &mut Shut) -> Result<Flushed, Misplaced> {
        let mut way = Ok(());
        for name in names(here).map_err(broke)? {
            let at = (here, OsStr::from_bytes(name.to_bytes()));
            let own = name.to_str().ok().and_then(|text| {
                let made = (path.to_vec(), text.to_owned());
                self.plan.names.get(&made)
            });
            let bytes = own.map_or(name.to_bytes(), Vec::as_slice);
            let refused = |error| broke(error).under(shown(bytes));
            let looked = look(at).map_err(refused)?;
            if is_directory(&looked) {
                let inner = open(at).map_err(refused)?;
                let settled = self.settled(&inner, &joined(path, bytes), shut);
                way = way.and(settled.map_err(|misplaced| misplaced.under(shown(bytes)))?);
            }
            if own.is_some() {
                let to = (here, OsStr::from_bytes(bytes));
                match moved_to(at, to, &looked, self.calls) {
                    Ok(()) => {}
                    Err(Errno::EXIST | Errno::NOTEMPTY) => {
                        return Err(Misplaced::taken().under(shown(bytes)));
                    }
                    Err(error) => return Err(refused(error)),
                }
            }
        }
        if let Some(restored) = self.plan.directories.get(path) {
            self.restored(here, *restored)?;
            if restored.mode.is_some_and(|bits| bits & OWNERS != OWNERS) {
                shut.insert(path.to_vec(), fstat(here).map_err(broke)?);
            }
        }
        Ok(way.and((self.calls.fsync)(here)))
    }

    /// Gives the directory `here` what `restored` says, by its handle.
    fn restored(&self, here: &OwnedFd, restored: Restored) -> Result<(), Misplaced> {
        if let Some(owner) = restored.owner {
            hand(here, owner, self.calls).map_err(broke)?;
        }
        if let Some(bits) = restored.mode {
            (self.calls.fchmod)(here, mode(bits | OWNERS)).map_err(broke)?;
        }
        if let Some(modified) = restored.modified {
            let times = FileTimes::new().set_modified(modified);
            let held = here.try_clone().map(File::from);
            held.and_then(|held| held.set_times(times))
                .map_err(|error| Misplaced::refused(FilesErrorKind::Refused, error.to_string()))?;
        }
        Ok(())
    }

    /// Holds that nothing stands in the way of what `from` holds in `to`, whose
    /// path is `path`, so that what is refused is mostly refused before anything
    /// was moved. What counts is asked again of each handle as it is used.
    fn checked(&self, from: &OwnedFd, to: &OwnedFd, path: &[u8]) -> Result<(), Misplaced> {
        for name in names(from).map_err(broke)? {
            let one = OsStr::from_bytes(name.to_bytes());
            let refused = |misplaced: Misplaced| misplaced.under(shown(name.to_bytes()));
            let ours = look((from, one)).map_err(|error| refused(broke(error)))?;
            let inner = joined(path, name.to_bytes());
            let standing = match look((to, one)) {
                Ok(standing) => standing,
                Err(Errno::NOENT) if is_directory(&ours) => {
                    let old = open((from, one)).map_err(|error| refused(broke(error)))?;
                    self.named(&old, &inner).map_err(refused)?;
                    continue;
                }
                Err(Errno::NOENT) => continue,
                Err(error) => return Err(refused(broke(error))),
            };
            if is_directory(&ours) {
                let (old, new) = (open((from, one)), open((to, one)));
                let old = old.map_err(|error| refused(broke(error)))?;
                let new = new.map_err(|error| refused(broke(error)))?;
                self.owned(&new).map_err(refused)?;
                self.checked(&old, &new, &inner).map_err(refused)?;
            } else if !self.plan.replaces {
                return Err(refused(Misplaced::taken()));
            } else if is_directory(&standing) {
                return Err(refused(broke(Errno::ISDIR)));
            }
        }
        Ok(())
    }

    /// Holds that the archive names the directory `here`, whose path is `path`,
    /// and each in it, where none is to be made that it does not.
    fn named(&self, here: &OwnedFd, path: &[u8]) -> Result<(), Misplaced> {
        if self.plan.makes {
            return Ok(());
        }
        if !self.plan.directories.contains_key(path) {
            return Err(Misplaced::refused(
                FilesErrorKind::Absent,
                "it is not there, and no directory is to be made on the way",
            ));
        }
        for name in names(here).map_err(broke)? {
            let at = (here, OsStr::from_bytes(name.to_bytes()));
            let refused = |misplaced: Misplaced| misplaced.under(shown(name.to_bytes()));
            if is_directory(&look(at).map_err(|error| refused(broke(error)))?) {
                let inner = open(at).map_err(|error| refused(broke(error)))?;
                self.named(&inner, &joined(path, name.to_bytes()))
                    .map_err(refused)?;
            }
        }
        Ok(())
    }

    /// Holds the directory `here`, which was there, to be the writer's own
    /// where that is asked.
    fn owned(&self, here: &OwnedFd) -> Result<(), Misplaced> {
        let making = Making::new(self.kept, self.calls);
        if !making.kept.owned() {
            return Ok(());
        }
        let (owner, _) = owners(here).map_err(broke)?;
        if making.trusts(owner, self.root) {
            Ok(())
        } else {
            Err(Misplaced::refused(FilesErrorKind::NotOwned, ""))
        }
    }

    /// Moves all that `from` holds into `to`, whose path is `path`, notes in
    /// `moved` what was moved whole, and answers whether `to` and each
    /// directory gone into was flushed.
    fn merged(
        &self,
        from: &OwnedFd,
        to: &OwnedFd,
        path: &[u8],
        moved: &mut Vec<Moved>,
    ) -> Result<Flushed, Misplaced> {
        let mut way = Ok(());
        for name in names(from).map_err(broke)? {
            let one = OsStr::from_bytes(name.to_bytes());
            let refused = |misplaced: Misplaced| misplaced.under(shown(name.to_bytes()));
            let looked = look((from, one)).map_err(|error| refused(broke(error)))?;
            match moved_to((from, one), (to, one), &looked, self.calls) {
                Ok(()) => moved.push((joined(path, name.to_bytes()), looked)),
                Err(Errno::EXIST | Errno::NOTEMPTY) if is_directory(&looked) => {
                    let (old, new) = (open((from, one)), open((to, one)));
                    let old = old.map_err(|error| refused(broke(error)))?;
                    let new = new.map_err(|error| refused(broke(error)))?;
                    // Of the directory that is gone into, whatever had its name
                    // as it was looked at before.
                    self.owned(&new).map_err(refused)?;
                    let inner = joined(path, name.to_bytes());
                    let merged = self.merged(&old, &new, &inner, moved);
                    way = way.and(merged.map_err(refused)?);
                }
                Err(Errno::EXIST) if self.plan.replaces => {
                    renameat(from, one, to, one).map_err(|error| refused(broke(error)))?;
                }
                Err(Errno::EXIST) => return Err(refused(Misplaced::taken())),
                Err(error) => return Err(refused(broke(error))),
            }
        }
        Ok(way.and((self.calls.fsync)(to)))
    }

    /// Moves back what was `moved` from `from` to `to`, the last first, where
    /// it stands there still, and answers whether all that `from` holds then is
    /// what was made in it. What cannot be moved back stays.
    ///
    /// A move takes what stands at a name, which may be another thing than was
    /// looked at a moment before. So what came back is looked at in `from`,
    /// where nobody else changes a name, and goes out again where it is not
    /// what left.
    fn undone(&self, from: &OwnedFd, to: &OwnedFd, moved: &[Moved]) -> bool {
        let mut ours = true;
        for (path, looked) in moved.iter().rev() {
            let (Ok((old, name)), Ok((new, _))) = (reached(from, path), reached(to, path)) else {
                continue;
            };
            let (aside, standing) = ((&old, name), (&new, name));
            if !look(standing).is_ok_and(|now| is_moved(&now, looked))
                || moved_to(standing, aside, looked, self.calls).is_err()
            {
                continue;
            }
            match look(aside) {
                Ok(back) if is_moved(&back, looked) => {}
                Ok(back) => ours &= moved_to(aside, standing, &back, self.calls).is_ok(),
                Err(_) => ours = false,
            }
        }
        ours
    }

    /// Gives each directory that is `shut` and was `moved` below `to` the mode
    /// that takes rights from its owner, the innermost first: the one that was
    /// settled and no other, by the handle it is told by. One that was there
    /// keeps its own.
    fn tightened(&self, to: &OwnedFd, moved: &[Moved], shut: &Shut) -> Flushed {
        let mut way = Ok(());
        for (path, settled) in shut.iter().rev() {
            let bits = self.plan.directories.get(path);
            let Some(bits) = bits.and_then(|restored| restored.mode) else {
                continue;
            };
            if moved.iter().any(|(whole, _)| lies_in(path, whole)) {
                let tightened = reached(to, path)
                    .and_then(|(above, name)| open((&above, name)))
                    .and_then(|here| {
                        if !same(&fstat(&here)?, settled) {
                            return Err(Errno::STALE);
                        }
                        (self.calls.fchmod)(&here, mode(bits))?;
                        (self.calls.fsync)(&here)
                    });
                way = way.and(tightened);
            }
        }
        way
    }
}

#[cfg(test)]
mod tests;
