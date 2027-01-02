//! A file written a piece at a time under a hidden name, and what a crash
//! left of one.

use std::fmt;
use std::future::{Future, ready};
use std::time::SystemTime;

use lunarlight_files::{
    Below, DynStaged, EntryKind, FilesError, FilesErrorKind, Kept, Place, Staged, StagedFiles,
};

use crate::hidden::{unhidden, writer_of};
use crate::{Directory, failed, platform};

/// How many levels below the root a sweep looks: past any tree a program
/// keeps, and a bound all the same.
const MOST_DEPTH: usize = 256;

/// A file being written below a [`Directory`], which
/// [`Directory::stage_blocking`] made: under a hidden name beside its place,
/// held open, until it lands.
///
/// Let go of before it landed, it is taken away at once. A process that dies
/// leaves it, and [`Directory::sweep_blocking`] takes it away.
pub struct StagedFile {
    path: Below,
    /// The file, until it landed or was given up on.
    stage: Option<platform::Stage>,
}

impl fmt::Debug for StagedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StagedFile")
            .field("path", &self.path)
            .field("open", &self.stage.is_some())
            .finish()
    }
}

impl StagedFile {
    /// The path it is for.
    #[must_use]
    pub const fn path(&self) -> &Below {
        &self.path
    }

    /// The file, taken: what is not put back is spent.
    fn taken(&mut self) -> Result<platform::Stage, FilesError> {
        self.stage.take().ok_or_else(|| {
            failed(
                FilesErrorKind::Refused,
                &self.path,
                "the file is no longer being written",
            )
        })
    }

    /// What [`Staged::add`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Staged::add`] says.
    pub fn add_blocking(&mut self, piece: &[u8]) -> Result<(), FilesError> {
        let mut stage = self.taken()?;
        match stage.add(&self.path, piece) {
            Ok(()) => {
                self.stage = Some(stage);
                Ok(())
            }
            Err(error) => {
                // The refusal of the piece is the one to report.
                let _ = stage.take_away(&self.path);
                Err(error)
            }
        }
    }

    /// What [`Staged::land`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Staged::land`] says.
    pub fn land_blocking(&mut self) -> Result<(), FilesError> {
        self.taken()?.land(&self.path)
    }

    /// What [`Staged::abandon`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`Staged::abandon`] says.
    pub fn abandon_blocking(&mut self) -> Result<(), FilesError> {
        self.taken()?.take_away(&self.path)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if let Some(stage) = self.stage.take() {
            // Nobody is left to tell: a sweep takes away what this cannot.
            let _ = stage.take_away(&self.path);
        }
    }
}

impl Staged for StagedFile {
    fn add(&mut self, piece: Vec<u8>) -> impl Future<Output = Result<(), FilesError>> + Send {
        ready(self.add_blocking(&piece))
    }

    fn land(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send {
        ready(self.land_blocking())
    }

    fn abandon(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send {
        ready(self.abandon_blocking())
    }
}

/// Whether a file was `removed`. One that a power cut brings back is there for
/// the next sweep, so whether the removal reached the disk is nobody's concern.
fn flushed_or_not(removed: Result<bool, FilesError>) -> Result<bool, FilesError> {
    match removed {
        Err(error) if error.reason() == FilesErrorKind::Unflushed => Ok(true),
        removed => removed,
    }
}

impl Directory {
    /// Whether a sweep takes away a file called `name`, once it is old.
    fn sweeps(&self, name: &str) -> bool {
        writer_of(name).is_some_and(|by| self.every || self.writer.as_deref() == Some(by))
    }

    /// What stands below the root under a hidden name this directory's sweep
    /// takes away: each file, and each directory an archive is unpacked aside
    /// in. No hidden directory is gone into, as all it holds is its own.
    fn left(&self) -> Result<Vec<(Below, EntryKind)>, FilesError> {
        let mut left = Vec::new();
        let mut places: Vec<Option<Below>> = vec![None];
        while let Some(place) = places.pop() {
            let listed = self.list_blocking(Place::from(place.as_ref()), usize::MAX)?;
            for entry in listed.unwrap_or_default() {
                let at = place.as_ref().map_or_else(
                    || entry.name().to_owned(),
                    |place| format!("{place}/{}", entry.name()),
                );
                // No path reaches a name that is no text, or that is none of a
                // path's.
                let Some(path) = Below::new(&at).ok().filter(|_| entry.is_text()) else {
                    continue;
                };
                match entry.kind() {
                    kind @ (EntryKind::File | EntryKind::Directory)
                        if writer_of(entry.name()).is_some() =>
                    {
                        if self.sweeps(entry.name()) {
                            left.push((path, kind));
                        }
                    }
                    EntryKind::Directory if path.segments().len() > MOST_DEPTH => {
                        return Err(FilesError::too_deep(&path, MOST_DEPTH));
                    }
                    EntryKind::Directory => places.push(Some(path)),
                    _ => {}
                }
            }
        }
        Ok(left)
    }

    /// Takes away the file at `path`, and answers whether one was there.
    fn swept(&self, path: &Below) -> Result<bool, FilesError> {
        flushed_or_not(self.remove_blocking(path))
    }

    /// What [`StagedFiles::stage`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`StagedFiles::stage`] says.
    pub fn stage_blocking(&self, path: &Below, kept: Kept) -> Result<StagedFile, FilesError> {
        unhidden(path)?;
        Ok(StagedFile {
            path: path.clone(),
            stage: Some(platform::stage(self, path, kept, &|| ())?),
        })
    }

    /// What [`StagedFiles::sweep`] does, on this thread: every file below the
    /// root is looked at by its name, and one of a hidden name this
    /// directory's writer gives is taken away where it was last written before
    /// `before`, as is the directory an archive was unpacked aside in where the
    /// newest in it was: the writer [`writing_as`](Self::writing_as) names, or any,
    /// with [`sweeping_every_writer`](Self::sweeping_every_writer).
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::Unsupported`] where neither was said, with nothing
    /// looked at; [`FilesErrorKind::TooDeep`] for a directory that lies more
    /// than 256 levels down; and as
    /// [`Files::list`](lunarlight_files::Files::list) is refused.
    pub fn sweep_blocking(&self, before: SystemTime, most: usize) -> Result<usize, FilesError> {
        if self.writer.is_none() && !self.every {
            return Err(FilesError::at(
                FilesErrorKind::Unsupported,
                Place::Root,
                "nothing says which of the hidden files are this program's",
            ));
        }
        let mut swept = 0_usize;
        for (path, kind) in self.left()? {
            if swept >= most {
                break;
            }
            let gone = if kind == EntryKind::Directory {
                platform::aside::take_old(self, &path, before)?
            } else {
                let written = self.modified_blocking(&path)?;
                written.is_some_and(|at| at < before) && self.swept(&path)?
            };
            if gone {
                swept = swept.saturating_add(1);
            }
        }
        Ok(swept)
    }
}

impl StagedFiles for Directory {
    fn stage(
        &self,
        path: &Below,
        kept: Kept,
    ) -> impl Future<Output = Result<Box<dyn DynStaged>, FilesError>> + Send {
        let staged = self.stage_blocking(path, kept);
        ready(staged.map(|staged| Box::new(staged) as Box<dyn DynStaged>))
    }

    fn sweep(
        &self,
        before: SystemTime,
        most: usize,
    ) -> impl Future<Output = Result<usize, FilesError>> + Send {
        ready(self.sweep_blocking(before, most))
    }
}

#[cfg(test)]
mod tests;
