//! The files of one commit as the files port, which they only read.

use std::fmt;
use std::future::{Future, ready};
use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, Entry, Files, FilesError, FilesErrorKind, Kept, Place, Walk, Walked,
};
use lunarlight_http::Http;

use crate::commit::CommitFiles;

/// The files of one commit as [`Files`], for code that takes any files and
/// only reads through them: [`CommitFiles::read_only`] makes it.
///
/// Every call that reads is [`CommitFiles`]'s own. Every call that changes
/// something, a write, a file made, a removal, a move, a directory made or
/// taken away, is refused as [`Unsupported`](FilesErrorKind::Unsupported)
/// before any request is sent, whatever stands at the path, so nothing is
/// changed and the forge is asked nothing. Code that may write is better
/// given files that can, as it learns of this only where it runs.
///
/// ```
/// use lunarlight_files::{Below, Files, FilesError};
/// use lunarlight_files_forge::CommitFiles;
/// use lunarlight_forge::Repository;
/// use lunarlight_http::Http;
///
/// /// The settings any files hold.
/// async fn settings<F: Files>(files: &F, at: &Below) -> Result<Option<Vec<u8>>, FilesError> {
///     files.read(at, 65_536).await
/// }
///
/// /// Those a commit holds.
/// async fn of_commit<H: Http>(
///     repository: Repository,
///     commit: &str,
///     at: &Below,
///     http: H,
/// ) -> Result<Option<Vec<u8>>, FilesError> {
///     let files = CommitFiles::new(repository, commit, http)?.read_only();
///     settings(&files, at).await
/// }
/// ```
pub struct ReadOnlyCommitFiles<H>(CommitFiles<H>);

impl<H> ReadOnlyCommitFiles<H> {
    /// The files it reads, for the calls the port has none for, such as
    /// [`CommitFiles::read_many`].
    #[must_use]
    pub const fn commit_files(&self) -> &CommitFiles<H> {
        &self.0
    }
}

impl<H> CommitFiles<H> {
    /// The same files as [`Files`](lunarlight_files::Files), each call that
    /// changes something refused.
    #[must_use]
    pub const fn read_only(self) -> ReadOnlyCommitFiles<H> {
        ReadOnlyCommitFiles(self)
    }
}

/// The commit's files it reads, and whatever sends their requests left
/// out.
impl<H> fmt::Debug for ReadOnlyCommitFiles<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ReadOnlyCommitFiles").field(&self.0).finish()
    }
}

/// The refusal of a call that changes `path`, at once.
fn unchanged<T: Send>(path: &Below) -> impl Future<Output = Result<T, FilesError>> + Send {
    ready(Err(FilesError::new(
        FilesErrorKind::Unsupported,
        path,
        "a commit never changes: its files are only read",
    )))
}

impl<H: Http> Files for ReadOnlyCommitFiles<H> {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        self.0.read(path, most).await
    }

    async fn write(&self, path: &Below, _: Vec<u8>, _: Kept) -> Result<(), FilesError> {
        unchanged(path).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        unchanged(path).await
    }

    async fn create(&self, path: &Below, _: Vec<u8>, _: Kept) -> Result<bool, FilesError> {
        unchanged(path).await
    }

    async fn rename(&self, from: &Below, _: &Below, _: Kept) -> Result<bool, FilesError> {
        unchanged(from).await
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.exists(path).await
    }

    async fn make_directory(&self, path: &Below, _: Kept) -> Result<bool, FilesError> {
        unchanged(path).await
    }

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        unchanged(path).await
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        self.0.list(directory, most).await
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        self.0.walk(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.0.modified(path).await
    }
}
