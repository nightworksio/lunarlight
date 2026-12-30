//! Files below a directory, kept in a store of whole objects.

use std::future::ready;
use std::time::SystemTime;

use crate::{
    Below, Cursor, Entry, EntryKind, Files, FilesError, FilesErrorKind, Kept, Keys, Listing,
    Objects, Place, Walk, Walked,
};

/// What ends the key of a directory's marker.
const MARK: char = '/';

/// The kind of implementation a cursor of a listing here names: a place
/// among the keys of a store is the same whichever store holds them.
const ADAPTER: &str = "objects";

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
/// - A directory is taken away as its marker, where the store names
///   nothing below it. The look and the delete are two steps: a file
///   written between them stays, and the store names its directory while
///   it is there, with no marker. A store that names no keys refuses it as
///   [`Unsupported`](FilesErrorKind::Unsupported).
/// - When a path was last changed is when its object, or its marker, was
///   last put, as [`Objects::modified`] tells it.
/// - A move is refused as [`Unsupported`](FilesErrorKind::Unsupported): a
///   store copies an object and then deletes the first, and a failure
///   between the two leaves both, or of a directory some of each.
/// - A directory is listed, and the files below one walked, by the keys
///   the store names with [`Objects::list`], which names them in the order
///   of their bytes: the order a walk answers in. A directory in a listing
///   is a prefix the store names for all below it, so one another tool
///   filled, with no marker, is listed as one that has its marker.
/// - A key the store names that no path writes, as one with an empty
///   segment, is a file no call reaches, and neither names it.
/// - A store may name again a prefix it is asked to go on after, for the
///   keys below it. So past a directory the store is asked on after the
///   last text that begins with its prefix, the prefix and
///   [`char::MAX`], and a directory is named once.
/// - One call asks the store at most [`MOST_ASKS`](Self::MOST_ASKS) times.
///   A walk that has not filled its page by then answers the files it has
///   and the cursor to go on with, and is refused as
///   [`TooLarge`](FilesErrorKind::TooLarge) where it has none: the keys
///   it was named were all markers, or keys no path writes. A listing of
///   one directory that is not at its end by then is refused.
/// - What the store names is held to its order: an answer out of it, or
///   one that does not go on, is refused and not trusted.
/// - A store that names no keys refuses both as
///   [`Unsupported`](FilesErrorKind::Unsupported).
///
/// Whether a directory with nothing in it is there is told by its marker,
/// looked at only where the store named nothing below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectFiles<O> {
    objects: O,
    /// What the keys begin with whose unfinished uploads a sweep lets go of,
    /// where its maker said.
    swept: Option<String>,
}

impl<O> ObjectFiles<O> {
    /// How many times one listing or one page of a walk asks the store for
    /// keys: a store names up to a thousand an answer.
    pub const MOST_ASKS: usize = 16;

    /// The files kept in `objects`, from the root of its keys.
    #[must_use]
    pub const fn new(objects: O) -> Self {
        Self {
            objects,
            swept: None,
        }
    }

    /// The same files, whose [`sweep`](crate::StagedFiles::sweep) lets go of
    /// the unfinished uploads below `directory`, which is this program's own:
    /// no other writes there.
    ///
    /// An upload to a file outside it is staged all the same, and is left to
    /// whoever sweeps there.
    #[must_use]
    pub fn sweeping_below(mut self, directory: &Below) -> Self {
        self.swept = Some(marker(directory.as_str()));
        self
    }

    /// The same files, whose [`sweep`](crate::StagedFiles::sweep) lets go of
    /// every unfinished upload in the store by its age alone, whichever program
    /// began it: for a bucket that is this program's and nobody else's.
    #[must_use]
    pub fn sweeping_the_whole_store(mut self) -> Self {
        self.swept = Some(String::new());
        self
    }

    /// What the keys begin with whose unfinished uploads a sweep lets go of.
    pub(crate) fn swept(&self) -> Option<&str> {
        self.swept.as_deref()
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
    pub(crate) async fn nothing_at(&self, path: &Below) -> Result<(), FilesError> {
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

    /// The way to `path` made as `kept` says, where a file may be put there:
    /// where no directory stands at its name.
    pub(crate) async fn made_for(&self, path: &Below, kept: Kept) -> Result<(), FilesError> {
        self.made_way(path, kept).await?;
        if self.holds(path, &marker(path.as_str())).await? {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "a directory stands at its name",
            ));
        }
        Ok(())
    }

