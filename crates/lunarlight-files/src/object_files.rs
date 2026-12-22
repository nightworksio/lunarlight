//! Files below a directory, kept in a store of whole objects.

use std::future::ready;
use std::time::SystemTime;

use crate::{Below, Entry, Files, FilesError, FilesErrorKind, Kept, Objects, Place};

/// What ends the key of a directory's marker.
const MARK: char = '/';

/// Files below a directory, kept in a store of [`Objects`], a bucket, which
/// has no directories of its own.
///
/// A file is the object whose key is its path, and a directory is a
/// marker: an empty object whose key is the directory's path and a `/`, as
/// S3's console marks one. A write makes the markers on the way where
/// [`Kept::makes`] says so, and is refused as
/// [`Absent`](FilesErrorKind::Absent) where one is missing otherwise; a
/// removal leaves them. So a directory outlives the files in it, as it does
/// on a disk, and a file and a directory of one name are kept apart: a file
/// on the way to another, or a directory at a file's name, is refused as
/// [`Escaped`](FilesErrorKind::Escaped) by a read, a write and a removal
/// through it, and a write or a removal of a directory as
/// [`Refused`](FilesErrorKind::Refused), as a disk refuses either.
///
/// A store has no links, modes or owners, so nothing is followed, and a
/// [`Kept`]'s modes and whose a directory must be mean nothing here: what
/// may read a bucket is the store's to say. An object is written whole or
/// not at all, so a write lands whole.
///
/// What each call asks of the store: a read, an object read, and where
/// there is none, a look at its name's marker and at each directory on the
/// way; a write, a look at its directory's marker, at each step on the way
/// where that is missing, and at its name's marker, before the object is
/// put; a removal, a look at the object, and where there is none, as a
/// read's. A file written by another tool into a directory with no marker
/// is read as any other, and a write beside it makes the marker, or is
/// refused as absent where it makes none.
///
/// The rules hold among the writers that keep them, this type in each: a
/// tool that writes the bucket otherwise can make a key both a file and a
/// directory, and the first of the two that is looked at answers.
///
/// What a bucket does of the rest of the port:
///
/// - A file is made only where none is by [`Objects::put_absent`], the
///   store's one step, after the same looks a write makes; a directory at
///   its name is something there too. A store with no such put refuses it
///   as [`Unsupported`](FilesErrorKind::Unsupported).
/// - A directory is made as its marker, put by that same step, so of
///   several that make it at once one is answered that it did. Something
///   stands at a path where the store holds its object or its marker.
/// - When a path was last changed is when its object, or its marker, was
///   last put, as [`Objects::modified`] tells it.
/// - A move is refused as [`Unsupported`](FilesErrorKind::Unsupported): a
///   store copies an object and then deletes the first, and a failure
///   between the two leaves both, or of a directory some of each.
/// - A listing is refused as [`Unsupported`](FilesErrorKind::Unsupported):
///   the [`Objects`] port asks a store for one key at a time, and has no
///   call that names the keys below a prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectFiles<O> {
    objects: O,
}

impl<O> ObjectFiles<O> {
    /// The files kept in `objects`, from the root of its keys.
    #[must_use]
    pub const fn new(objects: O) -> Self {
        Self { objects }
    }

    /// The store the files are kept in.
    #[must_use]
    pub const fn objects(&self) -> &O {
        &self.objects
    }

    /// The store, given back.
    #[must_use]
    pub fn into_objects(self) -> O {
        self.objects
    }
}

/// The key of the marker of the directory at `key`.
fn marker(key: &str) -> String {
    format!("{key}{MARK}")
}

/// The keys of the directories on the way to `path`, from the root down:
/// `a` and `a/b` for `a/b/c`.
fn on_the_way(path: &Below) -> Vec<String> {
    let mut keys: Vec<String> = Vec::with_capacity(path.parents().len());
    for segment in path.parents() {
        let key = match keys.last() {
            Some(above) => format!("{above}{MARK}{segment}"),
            None => segment.clone(),
        };
        keys.push(key);
    }
    keys
}

impl<O: Objects> ObjectFiles<O> {
    /// Whether the store holds `key`, its refusal said of `path`.
    async fn holds(&self, path: &Below, key: &str) -> Result<bool, FilesError> {
        self.objects
            .exists(key)
            .await
            .map_err(|error| error.at(path))
    }

    /// Nothing, where no directory stands at the name of `path` and no file
    /// on the way to it: what a file that is not there is.
    async fn nothing_at(&self, path: &Below) -> Result<(), FilesError> {
        if self.holds(path, &marker(path.as_str())).await? {
            return Err(directory_at(path));
        }
        self.clear_way(path).await
    }

    /// Nothing, where no file stands on the way to `path`.
    async fn clear_way(&self, path: &Below) -> Result<(), FilesError> {
        for key in on_the_way(path) {
            if self.holds(path, &key).await? {
                return Err(file_on_the_way(path, &key));
            }
        }
        Ok(())
    }

