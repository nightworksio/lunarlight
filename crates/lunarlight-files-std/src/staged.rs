//! A file written a piece at a time under a hidden name, and what a crash
//! left of one.

use std::fmt;
use std::future::{Future, ready};
use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, DynStaged, FilesError, FilesErrorKind, Kept, Place, Staged, StagedFiles, Walk,
};

use crate::{Directory, failed, platform};

/// What ends the hidden name of a file being written.
const WRITING: &str = ".writing";

/// How many levels below the root a sweep looks: past any tree a program
/// keeps, and a bound all the same.
const DEPTH: usize = 256;

/// How many files one look of a sweep names.
const PAGE: usize = 10_000;

/// Whether `name` is one a write or a staged file is given until it lands,
/// `.<name>.<process>.<count>.writing`: a file called so by hand is taken for
/// one.
fn is_hidden(name: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let inner = name
        .strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(WRITING));
    let Some((rest, count)) = inner.and_then(|inner| inner.rsplit_once('.')) else {
        return false;
    };
    let named = rest.rsplit_once('.');
    number(count) && named.is_some_and(|(name, process)| !name.is_empty() && number(process))
}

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

impl Directory {
    /// What [`StagedFiles::stage`] does, on this thread.
    ///
    /// # Errors
    ///
    /// As [`StagedFiles::stage`] says.
    pub fn stage_blocking(&self, path: &Below, kept: Kept) -> Result<StagedFile, FilesError> {
        Ok(StagedFile {
            path: path.clone(),
            stage: Some(platform::stage(self, path, kept, &|| ())?),
        })
    }

    /// What [`StagedFiles::sweep`] does, on this thread: every file below the
    /// root is looked at by its name, and one of a hidden name a write gives
    /// is taken away where it was last written before `before`.
    ///
    /// # Errors
    ///
    /// As [`Files::walk`](lunarlight_files::Files::walk) is refused, one of a
    /// directory that lies more than 256 levels down among them.
    pub fn sweep_blocking(&self, before: SystemTime, most: usize) -> Result<usize, FilesError> {
        let walk = Walk::deep()
            .within_depth(DEPTH)
            .at_most(usize::MAX)
            .by(PAGE);
        let mut left = Vec::new();
        let mut after = Some(Cursor::start());
        while let Some(cursor) = after.take() {
            let page = self.walk_blocking(Place::Root, walk, &cursor)?;
            let Some((found, next)) = page.map(lunarlight_files::Walked::into_parts) else {
                break;
            };
            let found = found.into_iter().map(lunarlight_files::Found::into_path);
            left.extend(found.filter(|path| is_hidden(path.name())));
            after = next;
        }
        let mut swept = 0_usize;
        for path in left {
            if swept >= most {
                break;
            }
            let written = self.modified_blocking(&path)?;
            if written.is_some_and(|at| at < before) && self.remove_blocking(&path)? {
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
