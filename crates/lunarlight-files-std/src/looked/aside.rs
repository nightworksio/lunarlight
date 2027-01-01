//! What is made aside until all of it is there, where there is no handle to
//! reach a directory by: each name is looked at, as every step is there.
//!
//! No directory is flushed, as [`looked`](super) says, and neither an owner nor
//! a mode is given.

use std::fs::{File, FileTimes};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use lunarlight_files::{Below, FilesError, FilesErrorKind, Kept, Place, Separators};

use super::more::{self, Placed, What, placed};
use super::{Calls, SYSTEM, io, walked};
use crate::aside::{Misplaced, Plan, joined};
use crate::{Directory, found, unready};

/// The hidden directory an archive is made in, and the directory it was made
/// in, which the archive goes into.
///
/// Each is reached by its name again for every call, as there is no handle to
/// reach what is in a directory by. So whoever may rename it in the directory
/// above can put another at its name between two calls.
pub(crate) struct Hidden {
    directory: Directory,
    at: Below,
    /// How many steps of the way to the archive's place were there.
    pub(crate) stood: usize,
}

/// The path of `segments`, which were checked as they were read.
fn path_of(segments: &[String]) -> Result<Below, FilesError> {
    Below::with(&segments.join("/"), Separators::Both)
        .map_err(|error| FilesError::at(FilesErrorKind::Refused, Place::Root, error))
}

impl Hidden {
    /// A directory made under a hidden name in the deepest on the way to
    /// `into` that is there; nothing where that name is taken.
    pub(crate) fn make(
        directory: &Directory,
        into: Place<'_>,
        kept: Kept,
    ) -> Result<Option<Self>, FilesError> {
        let way = into.segments();
        let mut stood = way.len();
        while let Some(here) = way.get(..stood).filter(|here| !here.is_empty()) {
            if more::exists(directory, &path_of(here)?, &|| ())? {
                break;
            }
            stood = stood.saturating_sub(1);
        }
        if stood < way.len() && !kept.makes() {
            return Err(FilesError::at(FilesErrorKind::Absent, into, ""));
        }
        let mut segments = way.get(..stood).unwrap_or_default().to_vec();
        segments.push(directory.staging("unpacked"));
        let at = path_of(&segments)?;
        let made = more::make_directory(directory, &at, kept.making(false), &|| ())?;
        Ok(made.then(|| Self {
            directory: directory.clone(),
            at,
            stood,
        }))
    }

    /// `path` in it, from the root.
    fn path(&self, path: &Below) -> Result<Below, FilesError> {
        path_of(&[self.at.segments(), path.segments()].concat())
    }

    /// The directory `path` in it, made where it is not there.
    pub(crate) fn make_directory(&self, path: &Below, kept: Kept) -> Result<(), FilesError> {
        more::make_directory(&self.directory, &self.path(path)?, kept, &|| ()).map(|_| ())
    }

    /// The file `path` in it, made new and held open; nothing where its name
    /// is taken.
    pub(crate) fn create(&self, path: &Below, kept: Kept) -> Result<Option<File>, FilesError> {
        more::create_open(&self.directory, &self.path(path)?, kept, &|| ())
    }

    /// Takes the file `path` in it away.
    pub(crate) fn remove(&self, path: &Below) -> Result<(), FilesError> {
        super::remove(&self.directory, &self.path(path)?, &|| ()).map(|_| ())
    }

    /// Has it changed a moment ago, by a directory `name` that comes and goes.
    pub(crate) fn touch(&self, name: &str) -> Result<(), FilesError> {
        let path = path_of(&[self.at.segments(), &[name.to_owned()]].concat())?;
        more::make_directory(&self.directory, &path, Kept::PRIVATE, &|| ())?;
        super::remove_directory(&self.directory, &path, &|| ()).map(|_| ())
    }

    /// Takes it away with all it holds.
    pub(crate) fn take_away(self) {
        // Nobody is left to tell: a sweep takes away what this cannot.
        if let Ok(here) = walked(&self.directory, &self.at, None, &SYSTEM) {
            let _ = std::fs::remove_dir_all(here.join(self.at.name()));
        }
    }

    /// Puts all it holds into the directory above it, as `plan` says, and
    /// takes it away, as the way of Unix does. No directory is flushed, so it
    /// never says that one was not.
    ///
    /// # Errors
    ///
    /// What was refused, and of which name.
    pub(crate) fn put(self, plan: &Plan) -> Result<Option<String>, Misplaced> {
        self.put_through(plan, &SYSTEM).map(|()| None)
    }

