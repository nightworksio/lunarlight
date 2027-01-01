//! Files below a directory of the machine, the disk's wait kept off the
//! threads that answer requests.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::task::Poll;
use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, DynOpened, DynStaged, Entry, Files, FilesError, FilesErrorKind, Kept, Opened,
    OpenedFiles, PassingRule, Place, Staged, StagedFiles, Version, Walk, Walked,
};
use lunarlight_files_std::{Directory, OpenedFile, StagedFile};
use tokio::runtime::Handle;
use tokio::sync::mpsc::unbounded_channel;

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

    /// The same, its hidden files saying that `writer` wrote them, and a sweep
    /// taking away what `writer` left and no other program: see
    /// [`Directory::writing_as`].
    ///
    /// # Errors
    ///
    /// As [`Directory::writing_as`] says.
    pub fn writing_as(self, writer: &str) -> Result<Self, FilesError> {
        let directory = Arc::unwrap_or_clone(self.directory);
        Ok(Self::new(directory.writing_as(writer)?))
    }

    /// The same, a sweep taking away what any program left: see
    /// [`Directory::sweeping_every_writer`].
    #[must_use]
    pub fn sweeping_every_writer(self) -> Self {
        Self::new(Arc::unwrap_or_clone(self.directory).sweeping_every_writer())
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

    fn remove_directory(
        &self,
        path: &Below,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| {
            directory.remove_directory_blocking(path)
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
        walk: Walk<'_>,
        after: &Cursor,
    ) -> impl Future<Output = Result<Option<Walked>, FilesError>> + Send {
        let files = Arc::clone(&self.directory);
        let place = match directory {
            Place::Root => None,
            Place::Below(below) => Some(below.clone()),
        };
        let after = after.clone();
        // The walk borrows the names it passes over and its caller's rule,
        // and the thread that does it outlives the borrow. It is handed
        // names of its own, and asks the future, which holds the rule, about
        // each directory.
        let passed: Vec<String> = walk
            .passed_over()
            .iter()
            .map(|&name| name.to_owned())
            .collect();
        let rule = walk.passed_over_by();
        let named = rule.map(|rule| rule.name().to_owned());
        let bounds = walk.passing_over_none();
        let (ask, mut asked) = unbounded_channel::<(String, SyncSender<bool>)>();
        let paged = blocking_at(place, move |place| {
            let passed: Vec<&str> = passed.iter().map(String::as_str).collect();
            // Nobody waits for the walk once its future is gone: it is over
            // soonest where it goes into nothing more.
            let by_rule = |name: &str| {
                let (answer, told) = sync_channel(1);
                ask.send((name.to_owned(), answer)).is_err() || told.recv().unwrap_or(true)
            };
            let walk = bounds.passing_over(&passed);
            let walk = named.as_deref().map_or(walk, |name| {
                walk.passing_over_by(PassingRule::new(name, &by_rule))
            });
            files.walk_blocking(place, walk, &after)
        });
        async move {
            let mut paged = pin!(paged);
            poll_fn(|context| {
                while let Poll::Ready(Some((name, answer))) = asked.poll_recv(context) {
                    let passed = rule.is_some_and(|rule| rule.passes_over(&name));
                    answer.send(passed).ok();
                }
                paged.as_mut().poll(context)
            })
            .await
        }
    }

    fn modified(
        &self,
        path: &Below,
    ) -> impl Future<Output = Result<Option<SystemTime>, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking(path.clone(), move |path| directory.modified_blocking(path))
    }
}

/// A file being written, each piece on one of tokio's threads for blocking
/// work.
struct TokioStaged {
    path: Below,
    /// The file, but for while a thread has it, and once it is spent.
    file: Option<StagedFile>,
}

impl TokioStaged {
    /// What `work` answers of the file, done on one of tokio's threads for
    /// blocking work, the file kept where it is to be written on.
    ///
    /// Where nobody waits for it any more, that thread is done with the file
    /// all the same, and takes it away as it lets go of it.
    async fn worked(
        &mut self,
        work: impl FnOnce(&mut StagedFile) -> Result<(), FilesError> + Send + 'static,
    ) -> Result<(), FilesError> {
        let Some(mut file) = self.file.take() else {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                &self.path,
                "the file is no longer being written",
            ));
        };
        let worked = blocking(self.path.clone(), move |_| {
            work(&mut file)?;
            Ok(file)
        });
        self.file = Some(worked.await?);
        Ok(())
    }
}

/// A file let go of is taken away from the disk, which a thread that answers
/// requests does not wait for.
impl Drop for TokioStaged {
    fn drop(&mut self) {
        if let Some(file) = self.file.take()
            && let Ok(runtime) = Handle::try_current()
        {
            runtime.spawn_blocking(move || drop(file));
        }
    }
}

impl Staged for TokioStaged {
    fn add(&mut self, piece: Vec<u8>) -> impl Future<Output = Result<(), FilesError>> + Send {
        self.worked(move |file| file.add_blocking(&piece))
    }

    fn land(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send {
        self.worked(StagedFile::land_blocking)
    }

    fn abandon(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send {
        self.worked(StagedFile::abandon_blocking)
    }
}

impl StagedFiles for TokioFiles {
    async fn stage(&self, path: &Below, kept: Kept) -> Result<Box<dyn DynStaged>, FilesError> {
        let directory = Arc::clone(&self.directory);
        let staged = blocking(path.clone(), move |path| {
            directory.stage_blocking(path, kept)
        });
        Ok(Box::new(TokioStaged {
            path: path.clone(),
            file: Some(staged.await?),
        }))
    }

    fn sweep(
        &self,
        before: SystemTime,
        most: usize,
    ) -> impl Future<Output = Result<usize, FilesError>> + Send {
        let directory = Arc::clone(&self.directory);
        blocking_at(None, move |_| directory.sweep_blocking(before, most))
    }
}

/// A file being read, each piece on one of tokio's threads for blocking work.
struct TokioOpened {
    path: Below,
    version: Version,
    /// The file, but for while a thread has it.
    file: Option<OpenedFile>,
}

impl Opened for TokioOpened {
    fn version(&self) -> Version {
        self.version.clone()
    }

    /// A read nobody waits for to its end lets go of the file with it, so any
    /// after is refused.
    async fn read(&mut self, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
        let Some(mut file) = self.file.take() else {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                &self.path,
                "the file is no longer being read",
            ));
        };
        let read = blocking(self.path.clone(), move |_| {
            let piece = file.read_blocking(first, most);
            Ok((file, piece))
        });
        let (file, piece) = read.await?;
        self.file = Some(file);
        piece
    }
}

impl OpenedFiles for TokioFiles {
    async fn open(&self, path: &Below) -> Result<Option<Box<dyn DynOpened>>, FilesError> {
        let directory = Arc::clone(&self.directory);
        let opened = blocking(path.clone(), move |path| directory.open_blocking(path));
        Ok(opened.await?.map(|file| {
            Box::new(TokioOpened {
                path: path.clone(),
                version: file.version().clone(),
                file: Some(file),
            }) as Box<dyn DynOpened>
        }))
    }
}

#[cfg(test)]
mod tests;
