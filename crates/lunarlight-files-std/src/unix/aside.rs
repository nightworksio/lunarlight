//! What is made aside on Unix until all of it is there, and how it goes to its
//! place: by the handles of the two directories alone, and by the bytes of
//! each name, which need be no text.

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

use super::made::{made_directory, opened_new};
use super::placed::{At, Hollow, Placed, placed, same};
use super::{
    Calls, Flushed, Making, Reached, STEPPING, SYSTEM, mode, refused_at, removed, seen, stepped,
    walked,
};
use crate::aside::{Misplaced, OWNERS, Plan, Restored, joined};
use crate::{Directory, found};

/// The calls by which what is aside is made. Each directory in it is flushed
/// once, when all it holds is there, and not for each name.
const ASIDE: Calls<'static> = Calls {
    fsync: &|_| Ok(()),
    ..SYSTEM
};

/// The directory `path`, made where it is not there.
pub(crate) fn make_directory(
    directory: &Directory,
    path: &Below,
    kept: Kept,
) -> Result<bool, FilesError> {
    made_directory(directory, path, kept, &|| (), &ASIDE)
}

/// The file `path`, made new and held open; nothing where its name is taken.
pub(crate) fn create_open(
    directory: &Directory,
    path: &Below,
    kept: Kept,
) -> Result<Option<File>, FilesError> {
    opened_new(directory, path, kept, &|| (), &ASIDE)
}

/// Takes the file `path` away.
pub(crate) fn remove(directory: &Directory, path: &Below) -> Result<bool, FilesError> {
    removed(directory, path, AtFlags::empty(), &|| (), &ASIDE)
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

/// Takes away the directory `path` with all it holds, following no link, and
/// answers whether one was there.
pub(crate) fn take_tree(directory: &Directory, path: &Below) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path))? else {
        return Ok(false);
    };
    match emptied((&here, OsStr::new(path.name()))) {
        Ok(()) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(error) => Err(refused_at(path.into(), error)),
    }
}

/// Takes away the directory at `at` and all it holds.
fn emptied(at: At<'_>) -> rustix::io::Result<()> {
    let here = open(at)?;
    for name in names(&here)? {
        let inner = (&here, OsStr::from_bytes(name.to_bytes()));
        if is_directory(&look(inner)?) {
            emptied(inner)?;
        } else {
            unlinkat(inner.0, inner.1, AtFlags::empty())?;
        }
    }
    unlinkat(at.0, at.1, AtFlags::REMOVEDIR)
}

/// When the newest of the directory `path` and all it holds was last changed;
/// nothing where it is not there.
pub(crate) fn newest(
    directory: &Directory,
    path: &Below,
) -> Result<Option<SystemTime>, FilesError> {
    let Some(here) = found(walked(directory, path))? else {
        return Ok(None);
    };
    match changed((&here, OsStr::new(path.name()))) {
        Ok(newest) => Ok(newest),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(refused_at(path.into(), error)),
    }
}