    /// [`Hidden::put`], through `calls`.
    fn put_through(self, plan: &Plan, calls: &Calls<'_>) -> Result<(), Misplaced> {
        let put = self.merged(plan, calls);
        // What was moved back is in it, and goes with it.
        self.take_away();
        put
    }

    fn merged(&self, plan: &Plan, calls: &Calls<'_>) -> Result<(), Misplaced> {
        let to = walked(&self.directory, &self.at, None, calls)?;
        let from = to.join(self.at.name());
        let merge = Merge { plan, calls };
        merge.settled(&from, &[])?;
        merge.checked(&from, &to, &[])?;
        let mut moved = Vec::new();
        merge.merged(&from, &to, &mut moved).inspect_err(|_| {
            merge.undone(&moved);
        })
    }
}

/// Takes away the directory `path` with all it holds, following no link, where
/// the newest of that was changed before `before`, and answers whether it did.
pub(crate) fn take_old(
    directory: &Directory,
    path: &Below,
    before: SystemTime,
) -> Result<bool, FilesError> {
    let Some(here) = found(walked(directory, path, None, &SYSTEM))? else {
        return Ok(false);
    };
    let at = here.join(path.name());
    let old = newest(&at).and_then(|newest| {
        if newest >= before {
            return Ok(false);
        }
        std::fs::remove_dir_all(&at).map(|()| true)
    });
    match old {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        old => old.map_err(|error| unready(path, error)),
    }
}

/// What was `asked` of something whose name was read: nothing where that was
/// taken away since.
fn still<T>(asked: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match asked {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        asked => asked.map(Some),
    }
}

/// When the newest of what stands at `at` and all it holds was last changed.
fn newest(at: &Path) -> std::io::Result<SystemTime> {
    let looked = std::fs::symlink_metadata(at)?;
    let mut newest_yet = looked.modified()?;
    if looked.is_dir() {
        for name in names(at)? {
            let inner = still(newest(&at.join(name)))?;
            newest_yet = newest_yet.max(inner.unwrap_or(newest_yet));
        }
    }
    Ok(newest_yet)
}

/// The names the directory `at` holds, in order. Each is text: none that is
/// not is made aside here.
fn names(at: &Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(at)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// What was moved: where it stood, where it stands, and what it is.
type Moved = (PathBuf, PathBuf, What);

/// One putting in place.
struct Merge<'a> {
    plan: &'a Plan,
    calls: &'a Calls<'a>,
}

/// What the platform refused, of no name yet.
fn broke(error: &Error) -> Misplaced {
    io(Place::Root, error).into()
}

/// The refusal of a directory whose name a file or a link has.
fn no_directory() -> Misplaced {
    Misplaced::refused(
        FilesErrorKind::Escaped,
        "a file or a link stands at its name",
    )
}

/// `FILE_WRITE_ATTRIBUTES`, the one right that setting a time asks for.
#[cfg(windows)]
const WRITE_ATTRIBUTES: u32 = 0x0100;

/// `FILE_FLAG_BACKUP_SEMANTICS`, by which alone Windows opens a directory, and
/// `FILE_FLAG_OPEN_REPARSE_POINT`, by which it opens what stands at the name
/// and not what that leads to.
#[cfg(windows)]
const ITSELF: u32 = 0x0220_0000;

/// The directory `at`, opened so that its time can be set.
fn held(at: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        options.access_mode(WRITE_ATTRIBUTES).custom_flags(ITSELF);
    }
    #[cfg(not(windows))]
    options.read(true);
    options.open(at)
}

/// Whether `error` says that something stands at a name.
fn is_taken(error: &Error) -> bool {
    let kind = error.kind();
    kind == ErrorKind::AlreadyExists || kind == ErrorKind::DirectoryNotEmpty
}

/// Gives `what` stands at `from` the name `to` and that name alone, where
/// nothing stands there.
fn moved_to(from: &Path, to: &Path, what: What, calls: &Calls<'_>) -> std::io::Result<()> {
    if placed(from, to, what, calls)? == Placed::Both
        && let Err(error) = std::fs::remove_file(from)
    {
        let _ = std::fs::remove_file(to);
        return Err(error);
    }
    Ok(())
}