    /// Each directory on the way to `path`, made where `kept` says so.
    async fn made_way(&self, path: &Below, kept: Kept) -> Result<(), FilesError> {
        let way = on_the_way(path);
        let Some(directory) = way.last() else {
            return Ok(());
        };
        // A marker is put only where the one above it is, and a file never
        // where a marker is, so the directory's marker vouches for the way.
        if self.holds(path, &marker(directory)).await? {
            return Ok(());
        }
        for key in &way {
            if self.holds(path, key).await? {
                return Err(file_on_the_way(path, key));
            }
            let mark = marker(key);
            if self.holds(path, &mark).await? {
                continue;
            }
            if !kept.makes() {
                return Err(FilesError::new(
                    FilesErrorKind::Absent,
                    path,
                    format_args!("the directory `{key}` is not there"),
                ));
            }
            self.objects
                .put(&mark, Vec::new())
                .await
                .map_err(|error| error.at(path))?;
        }
        Ok(())
    }

    /// When the object at `key` was last put, the store's refusal said of
    /// `path`.
    async fn put_at(&self, path: &Below, key: &str) -> Result<Option<SystemTime>, FilesError> {
        self.objects
            .modified(key)
            .await
            .map_err(|error| error.at(path))
    }
}

/// `path` refused, as a store of objects moves nothing in one step.
fn unmoved(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Unsupported,
        path,
        "a store of objects copies and then deletes, which is two steps",
    )
}

/// `directory` refused, as the port of a store of objects names no keys.
fn unlisted(directory: Place<'_>) -> FilesError {
    FilesError::at(
        FilesErrorKind::Unsupported,
        directory,
        "a store of objects is asked for one key at a time",
    )
}

/// `path` refused for a file at `key` on the way to it.
fn file_on_the_way(path: &Below, key: &str) -> FilesError {
    FilesError::new(
        FilesErrorKind::Escaped,
        path,
        format_args!("`{key}` is a file, not a directory"),
    )
}

/// `path` refused as a file for the directory that stands at its name.
fn directory_at(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Escaped,
        path,
        "a directory stands at its name",
    )
}

impl<O: Objects> Files for ObjectFiles<O> {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        let held = self.objects.get(path.as_str(), most).await;
        if let Some(contents) = held.map_err(|error| error.at(path))? {
            return Ok(Some(contents));
        }
        self.nothing_at(path).await?;
        Ok(None)
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        self.made_way(path, kept).await?;
        if self.holds(path, &marker(path.as_str())).await? {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "a directory stands at its name",
            ));
        }
        self.objects
            .put(path.as_str(), contents)
            .await
            .map_err(|error| error.at(path))
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        if self.holds(path, path.as_str()).await? {
            self.objects
                .delete(path.as_str())
                .await
                .map_err(|error| error.at(path))?;
            return Ok(true);
        }
        if self.holds(path, &marker(path.as_str())).await? {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "a directory stands at its name, and is not taken away as a file",
            ));
        }
        // The marker was looked at: what is left of a file that is not
        // there is the way to it.
        self.clear_way(path).await?;
        Ok(false)
    }

    async fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        self.made_way(path, kept).await?;
        // A directory at the name is something there, as a file is.
        if self.holds(path, &marker(path.as_str())).await? {
            return Ok(false);
        }
        self.objects
            .put_absent(path.as_str(), contents)
            .await
            .map_err(|error| error.at(path))
    }

    fn rename(
        &self,
        from: &Below,
        _to: &Below,
        _kept: Kept,
    ) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Err(unmoved(from)))
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        if self.holds(path, path.as_str()).await? {
            return Ok(true);
        }
        if self.holds(path, &marker(path.as_str())).await? {
            return Ok(true);
        }
        self.clear_way(path).await?;
        Ok(false)
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        self.made_way(path, kept).await?;
        if self.holds(path, path.as_str()).await? {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands at its name",
            ));
        }
        // The store decides whether the marker was there, in the one put,
        // so of several that make the directory at once one is answered
        // that it did.
        self.objects
            .put_absent(&marker(path.as_str()), Vec::new())
            .await
            .map_err(|error| error.at(path))
    }

    fn list(
        &self,
        directory: Place<'_>,
        _most: usize,
    ) -> impl Future<Output = Result<Option<Vec<Entry>>, FilesError>> + Send {
        ready(Err(unlisted(directory)))
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        if let Some(put) = self.put_at(path, path.as_str()).await? {
            return Ok(Some(put));
        }
        if let Some(made) = self.put_at(path, &marker(path.as_str())).await? {
            return Ok(Some(made));
        }
        self.clear_way(path).await?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_to_a_file_is_each_directory_above_it_from_the_root() {
        let deep = Below::new("a/b/c").unwrap();
        assert_eq!(on_the_way(&deep), ["a", "a/b"]);
        assert_eq!(on_the_way(&Below::new("c").unwrap()), Vec::<String>::new());
        assert_eq!(marker("a/b"), "a/b/");
    }
}