    /// What the store names of the keys that begin with `prefix` and sort
    /// after `after`, held to their order; its refusal said of
    /// `directory`.
    async fn named(
        &self,
        directory: Place<'_>,
        prefix: &str,
        after: &str,
        deep: bool,
    ) -> Result<Keys, FilesError> {
        let listed = self.objects.list(prefix, after, deep).await;
        let keys = listed.map_err(|error| error.over(directory))?;
        if ordered(&keys, prefix, after, deep) {
            Ok(keys)
        } else {
            Err(disordered(directory))
        }
    }

    /// Whether a directory stands at `directory`, below which the store
    /// named a key where `met` says so. The root stands, and so does a
    /// directory with a key below it, its own marker among them.
    ///
    /// # Errors
    ///
    /// [`Escaped`](FilesErrorKind::Escaped) where a file stands at its
    /// name or on the way to it.
    async fn stands(&self, directory: Place<'_>, met: bool) -> Result<bool, FilesError> {
        let Place::Below(path) = directory else {
            return Ok(true);
        };
        if met {
            return Ok(true);
        }
        if self.holds(path, path.as_str()).await? {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands at its name, and is no directory",
            ));
        }
        self.clear_way(path).await?;
        Ok(false)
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

/// Whether `keys`, the store's answer to what begins with `prefix` and
/// sorts after `after`, is in the order it was asked in: each key begins
/// with the prefix and sorts after the one before it and after `after`,
/// and so does each of its prefixes; no key of a listing that is not
/// `deep` holds a `/` after the prefix; and where the store holds more, it
/// is asked on at or after the last key and the last prefix, and so after
/// `after`: the next answer goes on, and names nothing again.
fn ordered(keys: &Keys, prefix: &str, after: &str, deep: bool) -> bool {
    let shallow = |key: &str| deep || !key.contains(MARK);
    let Some(key) = ascending(keys.keys(), prefix, after, &shallow) else {
        return false;
    };
    let Some(rolled) = ascending(keys.prefixes(), prefix, after, &|_| true) else {
        return false;
    };
    keys.more()
        .is_none_or(|more| more >= key && more >= rolled && more > after)
}

/// The last of `names` where each begins with `prefix`, sorts after the
/// one before it and after `after`, and has a rest after the prefix that
/// `fits`; `after` where there is none.
fn ascending<'a>(
    names: &'a [String],
    prefix: &str,
    after: &'a str,
    fits: &dyn Fn(&str) -> bool,
) -> Option<&'a str> {
    let mut last = after;
    for name in names {
        let rest = name.strip_prefix(prefix)?;
        if name.as_str() <= last || !fits(rest) {
            return None;
        }
        last = name.as_str();
    }
    Some(last)
}

/// After what the store is asked on, where it said `more`: past a prefix
/// of a listing that is not `deep`, after every key that begins with it,
/// since a store may name the prefix again for the keys below it. The
/// directory's own marker is a key, and no prefix.
fn onward(more: &str, prefix: &str, deep: bool) -> String {
    if !deep && more != prefix && more.ends_with(MARK) {
        format!("{more}{}", char::MAX)
    } else {
        more.to_owned()
    }
}

/// Whether `name` is one segment as a path writes it, which a call
/// reaches.
fn reached(name: &str) -> bool {
    Below::new(name).is_ok_and(|read| read.as_str() == name && read.segments().len() == 1)
}

/// `directory` refused, as the store named its keys out of their order.
fn disordered(directory: Place<'_>) -> FilesError {
    FilesError::at(
        FilesErrorKind::Refused,
        directory,
        "the store named its keys out of their order, or did not go on",
    )
}