impl Merge<'_> {
    /// Gives each directory in `here`, whose path is `path`, the time it is to
    /// have, the innermost first, and then `here` its own.
    fn settled(&self, here: &Path, path: &[u8]) -> Result<(), Misplaced> {
        for name in names(here).map_err(|error| broke(&error))? {
            let at = here.join(&name);
            if at.is_dir() {
                self.settled(&at, &joined(path, name.as_bytes()))
                    .map_err(|misplaced| misplaced.under(name))?;
            }
        }
        let restored = self.plan.directories.get(path);
        if let Some(modified) = restored.and_then(|restored| restored.modified) {
            let times = FileTimes::new().set_modified(modified);
            held(here)
                .and_then(|held| held.set_times(times))
                .map_err(|error| broke(&error))?;
        }
        Ok(())
    }

    /// Holds that nothing stands in the way of what `from` holds in `to`, whose
    /// path is `path`.
    fn checked(&self, from: &Path, to: &Path, path: &[u8]) -> Result<(), Misplaced> {
        for name in names(from).map_err(|error| broke(&error))? {
            let (old, new) = (from.join(&name), to.join(&name));
            let inner = joined(path, name.as_bytes());
            let standing = still((self.calls.look)(&new));
            let way = match (
                old.is_dir(),
                standing.map_err(|error| broke(&error).under(&name))?,
            ) {
                (_, None) => self.named(&old, &inner),
                (true, Some(standing)) if standing.is_dir() => self.checked(&old, &new, &inner),
                (true, Some(_)) => Err(no_directory()),
                (false, _) if !self.plan.replaces => Err(Misplaced::taken()),
                (false, Some(standing)) if standing.is_dir() => {
                    Err(broke(&ErrorKind::IsADirectory.into()))
                }
                (false, Some(_)) => Ok(()),
            };
            way.map_err(|misplaced| misplaced.under(name))?;
        }
        Ok(())
    }

    /// Holds that the archive names the directory `here`, whose path is `path`,
    /// and each in it, where none is to be made that it does not.
    fn named(&self, here: &Path, path: &[u8]) -> Result<(), Misplaced> {
        if self.plan.makes || !here.is_dir() {
            return Ok(());
        }
        if !self.plan.directories.contains_key(path) {
            return Err(Misplaced::refused(
                FilesErrorKind::Absent,
                "it is not there, and no directory is to be made on the way",
            ));
        }
        for name in names(here).map_err(|error| broke(&error))? {
            self.named(&here.join(&name), &joined(path, name.as_bytes()))
                .map_err(|misplaced| misplaced.under(name))?;
        }
        Ok(())
    }

    /// Moves all that `from` holds into `to`, and notes in `moved` what was
    /// moved whole.
    fn merged(&self, from: &Path, to: &Path, moved: &mut Vec<Moved>) -> Result<(), Misplaced> {
        for name in names(from).map_err(|error| broke(&error))? {
            self.merged_one(&from.join(&name), &to.join(&name), moved)
                .map_err(|misplaced| misplaced.under(name))?;
        }
        Ok(())
    }

    /// [`merged`](Self::merged), of what stands at `old` alone.
    fn merged_one(&self, old: &Path, new: &Path, moved: &mut Vec<Moved>) -> Result<(), Misplaced> {
        let what = if old.is_dir() {
            What::Directory
        } else {
            What::File
        };
        match moved_to(old, new, what, self.calls) {
            Ok(()) => {
                moved.push((old.to_path_buf(), new.to_path_buf(), what));
                Ok(())
            }
            Err(error) if !is_taken(&error) => Err(broke(&error)),
            Err(_) if what == What::Directory => match (self.calls.look)(new) {
                Ok(standing) if standing.is_dir() => self.merged(old, new, moved),
                _ => Err(no_directory()),
            },
            Err(_) if self.plan.replaces => {
                (self.calls.rename)(old, new).map_err(|error| broke(&error))
            }
            Err(_) => Err(Misplaced::taken()),
        }
    }

    /// Moves back what was `moved`, the last first. What cannot be moved back
    /// stays.
    fn undone(&self, moved: &[Moved]) {
        for (old, new, what) in moved.iter().rev() {
            let _ = moved_to(new, old, *what, self.calls);
        }
    }
}

#[cfg(test)]
mod tests;