/// [`newest`], of what stands at `at`.
fn changed(at: At<'_>) -> rustix::io::Result<Option<SystemTime>> {
    let looked = look(at)?;
    let mut newest = seen::changed(&looked);
    if is_directory(&looked) {
        let here = open(at)?;
        for name in names(&here)? {
            match changed((&here, OsStr::from_bytes(name.to_bytes()))) {
                Ok(inner) => newest = newest.max(inner),
                // Taken away since its name was read.
                Err(Errno::NOENT) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(newest)
}

/// Puts all that the hidden directory `aside` holds into `into`, which is
/// there, as `plan` says, and takes `aside` away.
///
/// A directory that is not at its place yet is moved there whole, and one that
/// is there is gone into. Nothing is moved before every name was looked at. A
/// refusal after that moves back what was moved, but for a file that went over
/// another.
///
/// It answers what was said where a directory was not flushed, with all of it
/// in its place.
///
/// # Errors
///
/// What was refused, and of which name.
pub(crate) fn put(
    directory: &Directory,
    aside: &Below,
    into: Place<'_>,
    plan: &Plan,
) -> Result<Option<String>, Misplaced> {
    put_through(directory, aside, into, plan, &SYSTEM)
}

/// [`put`], through `calls`.
fn put_through(
    directory: &Directory,
    aside: &Below,
    into: Place<'_>,
    plan: &Plan,
    calls: &Calls<'_>,
) -> Result<Option<String>, Misplaced> {
    let from = stepped(directory, aside.into(), aside.segments(), None)?.here;
    let Reached { here: to, root, .. } = stepped(directory, into, into.segments(), None)?;
    let merge = Merge { plan, root, calls };
    let settled = merge.settled(&from, &[])?;
    merge.checked(&from, &to)?;
    let mut moved = Vec::new();
    let merged = match merge.merged(&from, &to, &[], &mut moved) {
        Ok(merged) => merged,
        Err(misplaced) => {
            merge.undone(&from, &to, &moved);
            return Err(misplaced);
        }
    };
    let tightened = merge.tightened(&to, &moved);
    // All of it is in its place: what is left aside is for a sweep.
    let _ = take_tree(directory, aside);
    let flushed = settled.and(merged).and(tightened);
    Ok(flushed
        .err()
        .map(|error| std::io::Error::from(error).to_string()))
}

/// What was moved to its place: its path, and what it is.
type Moved = (Vec<u8>, Stat);

/// One putting in place.
struct Merge<'a> {
    plan: &'a Plan,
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
    let mut here = top.try_clone().map_err(|_| Errno::MFILE)?;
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
    fn settled(&self, here: &OwnedFd, path: &[u8]) -> Result<Flushed, Misplaced> {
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
                let settled = self.settled(&inner, &joined(path, bytes));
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

    /// Holds that nothing stands in the way of what `from` holds in `to`.
    fn checked(&self, from: &OwnedFd, to: &OwnedFd) -> Result<(), Misplaced> {
        for name in names(from).map_err(broke)? {
            let one = OsStr::from_bytes(name.to_bytes());
            let refused = |misplaced: Misplaced| misplaced.under(shown(name.to_bytes()));
            let standing = match look((to, one)) {
                Ok(standing) => standing,
                Err(Errno::NOENT) => continue,
                Err(error) => return Err(refused(broke(error))),
            };
            let ours = look((from, one)).map_err(|error| refused(broke(error)))?;
            if is_directory(&ours) {
                let (old, new) = (open((from, one)), open((to, one)));
                let old = old.map_err(|error| refused(broke(error)))?;
                let new = new.map_err(|error| refused(broke(error)))?;
                self.owned(&new).map_err(refused)?;
                self.checked(&old, &new).map_err(refused)?;
            } else if !self.plan.replaces {
                return Err(refused(Misplaced::taken()));
            } else if is_directory(&standing) {
                return Err(refused(broke(Errno::ISDIR)));
            }
        }
        Ok(())
    }

    /// Holds the directory `here`, which was there, to be the writer's own
    /// where that is asked.
    fn owned(&self, here: &OwnedFd) -> Result<(), Misplaced> {
        let making = Making {
            kept: self.plan.kept,
            calls: self.calls,
        };
        if !making.kept.owned() {
            return Ok(());
        }
        let owner = Uid::from_raw_unchecked(fstat(here).map_err(broke)?.st_uid);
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
    /// it stands there still. What cannot be moved back stays.
    fn undone(&self, from: &OwnedFd, to: &OwnedFd, moved: &[Moved]) {
        for (path, looked) in moved.iter().rev() {
            let (Ok((old, name)), Ok((new, _))) = (reached(from, path), reached(to, path)) else {
                continue;
            };
            let standing = (&new, name);
            if look(standing).is_ok_and(|now| same(&now, looked)) {
                let _ = moved_to(standing, (&old, name), looked, self.calls);
            }
        }
    }

    /// Gives each directory that was `moved` below `to` the mode that takes
    /// rights from its owner, the innermost first. One that was there keeps
    /// its own.
    fn tightened(&self, to: &OwnedFd, moved: &[Moved]) -> Flushed {
        let mut way = Ok(());
        for (path, restored) in self.plan.directories.iter().rev() {
            let Some(bits) = restored.mode.filter(|bits| bits & OWNERS != OWNERS) else {
                continue;
            };
            if moved.iter().any(|(whole, _)| lies_in(path, whole)) {
                let tightened = reached(to, path)
                    .and_then(|(above, name)| open((&above, name)))
                    .and_then(|here| {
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
