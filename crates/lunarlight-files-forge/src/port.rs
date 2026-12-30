//! The files port, over a branch.

use std::time::SystemTime;

use lunarlight_files::{
    Below, Cursor, Entry, Files, FilesError, FilesErrorKind, Kept, Place, Walk, Walked,
};
use lunarlight_forge::{Change, Commit, Person, Revision};
use lunarlight_http::Http;
use lunarlight_http::run;

use crate::branch::{BranchFiles, MOST_TRIES, Standing, exhausted, failed, no_branch};

/// A file as a branch holds it: what it holds, and what a write names to
/// replace or remove it.
///
/// Its `Debug` shows what it holds by its length alone: a file may hold
/// anything, a credential among it.
#[derive(Clone, PartialEq, Eq)]
pub struct Held {
    contents: Vec<u8>,
    revision: Revision,
}

impl Held {
    /// A file that holds `contents`, which a write names by `revision`.
    pub(crate) const fn new(contents: Vec<u8>, revision: Revision) -> Self {
        Self { contents, revision }
    }

    /// What the file holds.
    #[must_use]
    pub fn contents(&self) -> &[u8] {
        &self.contents
    }

    /// What the file holds, taken.
    #[must_use]
    pub fn into_contents(self) -> Vec<u8> {
        self.contents
    }

    /// What a stage names to replace or remove the file only where it is
    /// still as it was read: the sha of its blob on GitHub and Forgejo,
    /// which is the hash of what it holds, and on GitLab the last commit
    /// that changed it.
    #[must_use]
    pub const fn revision(&self) -> &Revision {
        &self.revision
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held")
            .field("contents", &format_args!("{} bytes", self.contents.len()))
            .field("revision", &self.revision)
            .finish()
    }
}

/// `path` refused, as a directory on the way is not there and the call
/// makes none.
fn unmade(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Absent,
        path,
        "a directory on the way is not there, and the call makes none",
    )
}

/// `path` refused, as a link or a submodule stands at its name.
pub(crate) fn other(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Escaped,
        path,
        "a link or a submodule stands at its name",
    )
}

