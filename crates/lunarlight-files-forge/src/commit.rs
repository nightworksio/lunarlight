//! The files of one commit, read and never written.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, Entry, Files as _, FilesError, FilesErrorKind, Place, Walk, Walked,
};
use lunarlight_forge::Repository;
use lunarlight_http::{Http, run};

use crate::branch::{BranchFiles, failed};
use crate::port::Held;
use crate::walked::commit;

/// What GitHub answers of a commit whose id is written as one and that it
/// does not hold, where the other forges answer `404`.
const UNPROCESSABLE: u16 = 422;

/// The files of one commit of a repository on GitHub, GitLab or Forgejo,
/// below its root or a directory of it: what a caller reads that was handed
/// a commit, by a webhook, a pull request or a run, and not a branch.
///
/// A commit never changes, so there is nothing to write here, and this is no
/// [`Files`](lunarlight_files::Files): each call reads, and what one answers
/// is what any later one does. Nor is the branch's head asked for, so a read
/// of many files costs a request less than a branch's, and what it read is
/// kept as [`BranchFiles`] keeps it.
///
/// The files are as the commit holds them. No name is kept for a marker or
/// a guard, so a `.gitkeep` is a file like any other. A link or a submodule
/// is not followed.
///
/// A commit the forge does not hold, or does not show the token, is refused
/// as [`Absent`](FilesErrorKind::Absent), and never read as one that holds
/// nothing: a call that finds nothing asks once whether the commit is there.
///
/// ```
/// use lunarlight_files::{Below, FilesError};
/// use lunarlight_files_forge::CommitFiles;
/// use lunarlight_forge::Repository;
/// use lunarlight_http::Http;
///
/// /// What each of `paths` held at `commit`.
/// async fn held<H: Http>(
///     repository: Repository,
///     commit: &str,
///     paths: &[Below],
///     http: H,
/// ) -> Result<Vec<Option<Vec<u8>>>, FilesError> {
///     let files = CommitFiles::new(repository, commit, http)?;
///     files.read_many(paths, 65_536).await
/// }
/// ```
pub struct CommitFiles<H> {
    files: BranchFiles<H>,
    /// Whether the forge is known to hold the commit.
    there: AtomicBool,
}

impl<H> CommitFiles<H> {
    /// The files at the root of the commit `sha` of `repository`, whose
    /// requests are sent through `http` with the token `repository`'s API
    /// holds.
    ///
    /// # Errors
    ///
    /// [`Refused`](FilesErrorKind::Refused) where `sha` is not a commit's
    /// whole id, forty hexadecimal digits or sixty-four in lower case: a
    /// branch, a tag or a shortened id names one commit now and another
    /// later.
    pub fn new(repository: Repository, sha: &str, http: H) -> Result<Self, FilesError> {
        if !commit(sha) {
            return Err(FilesError::at(
                FilesErrorKind::Refused,
                Place::Root,
                "the commit is not named by its whole id",
            ));
        }
        Ok(Self {
            files: BranchFiles::pinned(repository, sha, http),
            there: AtomicBool::new(false),
        })
    }

    /// The same files, rooted at `directory` of the commit: every path is
    /// read below it, and nothing else of the commit is reached.
    #[must_use]
    pub fn below(self, directory: &Below) -> Self {
        Self {
            files: self.files.below(directory),
            ..self
        }
    }

    /// The commit's id.
    #[must_use]
    pub fn commit(&self) -> &str {
        self.files.reference()
    }
}