/// `path` refused, as a store of objects moves nothing in one step.
fn unmoved(path: &Below) -> FilesError {
    FilesError::new(
        FilesErrorKind::Unsupported,
        path,
        "a store of objects copies and then deletes, which is two steps",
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
        self.made_for(path, kept).await?;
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

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        if self.holds(path, path.as_str()).await? {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands at its name, and is no directory",
            ));
        }
        // Anything below the marker is something the directory holds, a
        // key no path writes among it, and one another tool wrote with no
        // marker too.
        let mark = marker(path.as_str());
        let below = self.named(path.into(), &mark, &mark, false).await?;
        if !below.keys().is_empty() || !below.prefixes().is_empty() {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "the directory holds something, and only an empty one is taken away",
            ));
        }
        if !self.holds(path, &mark).await? {
            self.clear_way(path).await?;
            return Ok(false);
        }
        self.objects
            .delete(&mark)
            .await
            .map_err(|error| error.at(path))?;
        Ok(true)
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        let prefix = match directory {
            Place::Root => String::new(),
            Place::Below(path) => marker(path.as_str()),
        };
        let mut entries: Vec<Entry> = Vec::new();
        let mut place = String::new();
        let mut met = false;
        for _ in 0..Self::MOST_ASKS {
            let keys = self.named(directory, &prefix, &place, false).await?;
            met = met || !keys.keys().is_empty() || !keys.prefixes().is_empty();
            let files = keys.keys().iter();
            let files = files.map(|key| (key.as_str(), EntryKind::File));
            let directories = keys.prefixes().iter().map(|rolled| {
                let key = rolled.strip_suffix(MARK).unwrap_or(rolled);
                (key, EntryKind::Directory)
            });
            for (key, kind) in files.chain(directories) {
                // The directory's own marker has no name in it, and is no
                // file of it.
                let name = key.strip_prefix(prefix.as_str()).unwrap_or(key);
                if !reached(name) {
                    continue;
                }
                // The bound is held as the names are read, so a directory
                // a stranger filled is not read to its end.
                if entries.len() >= most {
                    return Err(FilesError::too_many(directory, most));
                }
                entries.push(Entry::new(name, kind));
            }
            let Some(more) = keys.more() else {
                if !self.stands(directory, met).await? {
                    return Ok(None);
                }
                entries.sort();
                return Ok(Some(entries));
            };
            place = onward(more, &prefix, false);
        }
        Err(FilesError::at(
            FilesErrorKind::Refused,
            directory,
            format_args!(
                "the store named the directory in more than {} answers",
                Self::MOST_ASKS
            ),
        ))
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let store = self.objects.identity();
        let mut listing = Listing::resumed(ADAPTER, &store, directory, walk, after)?;
        let prefix = listing.prefix();
        // A listing that goes on was of a directory that was there.
        let mut met = listing.after().is_some();
        let mut place = listing.after().unwrap_or_default().to_owned();
        for _ in 0..Self::MOST_ASKS {
            let keys = self
                .named(directory, &prefix, &place, walk.is_deep())
                .await?;
            met = met || !keys.keys().is_empty() || !keys.prefixes().is_empty();
            for key in keys.keys() {
                let more = match key.strip_suffix(MARK) {
                    // The marker of a directory, which is no file, and
                    // lies as deep with nothing in it as with something.
                    // The marker of the directory listed is not below it.
                    Some(marked) => listing.enter(marked).map(|_| true)?,
                    None => listing.offer(key, EntryKind::File)?,
                };
                if !more {
                    return Ok(Some(listing.paused()));
                }
            }
            let Some(more) = keys.more() else {
                if !self.stands(directory, met).await? {
                    return Ok(None);
                }
                return Ok(Some(listing.ended()));
            };
            place = onward(more, &prefix, walk.is_deep());
        }
        // The page goes on after its last file. With none on it, the next
        // page would begin where this one did, and never end.
        if listing.is_empty() {
            return Err(FilesError::at(
                FilesErrorKind::TooLarge,
                directory,
                format_args!(
                    "the store named no file in {} answers of keys",
                    Self::MOST_ASKS
                ),
            ));
        }
        Ok(Some(listing.paused()))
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

    fn keys(keys: &[&str], prefixes: &[&str], more: Option<&str>) -> Keys {
        let owned = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect();
        Keys::new(owned(keys), owned(prefixes), more.map(str::to_owned))
    }

    #[test]
    fn an_answer_is_held_to_the_order_it_was_asked_in() {
        let fine = [
            (keys(&[], &[], None), "a/", "", true),
            (keys(&["a/b", "a/b/c", "a/d"], &[], None), "a/", "", true),
            (keys(&["a/b", "a/d"], &["a/c/"], None), "a/", "a/a", false),
            // Asked on after the last key it named, or a prefix after it.
            (keys(&["a/b"], &[], Some("a/b")), "a/", "", true),
            (keys(&["a/b"], &["a/c/"], Some("a/c/")), "a/", "", false),
            (keys(&[], &["a/c/"], Some("a/c/")), "a/", "a/b", false),
            (keys(&["b"], &[], None), "", "a", true),
            (keys(&["a/d"], &["a/b/", "a/c/"], None), "a/", "a/a", false),
            (keys(&["a/b"], &["a/c/"], Some("a/d")), "a/", "", false),
        ];
        for (answer, prefix, after, deep) in fine {
            assert!(ordered(&answer, prefix, after, deep), "{answer:?}");
        }
    }

    #[test]
    fn an_answer_out_of_the_order_it_was_asked_in_is_told() {
        let wrong = [
            (keys(&["b/c"], &[], None), "a/", "", true, "another prefix"),
            (
                keys(&["a/c", "a/b"], &[], None),
                "a/",
                "",
                true,
                "backwards",
            ),
            (
                keys(&["a/b", "a/b"], &[], None),
                "a/",
                "",
                true,
                "one twice",
            ),
            (
                keys(&["a/b"], &[], None),
                "a/",
                "a/b",
                true,
                "the one after",
            ),
            (keys(&["a/b"], &[], None), "a/", "a/c", true, "before after"),
            (
                keys(&["a/b/c"], &[], None),
                "a/",
                "",
                false,
                "not rolled up",
            ),
            (
                keys(&[], &["b/c/"], None),
                "a/",
                "",
                false,
                "another's prefix",
            ),
            (
                keys(&["a/c"], &[], Some("a/b")),
                "a/",
                "",
                true,
                "more behind",
            ),
            (
                keys(&["a/b"], &["a/c/"], Some("a/b")),
                "a/",
                "",
                false,
                "more behind a prefix",
            ),
            (
                keys(&[], &["a/c/"], None),
                "a/",
                "a/c/",
                false,
                "a prefix again",
            ),
            (
                keys(&[], &["a/c/", "a/b/"], None),
                "a/",
                "",
                false,
                "prefixes backwards",
            ),
            (
                keys(&[], &["a/b/", "a/b/"], None),
                "a/",
                "",
                false,
                "a prefix twice",
            ),
            (keys(&[], &[], Some("a/c")), "a/", "a/c", true, "stuck"),
            (
                keys(&[], &[], Some("a/b")),
                "a/",
                "a/c",
                true,
                "more before",
            ),
        ];
        for (answer, prefix, after, deep, why) in wrong {
            assert!(!ordered(&answer, prefix, after, deep), "{why}");
        }
    }

    #[test]
    fn a_store_that_names_its_keys_out_of_order_is_refused_in_words() {
        let refused = disordered(Place::Root);
        assert_eq!(refused.reason(), FilesErrorKind::Refused);
        assert_eq!(
            refused.to_string(),
            ".: the platform refused: the store named its keys out of their order, or did not go \
             on"
        );
    }

    #[test]
    fn past_a_prefix_the_store_is_asked_on_after_every_key_below_it() {
        assert_eq!(onward("a/c/", "a/", false), "a/c/\u{10ffff}");
        // A key, the directory's own marker, and a marker of a deep
        // listing are keys to go on after as they are.
        assert_eq!(onward("a/c", "a/", false), "a/c");
        assert_eq!(onward("a/", "a/", false), "a/");
        assert_eq!(onward("a/c/", "a/", true), "a/c/");
    }

    #[test]
    fn a_name_a_call_reaches_is_one_segment_as_a_path_writes_it() {
        for name in ["a", "a.txt", "caf\u{e9}"] {
            assert!(reached(name), "{name}");
        }
        for name in ["", "/", "a/b", "a\\b", ".", "..", "./a"] {
            assert!(!reached(name), "{name}");
        }
    }

    #[test]
    fn the_way_to_a_file_is_each_directory_above_it_from_the_root() {
        let deep = Below::new("a/b/c").unwrap();
        assert_eq!(on_the_way(&deep), ["a", "a/b"]);
        assert_eq!(on_the_way(&Below::new("c").unwrap()), Vec::<String>::new());
        assert_eq!(marker("a/b"), "a/b/");
    }
}
