//! Files below a directory of the machine, the disk's wait kept off the
//! threads that answer requests.

use std::future::Future;
use std::sync::Arc;
use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, Entry, Files, FilesError, FilesErrorKind, Kept, Place, Walk, Walked,
};
use lunarlight_files_std::Directory;

/// Files below a directory of the machine, behind the kit's files port,
/// each call done on one of tokio's threads for blocking work.
///
/// `lunarlight-files-std`'s [`Directory`] does its work on the thread that
/// asks, and a disk may keep it waiting: on a thread that answers requests,
/// every request on it would wait as well. Each call here is handed to
/// tokio's threads for blocking work instead, and its future answers once
/// it is done. A call whose thread panicked is refused, naming the path.
#[derive(Debug, Clone)]
pub struct TokioFiles {
    directory: Arc<Directory>,
}

impl TokioFiles {
    /// The files of `directory`, each call done on tokio's threads for
    /// blocking work.
    #[must_use]
    pub fn new(directory: Directory) -> Self {
        Self {
            directory: Arc::new(directory),
        }
    }

    /// The directory the files are below.
    #[must_use]
    pub fn directory(&self) -> &Directory {
        &self.directory
    }
}

/// What `work` answers, done on one of tokio's threads for blocking work;
/// a refusal of `path` where that thread did not finish it.
async fn blocking<T: Send + 'static>(
    path: Below,
    work: impl FnOnce(&Below) -> Result<T, FilesError> + Send + 'static,
) -> Result<T, FilesError> {
    let asked = path.clone();
    match tokio::task::spawn_blocking(move || work(&asked)).await {
        Ok(answer) => answer,
        Err(stopped) => Err(FilesError::new(FilesErrorKind::Refused, &path, stopped)),
    }
}

/// What `work` answers of `place`, the root where it is none, done on one
/// of tokio's threads for blocking work; a refusal of the place where that
/// thread did not finish it.
async fn blocking_at<T: Send + 'static>(
    place: Option<Below>,
    work: impl FnOnce(Place<'_>) -> Result<T, FilesError> + Send + 'static,
) -> Result<T, FilesError> {
    let asked = place.clone();
    match tokio::task::spawn_blocking(move || work(Place::from(asked.as_ref()))).await {
        Ok(answer) => answer,
        Err(stopped) => Err(FilesError::at(
            FilesErrorKind::Refused,
            Place::from(place.as_ref()),
            stopped,
        )),
    }
}

impl Files for TokioFiles {
    fn read(
        &self,
        path: &Below,
        most: u64,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| {
            directory.read_blocking(path, most)
        })
    }

    fn write(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<(), FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| {
            directory.write_blocking(path, &contents, kept)
        })
    }

    fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| directory.remove_blocking(path))
    }

    fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| {
            directory.create_blocking(path, &contents, kept)
        })
    }

    fn rename(
        &self,
        from: &Below,
        to: &Below,
        kept: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let (directory, to) = (Arc::clone(&self.directory), to.clone());
        blocking(from.clone(), move |from| {
            directory.rename_blocking(from, &to, kept)
        })
    }

    fn exists(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| directory.exists_blocking(path))
    }

    fn make_directory(
        &self,
        path: &Below,
        kept: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| {
            directory.make_directory_blocking(path, kept)
        })
    }

    fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> impl Future<Output = Result<Option<Vec<Entry>>, FilesError>> + Send {
        let files = Arc::clone(&self.directory);
        let place = match directory {
            Place::Root => None,
            Place::Below(below) => Some(below.clone()),
        };
        blocking_at(place, move |place| files.list_blocking(place, most))
    }

    fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk,
        after: &Cursor,
    ) -> impl Future<Output = Result<Option<Walked>, FilesError>> + Send {
        let files = Arc::clone(&self.directory);
        let place = match directory {
            Place::Root => None,
            Place::Below(below) => Some(below.clone()),
        };
        let after = after.clone();
        blocking_at(place, move |place| files.walk_blocking(place, walk, &after))
    }

    fn modified(
        &self,
        path: &Below,
    ) -> impl Future<Output = Result<Option<SystemTime>, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| directory.modified_blocking(path))
    }
}

#[cfg(test)]
mod tests;