impl<H: Http> CommitFiles<H> {
    /// What `path` holds, where it is a file of at most `most` bytes;
    /// nothing where it, or a directory on the way, is not there.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where what stands there, or on
    /// the way, is no file; [`TooLarge`](FilesErrorKind::TooLarge) where it
    /// holds more; [`Absent`](FilesErrorKind::Absent) where the commit is
    /// not there; and as the forge refuses.
    pub async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        let read = self.files.read(path, most).await?;
        self.vouched(read, Option::is_none).await
    }

    /// What each of `paths` holds, in the order asked, as
    /// [`read`](Self::read) reads one: in as few requests as
    /// [`BranchFiles::held_many`] reads a branch's, but for the head, which
    /// is not asked for. The tree below the root is listed once and the
    /// files are read together, on GitHub up to
    /// [`MOST_TEXTS`](lunarlight_forge::MOST_TEXTS) in one query, and a blob
    /// read before is not read again on GitHub and Forgejo.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) refuses any one of the paths: the first
    /// refused is the call's refusal, and nothing of the rest is handed
    /// back.
    pub async fn read_many(
        &self,
        paths: &[Below],
        most: u64,
    ) -> Result<Vec<Option<Vec<u8>>>, FilesError> {
        let held = self.files.held_many(paths, most).await?;
        let read = held
            .into_iter()
            .map(|held| held.map(Held::into_contents))
            .collect();
        let none =
            |read: &Vec<Option<Vec<u8>>>| !read.is_empty() && read.iter().all(Option::is_none);
        self.vouched(read, none).await
    }

    /// Whether a file or a directory stands at `path`.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) is refused, but for a directory, which is
    /// there.
    pub async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        let exists = self.files.exists(path).await?;
        self.vouched(exists, |exists| !exists).await
    }

    /// What `directory` holds, at most `most` names, in order; nothing where
    /// no directory is there.
    ///
    /// # Errors
    ///
    /// As [`Files::list`](lunarlight_files::Files::list) is refused, and
    /// [`Absent`](FilesErrorKind::Absent) where the commit is not there.
    pub async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        let listed = self.files.list(directory, most).await?;
        let none = |listed: &Option<Vec<Entry>>| listed.as_ref().is_none_or(Vec::is_empty);
        self.vouched(listed, none).await
    }

    /// One page of the files below `directory`, going on after `after`, as
    /// [`Files::walk`](lunarlight_files::Files::walk) walks; nothing where no
    /// directory is there.
    ///
    /// # Errors
    ///
    /// As [`Files::walk`](lunarlight_files::Files::walk) is refused, and
    /// [`Absent`](FilesErrorKind::Absent) where the commit is not there.
    pub async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let walked = self.files.walk(directory, walk, after).await?;
        let none = |walked: &Option<Walked>| {
            walked
                .as_ref()
                .is_none_or(|walked| walked.found().is_empty())
        };
        self.vouched(walked, none).await
    }

    /// When the last commit that changed `path`, or anything below it, was
    /// committed, of this commit and those before it; nothing where nothing
    /// is there.
    ///
    /// # Errors
    ///
    /// As [`exists`](Self::exists) is refused, and as the forge refuses.
    pub async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        let modified = self.files.modified(path).await?;
        self.vouched(modified, Option::is_none).await
    }

    /// `found`, once the commit is known to be there, where it is `nothing`:
    /// a forge answers a path of a commit it does not hold as it answers one
    /// that is not there, and a listing of no commit's root with none.
    ///
    /// # Errors
    ///
    /// [`Absent`](FilesErrorKind::Absent) where the commit is not there, and
    /// as the forge refuses the question.
    async fn vouched<T>(
        &self,
        found: T,
        nothing: impl FnOnce(&T) -> bool,
    ) -> Result<T, FilesError> {
        if !nothing(&found) || self.there.load(Ordering::Relaxed) {
            return Ok(found);
        }
        let asked = self
            .files
            .repository
            .commit(self.commit())
            .map_err(|error| failed(Place::Root, &error))?;
        match run(asked, &self.files.http).await {
            Ok(Some(_)) => {
                self.there.store(true, Ordering::Relaxed);
                Ok(found)
            }
            Ok(None) => Err(no_commit()),
            Err(error) if error.status() == Some(UNPROCESSABLE) => Err(no_commit()),
            Err(error) => Err(failed(Place::Root, &error)),
        }
    }
}

/// The refusal of a call of a commit that is not there.
fn no_commit() -> FilesError {
    FilesError::at(
        FilesErrorKind::Absent,
        Place::Root,
        "the commit is not there, or the token is not shown it",
    )
}

impl<H> fmt::Debug for CommitFiles<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommitFiles")
            .field("forge", &self.files.repository.forge())
            .field("repository", &self.files.repository.path())
            .field("commit", &self.commit())
            .field("root", &self.files.rooted())
            .finish_non_exhaustive()
    }
}
