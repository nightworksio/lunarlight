//! What gives a file its name on Unix only where nothing stands at it: in
//! one step where the file system has one, and otherwise in the steps that
//! come closest to it.
//!
//! A file system may have no rename that refuses to replace: NFS, one
//! mounted through FUSE, FAT on some systems. Every one of them refuses a
//! name that is taken in some call, and the name is asked for by that call:
//!
//! 1. The rename that refuses to replace. What is moved is at one name
//!    alone at every moment.
//! 2. A hard link, for a file. It is at both names, whole, until the old
//!    one is taken away, and a crash between the two leaves both.
//! 3. The name is taken first, by an empty file or an empty directory made
//!    only where nothing stands, and the rename goes over that. Nothing is
//!    half written, but a reader in between sees it empty, and so does one
//!    after a crash there. Who writes over the empty file in that moment is
//!    looked for, and may still lose what they wrote: no call refuses it.

use std::ffi::OsStr;

use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Mode, Stat, renameat, statat, unlinkat};
use rustix::io::Errno;

use super::Calls;

/// What one without hard links answers a link with: that it is not permitted,
/// as Linux says of FAT, or what [`UNKNOWN`] holds.
const LINKLESS: [Errno; 5] = [
    Errno::PERM,
    Errno::INVAL,
    Errno::NOSYS,
    Errno::NOTSUP,
    Errno::OPNOTSUPP,
];

/// What a file system answers that does not know the rename that refuses to
/// replace: that it is not valid, not there, or not supported.
const UNKNOWN: [Errno; 4] = [Errno::INVAL, Errno::NOSYS, Errno::NOTSUP, Errno::OPNOTSUPP];

/// A name, in the directory it is in.
pub(super) type At<'a> = (&'a OwnedFd, &'a OsStr);

/// What is done where the name can be taken by something empty alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hollow {
    /// It is, a file with this mode.
    Taken(Mode),
    /// The name is not given, and is refused as `ENOTSUP`.
    Refused,
}

/// How what was given a name stands at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placed {
    /// Its old name is gone.
    Moved,
    /// It has its old name as well, which is the caller's to take away.
    Both,
}

/// Gives what stands at `from`, which was `looked` at, the name `to`, where
/// nothing stands there. `hollow` says whether an empty file may take the name
/// first.
///
/// # Errors
///
/// `EEXIST`, or `ENOTEMPTY`, where something stands at `to`, which is left
/// as it is, and what the system refused otherwise, with nothing at `to`.
pub(super) fn placed(
    from: At<'_>,
    to: At<'_>,
    looked: &Stat,
    hollow: Hollow,
    calls: &Calls<'_>,
) -> rustix::io::Result<Placed> {
    match (calls.place)(from.0, from.1, to.0, to.1) {
        Err(error) if UNKNOWN.contains(&error) => {}
        answer => return answer.map(|()| Placed::Moved),
    }
    if FileType::from_raw_mode(looked.st_mode) == FileType::Directory {
        (calls.make)(to.0, to.1, Mode::RWXU)?;
        return over_empty(from, to, AtFlags::REMOVEDIR);
    }
    match (calls.link)(from.0, from.1, to.0, to.1) {
        Ok(()) => Ok(Placed::Both),
        // A file system reached over a network may make the link, lose its
        // answer and ask again, and is told that the name is taken: by this
        // very file, which has one name more than it had.
        Err(Errno::EXIST) if is_linked(to, looked) => Ok(Placed::Both),
        Err(Errno::EXIST) => Err(Errno::EXIST),
        // A file system without links says so in many ways, and whatever
        // else it refused the link for, the next step is refused for too.
        Err(error) => {
            let bits = match hollow {
                Hollow::Taken(bits) => bits,
                Hollow::Refused if LINKLESS.contains(&error) => return Err(Errno::NOTSUP),
                Hollow::Refused => return Err(error),
            };
            drop((calls.create)(to.0, to.1, bits)?);
            if !is_hollow(to) {
                // Somebody wrote there since: it is theirs.
                return Err(Errno::EXIST);
            }
            over_empty(from, to, AtFlags::empty())
        }
    }
}

/// Moves `from` over the empty file or directory that took the name `to`,
/// which is taken away, as `how` says, where that is refused.
///
/// A rename of a directory goes over an empty one alone, so one that
/// somebody put something in since is refused and left.
fn over_empty(from: At<'_>, to: At<'_>, how: AtFlags) -> rustix::io::Result<Placed> {
    let moved = renameat(from.0, from.1, to.0, to.1);
    if moved.is_err() && (how == AtFlags::REMOVEDIR || is_hollow(to)) {
        // The refusal of the move is the one to report.
        let _ = unlinkat(to.0, to.1, how);
    }
    moved.map(|()| Placed::Moved)
}

/// Whether an empty plain file stands at `at`.
fn is_hollow(at: At<'_>) -> bool {
    statat(at.0, at.1, AtFlags::SYMLINK_NOFOLLOW).is_ok_and(|standing| {
        FileType::from_raw_mode(standing.st_mode) == FileType::RegularFile && standing.st_size == 0
    })
}

/// Whether the file at `at` is the one that was `looked` at, with a name
/// more than it had then.
fn is_linked(at: At<'_>, looked: &Stat) -> bool {
    statat(at.0, at.1, AtFlags::SYMLINK_NOFOLLOW)
        .is_ok_and(|standing| same(&standing, looked) && standing.st_nlink > looked.st_nlink)
}

/// Whether two looks are of one file: the same device and the same number
/// on it.
pub(super) fn same(one: &Stat, other: &Stat) -> bool {
    one.st_dev == other.st_dev && one.st_ino == other.st_ino
}

/// Whether `now`, a look after a move, is of what was `looked` at before it.
///
/// Apple's FAT and exFAT keep a file by where its first bytes are, and give one
/// that has none another number each time it is moved. So an empty file is the
/// one that was looked at where it is as empty, as old and as anybody's: there
/// is nothing in which another would differ.
pub(super) fn is_moved(now: &Stat, looked: &Stat) -> bool {
    let empty = |stat: &Stat| {
        FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile && stat.st_size == 0
    };
    let told = |stat: &Stat| {
        (
            stat.st_dev,
            stat.st_mode,
            stat.st_uid,
            stat.st_gid,
            stat.st_mtime,
        )
    };
    same(now, looked) || (empty(now) && empty(looked) && told(now) == told(looked))
}

#[cfg(test)]
mod tests;