impl<H: Http> BranchFiles<H> {
    /// What `path` holds, where it is a file of at most `most` bytes, with
    /// what a [`Stage`](crate::Stage) names to replace or remove it;
    /// nothing where it, a directory on the way, or the branch is not
    /// there.
    ///
    /// # Errors
    ///
    /// As [`read`](Files::read) is refused.
    pub async fn held(&self, path: &Below, most: u64) -> Result<Option<Held>, FilesError> {
        self.open(path)?;
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Ok(None);
        };
        let size = match self.seen(&at, path).await?.standing {
            Standing::Nothing => return Ok(None),
            Standing::File { size, .. } => size,
            Standing::Directory => {
                return Err(FilesError::new(
                    FilesErrorKind::Escaped,
                    path,
                    "a directory stands at its name",
                ));
            }
            Standing::Other => return Err(other(path)),
        };
        // The tree says how much a file holds on GitHub and Forgejo, so
        // one past the bound is refused before any of it is read.
        if size.is_some_and(|size| size > most) {
            return Err(FilesError::too_large(path, most));
        }
        let flow = self
            .repository
            .file(&at, &self.full(path.segments()))
            .map_err(|error| failed(place, &error))?;
        let file = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        let Some(file) = file else {
            return Ok(None);
        };
        if !u64::try_from(file.content().len()).is_ok_and(|held| held <= most) {
            return Err(FilesError::too_large(path, most));
        }
        Ok(Some(Held {
            revision: file.revision().clone(),
            contents: file.into_content(),
        }))
    }

    /// One try of a write: nothing where the forge refused its commit as a
    /// conflict.
    async fn write_once(
        &self,
        path: &Below,
        contents: &[u8],
        kept: Kept,
    ) -> Result<Option<()>, FilesError> {
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Err(no_branch(place));
        };
        let seen = self.seen(&at, path).await?;
        let full = self.full(path.segments());
        let change = self.change(&self.message);
        let change = match seen.standing {
            Standing::Nothing if !seen.way && !kept.makes() => return Err(unmade(path)),
            Standing::Nothing => change.create(&full, contents),
            Standing::File { sha, .. } => {
                let revision = self.revision(&at, &full, sha, place).await?;
                change.update(&full, contents, revision)
            }
            Standing::Directory => {
                return Err(FilesError::new(
                    FilesErrorKind::Refused,
                    path,
                    "a directory stands at its name",
                ));
            }
            Standing::Other => return Err(other(path)),
        };
        Ok(self.committed(&at, change, place).await?.map(|_| ()))
    }

    /// One try of a removal: nothing where the forge refused its commit as
    /// a conflict.
    async fn remove_once(&self, path: &Below) -> Result<Option<bool>, FilesError> {
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Ok(Some(false));
        };
        let (sha, marked) = match self.seen(&at, path).await?.standing {
            Standing::Nothing => return Ok(Some(false)),
            Standing::File { sha, marked, .. } => (sha, marked),
            Standing::Directory => {
                return Err(FilesError::new(
                    FilesErrorKind::Refused,
                    path,
                    "a directory stands at its name, and is not taken away as a file",
                ));
            }
            Standing::Other => return Err(other(path)),
        };
        let full = self.full(path.segments());
        let revision = self.revision(&at, &full, sha, place).await?;
        let change = self.change(&self.message).delete(&full, revision);
        let change = self.keeping(change, path, marked);
        Ok(self.committed(&at, change, place).await?.map(|_| true))
    }

    /// `change`, which takes the file at `path` away, also making the
    /// marker of its directory where it holds none: git keeps no directory
    /// that holds no file, and the port's directory outlives its files.
    ///
    /// The marker is made whatever else the directory holds, so the
    /// directory stays though another call takes the last other file away
    /// at once. A marker is never taken away, so one that was listed is
    /// there.
    pub(crate) fn keeping(&self, change: Change, path: &Below, marked: bool) -> Change {
        if marked {
            return change;
        }
        change.create(&self.marker_of(path.parents()), Vec::new())
    }

    /// One try of making a file: nothing where the forge refused its
    /// commit as a conflict, as it does where another made the file first,
    /// which the next try finds there.
    async fn create_once(
        &self,
        path: &Below,
        contents: &[u8],
        kept: Kept,
    ) -> Result<Option<bool>, FilesError> {
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Err(no_branch(place));
        };
        let seen = self.seen(&at, path).await?;
        if seen.standing != Standing::Nothing {
            return Ok(Some(false));
        }
        if !seen.way && !kept.makes() {
            return Err(unmade(path));
        }
        let full = self.full(path.segments());
        let change = self.change(&self.message).create(&full, contents);
        Ok(self.committed(&at, change, place).await?.map(|_| true))
    }

    /// One try of a move: nothing where the forge refused its commit as a
    /// conflict.
    async fn rename_once(
        &self,
        from: &Below,
        to: &Below,
        kept: Kept,
    ) -> Result<Option<bool>, FilesError> {
        let place = Place::Below(from);
        let Some(at) = self.at(place).await? else {
            return Err(no_branch(place));
        };
        let marked = match self.seen(&at, from).await?.standing {
            Standing::Nothing => {
                return Err(FilesError::new(
                    FilesErrorKind::Absent,
                    from,
                    "nothing stands there to be moved",
                ));
            }
            Standing::File {
                plain: true,
                marked,
                ..
            } => marked,
            Standing::File { plain: false, .. } => {
                return Err(FilesError::new(
                    FilesErrorKind::Unsupported,
                    from,
                    "a forge writes a file as a plain one, so an executable file moved would \
                     lose its mode",
                ));
            }
            Standing::Directory => {
                return Err(FilesError::new(
                    FilesErrorKind::Unsupported,
                    from,
                    "a directory is moved file by file, and one written into it meanwhile \
                     would be left behind",
                ));
            }
            Standing::Other => return Err(other(from)),
        };
        let landing = self.seen(&at, to).await?;
        if landing.standing != Standing::Nothing {
            return Ok(Some(false));
        }
        if !landing.way && !kept.makes() {
            return Err(unmade(to));
        }
        let source = self.full(from.segments());
        let flow = self
            .repository
            .file(&at, &source)
            .map_err(|error| failed(place, &error))?;
        let file = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        let Some(file) = file else {
            return Ok(None);
        };
        let revision = file.revision().clone();
        let change = self
            .change(&self.message)
            .create(&self.full(to.segments()), file.into_content())
            .delete(&source, revision);
        let change = self.keeping(change, from, marked);
        Ok(self.committed(&at, change, place).await?.map(|_| true))
    }

    /// One try of making a directory: nothing where the forge refused its
    /// commit as a conflict.
    async fn make_directory_once(
        &self,
        path: &Below,
        kept: Kept,
    ) -> Result<Option<bool>, FilesError> {
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Err(no_branch(place));
        };
        let seen = self.seen(&at, path).await?;
        match seen.standing {
            Standing::Nothing => {}
            Standing::Directory => return Ok(Some(false)),
            Standing::File { .. } | Standing::Other => {
                return Err(FilesError::new(
                    FilesErrorKind::Escaped,
                    path,
                    "a file or a link stands at its name",
                ));
            }
        }
        if !seen.way && !kept.makes() {
            return Err(unmade(path));
        }
        let marker = self.marker_of(path.segments());
        let change = self.change(&self.message).create(&marker, Vec::new());
        Ok(self.committed(&at, change, place).await?.map(|_| true))
    }

    /// One try of taking an empty directory away: nothing where the forge
    /// refused its commit as a conflict.
    async fn remove_directory_once(&self, path: &Below) -> Result<Option<bool>, FilesError> {
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Ok(Some(false));
        };
        match self.seen(&at, path).await?.standing {
            Standing::Nothing => return Ok(Some(false)),
            Standing::Directory => {}
            Standing::File { .. } | Standing::Other => {
                return Err(FilesError::new(
                    FilesErrorKind::Escaped,
                    path,
                    "a file or a link stands at its name, and is no directory",
                ));
            }
        }
        // A tree git holds is never empty, so a directory the port reads as
        // holding nothing holds its marker alone.
        let marker = self.marker_of(path.segments());
        let full = self.full(path.segments());
        let listed = self.entries(&at, Some(full.as_str()), place).await?;
        let Some([held]) = listed.as_deref() else {
            return Err(holds_something(path));
        };
        if held.path() != marker {
            return Err(holds_something(path));
        }
        let revision = self
            .revision(&at, &marker, held.sha().to_owned(), place)
            .await?;
        let change = Change::new(&self.message).delete(&marker, revision);
        let change = self.keeping(change, path, self.above_marked(&at, path).await?);
        Ok(self.committed(&at, change, place).await?.map(|_| true))
    }

    /// Whether the directory `path` is in is the root, or holds its
    /// marker at the commit `at`: taking `path` away then leaves it there.
    async fn above_marked(&self, at: &str, path: &Below) -> Result<bool, FilesError> {
        let above = path.parents();
        if above.is_empty() {
            return Ok(true);
        }
        let full = self.full(above);
        let listed = self
            .entries(at, Some(full.as_str()), Place::Below(path))
            .await?;
        let marker = self.marker_of(above);
        Ok(listed.is_some_and(|entries| entries.iter().any(|entry| entry.path() == marker)))
    }
}

/// `path` refused, as the directory holds more than its marker.
fn holds_something(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Refused,
        path,
        "the directory holds something, and only an empty one is taken away",
    )
}

/// A branch as files below a directory. What each call is on a forge:
///
/// - Nothing is followed: a path is found through git's trees, which hold
///   a symbolic link as a file of its own kind, so a link or a submodule
///   at a name is [`Escaped`](FilesErrorKind::Escaped), and one on the way
///   is no directory. A link is not replaced or taken away either.
/// - A [`Kept`]'s modes and whose a directory must be mean nothing here:
///   a forge writes every file as a plain one, and who may write a branch
///   is the forge's to say. Whether the directories on the way are made
///   is kept: a write that makes none is refused as
///   [`Absent`](FilesErrorKind::Absent) where one is missing.
/// - A directory is there where it holds a file, however deep, as git has
///   it. One made by [`make_directory`](Files::make_directory) holds its
///   marker, and a removal or a move that takes a file out of a directory
///   makes the marker in the same commit, so the directory outlives its
///   files. A listing leaves the markers out.
/// - A directory is taken away where it holds its marker alone, by the
///   commit that deletes the marker and makes the one of the directory
///   above where that holds none, so the directory above stays.
/// - A walk is of one commit: its first page reads the branch's head and
///   writes the commit's id in its cursor, and every page after is read
///   at that commit. Where the forge holds the commit no more, the page
///   is refused as [`Expired`](FilesErrorKind::Expired), and the walk is
///   started again. A cursor is taken by a walk of the same repository,
///   branch, root and directory alone.
/// - A walk that goes deep asks for the whole tree below the directory,
///   and goes a directory at a time where the forge answers part of it.
///   The handle keeps the last whole tree it listed, of at most
///   [`MOST_KEPT_ENTRIES`](crate::MOST_KEPT_ENTRIES) entries, so the pages
///   after the first ask the forge nothing.
/// - A link or a submodule is named as what is neither a file nor a
///   directory; a marker and the branch's guard are not named.
/// - A write, a removal, a file made only where none is, a move of a
///   plain file, a directory made and one taken away are each one commit,
///   which the forge takes only where the branch holds what the call read:
///   a reader sees the branch before it or after it.
/// - A move of a directory, or of an executable file, is
///   [`Unsupported`](FilesErrorKind::Unsupported).
/// - When a path was last changed is when the last commit that changed
///   it, or anything below it, was committed.
impl<H: Http> Files for BranchFiles<H> {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        Ok(self.held(path, most).await?.map(Held::into_contents))
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        self.open(path)?;
        for _ in 0..MOST_TRIES {
            if self.write_once(path, &contents, kept).await?.is_some() {
                return Ok(());
            }
        }
        Err(exhausted(Place::Below(path)))
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        self.open(path)?;
        for _ in 0..MOST_TRIES {
            if let Some(removed) = self.remove_once(path).await? {
                return Ok(removed);
            }
        }
        Err(exhausted(Place::Below(path)))
    }

    async fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        self.open(path)?;
        for _ in 0..MOST_TRIES {
            if let Some(made) = self.create_once(path, &contents, kept).await? {
                return Ok(made);
            }
        }
        Err(exhausted(Place::Below(path)))
    }

    async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.open(from)?;
        self.open(to)?;
        for _ in 0..MOST_TRIES {
            if let Some(moved) = self.rename_once(from, to, kept).await? {
                return Ok(moved);
            }
        }
        Err(exhausted(Place::Below(from)))
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.open(path)?;
        let Some(at) = self.at(Place::Below(path)).await? else {
            return Ok(false);
        };
        match self.seen(&at, path).await?.standing {
            Standing::Nothing => Ok(false),
            Standing::File { .. } | Standing::Directory => Ok(true),
            Standing::Other => Err(other(path)),
        }
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.open(path)?;
        for _ in 0..MOST_TRIES {
            if let Some(made) = self.make_directory_once(path, kept).await? {
                return Ok(made);
            }
        }
        Err(exhausted(Place::Below(path)))
    }

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        self.open(path)?;
        for _ in 0..MOST_TRIES {
            if let Some(removed) = self.remove_directory_once(path).await? {
                return Ok(removed);
            }
        }
        Err(exhausted(Place::Below(path)))
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        if let Place::Below(path) = directory {
            self.open(path)?;
        }
        let Some(at) = self.at(directory).await? else {
            return Ok(None);
        };
        let full = Some(self.full(directory.segments())).filter(|full| !full.is_empty());
        let listed = self.entries(&at, full.as_deref(), directory).await?;
        let Some(entries) = listed else {
            return Ok(self.stands(&at, directory).await?.then(Vec::new));
        };
        let mut names: Vec<Entry> = entries
            .iter()
            .filter_map(|entry| self.named(entry, directory))
            .collect();
        if names.len() > most {
            return Err(FilesError::too_many(directory, most));
        }
        names.sort();
        Ok(Some(names))
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        self.walked(directory, walk, after).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.open(path)?;
        let place = Place::Below(path);
        let Some(at) = self.at(place).await? else {
            return Ok(None);
        };
        match self.seen(&at, path).await?.standing {
            Standing::Nothing => return Ok(None),
            Standing::File { .. } | Standing::Directory => {}
            Standing::Other => return Err(other(path)),
        }
        let flow = self
            .repository
            .last_commit(&at, &self.full(path.segments()))
            .map_err(|error| failed(place, &error))?;
        let last = run(flow, &self.http)
            .await
            .map_err(|error| failed(place, &error))?;
        let committed = last
            .as_ref()
            .and_then(Commit::committer)
            .and_then(Person::at)
            // A time is none the system's clock holds only at the far ends
            // of what a timestamp counts, which no commit is made at.
            .and_then(|at| SystemTime::try_from(at).ok());
        match committed {
            Some(committed) => Ok(Some(committed)),
            None => Err(FilesError::new(
                FilesErrorKind::Unsupported,
                path,
                "the forge told no time the path's last commit was committed at",
            )),
        }
    }
}
