//! Files below a directory, in memory.

use std::collections::BTreeMap;
use std::future::ready;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_files::{
    Below, Cursor, DynOpened, DynStaged, Entry, EntryKind, Files, FilesError, FilesErrorKind, Kept,
    Listing, Opened, OpenedFiles, Place, Staged, StagedFiles, Version, Walk, Walked,
};

use crate::awaited::awaited;
use crate::held::Held;

mod told;

pub use told::Fails;
use told::Told;

/// A [`Files`] in memory, for the test of what keeps its state in files, with
/// no disk under it. It passes
/// [`files_conformance`](crate::conformance::files_conformance) as a
/// directory of a real file system does, and
/// [`staged_conformance`](crate::conformance::staged_conformance) and
/// [`opened_conformance`](crate::conformance::opened_conformance) as one that
/// takes a file in pieces, and hands it out so, does.
///
/// What it keeps of the port's contract:
///
/// - A path is a tree of segments: a file has a directory above it, a
///   directory is no file, and a file is no directory. Something other than
///   a directory on the way is [`FilesErrorKind::Escaped`], as is a read of
///   a directory; a write in place of a directory, or a removal of one, is
///   [`FilesErrorKind::Refused`], as the platform refuses either.
/// - A read of a file that is not there, or in a directory that is not
///   there, answers nothing, and a read of a file larger than its bound is
///   [`FilesErrorKind::TooLarge`] and hands back none of it.
/// - A write replaces the file whole, and makes the directories missing on
///   the way where its [`Kept`] says so, each with the mode it names. Where
///   it does not, one that is missing is [`FilesErrorKind::Absent`]. A
///   write that fails changes nothing.
/// - A removal answers whether a file was there, and leaves its directories
///   where they are.
/// - A file is made only where nothing stands, a directory there too, in
///   the one call, so of several callers at once one is answered that it
///   made it.
/// - A move takes a file, or a directory with all below it, to a name
///   nothing stands at, and answers `false` and changes nothing where
///   something does. What is not there is [`FilesErrorKind::Absent`], and a
///   directory moved below itself [`FilesErrorKind::Refused`].
/// - A directory is made once, with the mode its [`Kept`] names, and never
///   where a file stands, which is [`FilesErrorKind::Escaped`].
/// - A directory is taken away only where nothing is below it, and is
///   [`FilesErrorKind::Refused`] otherwise; a file at its name is
///   [`FilesErrorKind::Escaped`].
/// - A listing names what a directory holds, in order, and is
///   [`FilesErrorKind::TooLarge`] past its bound.
/// - A walk names the files below a directory, those of the directory
///   alone or of every one below it, in the order of their paths, a page
///   at a time, each page going on after the cursor of the one before.
///
/// It tells time by what it was asked to change: the first file written or
/// directory made was changed one second after 1970, the next two, so a
/// test knows which of two was changed later with no clock. What is moved
/// keeps its time.
///
/// Every directory it makes is the writer's own, and it holds no link, so
/// it never refuses a write as [`FilesErrorKind::NotOwned`] or a link as
/// `Escaped` of its own accord: a test that needs either asks for it with
/// [`FakeFiles::fail_next`], whatever the next call is, or for the reads or
/// the writes of one path with [`FakeFiles::fail_reads`] and
/// [`FakeFiles::fail_writes`]. [`FakeFiles::after_read`] has another writer
/// come between a read and what is done with it.
///
/// It counts the calls of each path that were waited for, whatever they
/// answered: what a test asks to see that a file was read once, or not
/// written again when nothing in it changed. A move is counted at the name
/// it moves from, and a listing at its place.
///
/// A file is staged beside the tree and in no listing of it: what is let go
/// of before it landed is gone, but for what a test leaves behind as a crash
/// does, with [`FakeFiles::leave_staged`].
///
/// A file is opened as the version it is, and a read of a piece of it is
/// refused as [`FilesErrorKind::Changed`] once it was written again or taken
/// away, as a bucket refuses it. Each piece is counted as a read of its path.
///
/// A clone is the same directory.
///
/// A call nobody waits for does nothing, as with a real directory, and is
/// not counted. Its `Debug` shows nothing of what it holds, which may be a
/// credential.
#[derive(Debug, Default, Clone)]
pub struct FakeFiles(Arc<Held<Tree>>);

/// The kind of implementation a cursor of a walk here names.
const ADAPTER: &str = "memory";

/// What the cursor of a walk is bound to as the root: every tree in
/// memory is the one a test made, and is called nothing.
const ROOT: &str = "";

/// What it holds, each path as its segments.
#[derive(Default)]
struct Tree {
    fails: Option<FilesError>,
    told: Told,
    files: BTreeMap<Vec<String>, Written>,
    /// Each directory below the root, with the mode it was made with.
    directories: BTreeMap<Vec<String>, u32>,
    /// The calls each path was asked, there or not; the root's under no
    /// segment.
    counted: BTreeMap<Vec<String>, Counted>,
    /// When each directory was made, in changes since the first.
    made: BTreeMap<Vec<String>, u64>,
    /// How many changes it was asked to make.
    changes: u64,
    /// When each staged file a crash left was last added to.
    left: Vec<SystemTime>,
}

/// How many times a path was asked each kind of call.
#[derive(Default, Clone, Copy)]
struct Counted {
    reads: usize,
    writes: usize,
    removals: usize,
    creates: usize,
    moves: usize,
    makes: usize,
    looks: usize,
}

/// A call to the port, as it is counted.
#[derive(Clone, Copy)]
enum Call {
    Read,
    Write,
    Remove,
    Create,
    Move,
    Make,
    /// Whether something stands there, when it was changed, or what it
    /// holds.
    Look,
}

impl Counted {
    /// The count of `call`.
    const fn of(&mut self, call: Call) -> &mut usize {
        match call {
            Call::Read => &mut self.reads,
            Call::Write => &mut self.writes,
            Call::Remove => &mut self.removals,
            Call::Create => &mut self.creates,
            Call::Move => &mut self.moves,
            Call::Make => &mut self.makes,
            Call::Look => &mut self.looks,
        }
    }
}

/// A file, how it was asked to be kept, and when it was last changed, in
/// changes since the first.
struct Written {
    contents: Vec<u8>,
    kept: Kept,
    changed: u64,
}

/// What stands at the directories on the way to a file.
enum Way {
    /// Each is a directory.
    Open,
    /// The first that is not there, from the root down, and every one after
    /// it.
    Missing(Vec<Vec<String>>),
}

impl Tree {
    /// What stands on the way to `path`.
    fn way(&self, path: &Below) -> Result<Way, FilesError> {
        let parents = path.parents();
        for (at, _) in parents.iter().enumerate() {
            let step = parents.get(..=at).unwrap_or(parents);
            if self.files.contains_key(step) {
                return Err(FilesError::new(
                    FilesErrorKind::Escaped,
                    path,
                    "a file stands on the way where a directory was expected",
                ));
            }
            if !self.directories.contains_key(step) {
                let missing = (at..parents.len())
                    .map(|to| parents.get(..=to).unwrap_or(parents).to_vec())
                    .collect();
                return Ok(Way::Missing(missing));
            }
        }
        Ok(Way::Open)
    }

    fn is_directory(&self, path: &Below) -> bool {
        self.directories.contains_key(path.segments())
    }

    fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        if let Way::Missing(_) = self.way(path)? {
            return Ok(None);
        }
        if self.is_directory(path) {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "it is not a plain file",
            ));
        }
        let Some(written) = self.files.get(path.segments()) else {
            return Ok(None);
        };
        if u64::try_from(written.contents.len()).map_or(true, |length| length > most) {
            return Err(FilesError::too_large(path, most));
        }
        Ok(Some(written.contents.clone()))
    }

    /// The directories missing on the way to `path`, which `kept` makes;
    /// the refusal of `path` where one is missing and it makes none.
    fn to_make(&self, path: &Below, kept: Kept) -> Result<Vec<Vec<String>>, FilesError> {
        match self.way(path)? {
            Way::Open => Ok(Vec::new()),
            Way::Missing(missing) if kept.makes() => Ok(missing),
            Way::Missing(_) => Err(FilesError::new(
                FilesErrorKind::Absent,
                path,
                "the call makes no directory",
            )),
        }
    }

    /// The count of the change being made: one more than the last.
    fn change(&mut self) -> u64 {
        // No test makes `u64::MAX` changes; past it, the count stays there.
        self.changes = self.changes.saturating_add(1);
        self.changes
    }

    /// Makes each of `directories`, as `kept` says.
    fn make(&mut self, directories: Vec<Vec<String>>, kept: Kept) {
        for directory in directories {
            let made = self.change();
            self.made.insert(directory.clone(), made);
            self.directories.insert(directory, kept.directory_mode());
        }
    }

    /// Puts `contents` at `path`, in place of any file there.
    fn put(&mut self, path: &Below, contents: Vec<u8>, kept: Kept) {
        let changed = self.change();
        let written = Written {
            contents,
            kept,
            changed,
        };
        self.files.insert(path.segments().to_vec(), written);
    }

    fn write(&mut self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        let missing = self.to_make(path, kept)?;
        if self.is_directory(path) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "a directory stands where the file would go",
            ));
        }
        self.make(missing, kept);
        self.put(path, contents, kept);
        Ok(())
    }

    /// Whether a file or a directory stands at `path`.
    fn stands(&self, path: &Below) -> bool {
        self.is_directory(path) || self.files.contains_key(path.segments())
    }

    fn create(&mut self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<bool, FilesError> {
        let missing = self.to_make(path, kept)?;
        if self.stands(path) {
            return Ok(false);
        }
        self.make(missing, kept);
        self.put(path, contents, kept);
        Ok(true)
    }

    fn rename(&mut self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        let (old, new) = (from.segments(), to.segments());
        if new.len() > old.len() && new.starts_with(old) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                from,
                "a directory is not moved into itself",
            ));
        }
        // Nothing stands below a directory that is missing, so the way is
        // walked only for the file that is no directory on it.
        self.way(from)?;
        if !self.stands(from) {
            return Err(FilesError::new(
                FilesErrorKind::Absent,
                from,
                "nothing stands there to move",
            ));
        }
        let missing = self.to_make(to, kept)?;
        if self.stands(to) {
            return Ok(false);
        }
        self.make(missing, kept);
        self.files = moved(std::mem::take(&mut self.files), old, new);
        self.directories = moved(std::mem::take(&mut self.directories), old, new);
        self.made = moved(std::mem::take(&mut self.made), old, new);
        Ok(true)
    }

    fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        self.way(path)?;
        Ok(self.stands(path))
    }

    fn make_directory(&mut self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        let missing = self.to_make(path, kept)?;
        if self.files.contains_key(path.segments()) {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands where the directory would go",
            ));
        }
        if self.is_directory(path) {
            return Ok(false);
        }
        self.make(missing, kept);
        self.make(vec![path.segments().to_vec()], kept);
        Ok(true)
    }

    fn remove_directory(&mut self, path: &Below) -> Result<bool, FilesError> {
        if let Way::Missing(_) = self.way(path)? {
            return Ok(false);
        }
        let at = path.segments();
        if self.files.contains_key(at) {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands at its name, and is no directory",
            ));
        }
        if !self.is_directory(path) {
            return Ok(false);
        }
        let below = |key: &Vec<String>| key.len() > at.len() && key.starts_with(at);
        if self.files.keys().any(below) || self.directories.keys().any(below) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "the directory holds something, and only an empty one is taken away",
            ));
        }
        self.directories.remove(at);
        self.made.remove(at);
        Ok(true)
    }

    /// Whether a directory stands at `place`, as the root does.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::Escaped`] where a file stands there or on the way.
    fn holds_directory(&self, place: Place<'_>) -> Result<bool, FilesError> {
        let Place::Below(path) = place else {
            return Ok(true);
        };
        self.way(path)?;
        if self.files.contains_key(path.segments()) {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "it is a file, not a directory",
            ));
        }
        Ok(self.is_directory(path))
    }

    fn walk(
        &self,
        place: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let listing = Listing::resumed(ADAPTER, ROOT, place, walk, after)?;
        if !self.holds_directory(place)? {
            return Ok(None);
        }
        // The whole tree: the listing passes over what is not below `place`.
        let named = |key: &Vec<String>, kind| Entry::new(key.join("/"), kind);
        let files = self.files.keys();
        let directories = self.directories.keys();
        let entries = files
            .map(|key| named(key, EntryKind::File))
            .chain(directories.map(|key| named(key, EntryKind::Directory)))
            .collect();
        listing.cut(entries).map(Some)
    }

    fn list(&self, place: Place<'_>, most: usize) -> Result<Option<Vec<Entry>>, FilesError> {
        if !self.holds_directory(place)? {
            return Ok(None);
        }
        let above = place.segments();
        let inside = |key: &&Vec<String>| key.split_last().is_some_and(|(_, rest)| rest == above);
        let named =
            |key: &Vec<String>, kind| Entry::new(key.last().cloned().unwrap_or_default(), kind);
        let files = self.files.keys().filter(inside);
        let directories = self.directories.keys().filter(inside);
        let mut entries: Vec<Entry> = files
            .map(|key| named(key, EntryKind::File))
            .chain(directories.map(|key| named(key, EntryKind::Directory)))
            .collect();
        if entries.len() > most {
            return Err(FilesError::too_many(place, most));
        }
        entries.sort();
        Ok(Some(entries))
    }

    fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        self.way(path)?;
        let file = self
            .files
            .get(path.segments())
            .map(|written| written.changed);
        let changed = file.or_else(|| self.made.get(path.segments()).copied());
        Ok(changed.and_then(at))
    }

    fn remove(&mut self, path: &Below) -> Result<bool, FilesError> {
        if let Way::Missing(_) = self.way(path)? {
            return Ok(false);
        }
        if self.is_directory(path) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "it is a directory",
            ));
        }
        Ok(self.files.remove(path.segments()).is_some())
    }
}

/// `held` with every key at or below `old` put at or below `new` in its
/// place.
fn moved<V>(
    held: BTreeMap<Vec<String>, V>,
    old: &[String],
    new: &[String],
) -> BTreeMap<Vec<String>, V> {
    held.into_iter()
        .map(|(key, value)| match key.strip_prefix(old) {
            Some(below) => ([new, below].concat(), value),
            None => (key, value),
        })
        .collect()
}

impl FakeFiles {
    /// Files below an empty directory.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Fails the next call with `error`, with nothing read, written or
    /// removed: a link on the way, a directory that is somebody else's, a
    /// full disk. One of [`FilesErrorKind::Unflushed`] is answered once the
    /// call was done, as a disk answers it, here and from
    /// [`fail_writes`](Self::fail_writes) and
    /// [`fail_every_write`](Self::fail_every_write) alike.
    pub fn fail_next(&self, error: FilesError) {
        self.0.lock().fails = Some(error);
    }

    /// Holds the directory `path`, and each that is missing above it, made
    /// as `mode`, as another program or the operator would before the test
    /// runs: where a write that makes no directory goes. It is not asked
    /// of the port, so it is not counted and does not fail as the next
    /// call is told to.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::Escaped`] where a file stands at `path` or on the
    /// way to it.
    pub fn hold_directory(&self, path: &Below, mode: u32) -> Result<(), FilesError> {
        let mut tree = self.0.lock();
        let below = path.segments();
        let steps = (0..below.len()).map(|to| below.get(..=to).unwrap_or(below));
        if steps.clone().any(|step| tree.files.contains_key(step)) {
            return Err(FilesError::new(
                FilesErrorKind::Escaped,
                path,
                "a file stands where a directory was expected",
            ));
        }
        for step in steps {
            if !tree.directories.contains_key(step) {
                let change = tree.change();
                tree.made.insert(step.to_vec(), change);
                tree.directories.insert(step.to_vec(), mode);
            }
        }
        Ok(())
    }

    /// Leaves a staged file behind, last added to at `at`, as a process that
    /// died would: what [`StagedFiles::sweep`] takes away.
    pub fn leave_staged(&self, at: SystemTime) {
        self.0.lock().left.push(at);
    }

    /// How the file at `path` was last written, where there is one: what a
    /// test asks to see that a credential is kept as [`Kept::OWNER`].
    #[must_use]
    pub fn kept(&self, path: &Below) -> Option<Kept> {
        self.0
            .lock()
            .files
            .get(path.segments())
            .map(|written| written.kept)
    }

    /// The mode the directory `path` was made with, where there is one.
    #[must_use]
    pub fn directory_mode(&self, path: &Below) -> Option<u32> {
        self.0.lock().directories.get(path.segments()).copied()
    }

    /// The path of every file it holds, in order: what a test asks to see
    /// that nothing else was written.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        self.0
            .lock()
            .files
            .keys()
            .map(|segments| segments.join("/"))
            .collect()
    }

    /// How many times `path` was read, whatever each read answered.
    #[must_use]
    pub fn reads(&self, path: &Below) -> usize {
        self.counted(path.into()).reads
    }

    /// How many times `path` was written, whatever each write answered.
    #[must_use]
    pub fn writes(&self, path: &Below) -> usize {
        self.counted(path.into()).writes
    }

    /// How many times `path` was removed, whatever each removal answered:
    /// of a file, or of a directory.
    #[must_use]
    pub fn removals(&self, path: &Below) -> usize {
        self.counted(path.into()).removals
    }

    /// How many times `path` was asked to be made only where nothing
    /// stands, whatever each call answered.
    #[must_use]
    pub fn creates(&self, path: &Below) -> usize {
        self.counted(path.into()).creates
    }

    /// How many times what stands at `path` was asked to be moved from it,
    /// whatever each move answered.
    #[must_use]
    pub fn moves(&self, path: &Below) -> usize {
        self.counted(path.into()).moves
    }

    /// How many times the directory `path` was asked to be made, whatever
    /// each call answered.
    #[must_use]
    pub fn makes(&self, path: &Below) -> usize {
        self.counted(path.into()).makes
    }

    /// How many times `place` was looked at, whatever each look answered:
    /// asked whether something stands there, asked when it was last
    /// changed, listed, or walked below.
    #[must_use]
    pub fn looks<'a>(&self, place: impl Into<Place<'a>>) -> usize {
        self.counted(place.into()).looks
    }

    fn counted(&self, place: Place<'_>) -> Counted {
        self.0
            .lock()
            .counted
            .get(place.segments())
            .copied()
            .unwrap_or_default()
    }

    /// The tree, counted as `call` of `place`, unless this call is to
    /// fail.
    fn answer<T>(
        &self,
        place: Place<'_>,
        call: Call,
        answer: impl FnOnce(&mut Tree) -> Result<T, FilesError>,
    ) -> Result<T, FilesError> {
        let mut tree = self.0.lock();
        let count = tree
            .counted
            .entry(place.segments().to_vec())
            .or_default()
            .of(call);
        // No test makes `usize::MAX` calls; past it, the count stays there.
        *count = count.saturating_add(1);
        let next = tree.fails.take();
        let answered = match next.or_else(|| tree.told.fault(place.segments(), call)) {
            // What is not flushed is done all the same.
            Some(error) if error.reason() == FilesErrorKind::Unflushed => {
                answer(&mut tree).and(Err(error))
            }
            Some(error) => Err(error),
            None => answer(&mut tree),
        };
        let between = tree.told.between(place.segments(), call);
        // The other writer asks the same tree, so it is let go of first.
        drop(tree);
        if let Some(between) = between {
            between(self);
        }
        answered
    }

    /// Makes the file `path` where nothing stands, its name taken empty first.
    fn create_empty_first(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        let taken = self.answer(path.into(), Call::Create, |tree| {
            if kept.is_named_whole() {
                let detail = "a file takes its name empty first here";
                return Err(FilesError::new(FilesErrorKind::Unsupported, path, detail));
            }
            tree.create(path, Vec::new(), kept)
        })?;
        if !taken {
            return Ok(false);
        }
        let between = self.0.lock().told.taken(path.segments());
        if let Some(between) = between {
            between(self);
        }
        let mut tree = self.0.lock();
        if tree
            .read(path, u64::MAX)?
            .is_some_and(|held| !held.is_empty())
        {
            return Ok(false);
        }
        tree.write(path, contents, kept).map(|()| true)
    }
}

impl Files for FakeFiles {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        awaited(|| self.answer(path.into(), Call::Read, |tree| tree.read(path, most))).await
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        let write = |tree: &mut Tree| tree.write(path, contents, kept);
        awaited(|| self.answer(path.into(), Call::Write, write)).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        awaited(|| self.answer(path.into(), Call::Remove, |tree| tree.remove(path))).await
    }

    async fn create(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> Result<bool, FilesError> {
        awaited(|| {
            if self.0.lock().told.names_empty_first() {
                return self.create_empty_first(path, contents, kept);
            }
            let create = |tree: &mut Tree| tree.create(path, contents, kept);
            self.answer(path.into(), Call::Create, create)
        })
        .await
    }

    async fn rename(&self, from: &Below, to: &Below, kept: Kept) -> Result<bool, FilesError> {
        let rename = |tree: &mut Tree| tree.rename(from, to, kept);
        awaited(|| self.answer(from.into(), Call::Move, rename)).await
    }

    async fn exists(&self, path: &Below) -> Result<bool, FilesError> {
        awaited(|| self.answer(path.into(), Call::Look, |tree| tree.exists(path))).await
    }

    async fn make_directory(&self, path: &Below, kept: Kept) -> Result<bool, FilesError> {
        let make = |tree: &mut Tree| tree.make_directory(path, kept);
        awaited(|| self.answer(path.into(), Call::Make, make)).await
    }

    async fn remove_directory(&self, path: &Below) -> Result<bool, FilesError> {
        let remove = |tree: &mut Tree| tree.remove_directory(path);
        awaited(|| self.answer(path.into(), Call::Remove, remove)).await
    }

    async fn list(
        &self,
        directory: Place<'_>,
        most: usize,
    ) -> Result<Option<Vec<Entry>>, FilesError> {
        awaited(|| self.answer(directory, Call::Look, |tree| tree.list(directory, most))).await
    }

    async fn walk(
        &self,
        directory: Place<'_>,
        walk: Walk<'_>,
        after: &Cursor,
    ) -> Result<Option<Walked>, FilesError> {
        let walked = |tree: &mut Tree| tree.walk(directory, walk, after);
        awaited(|| self.answer(directory, Call::Look, walked)).await
    }

    async fn modified(&self, path: &Below) -> Result<Option<SystemTime>, FilesError> {
        awaited(|| self.answer(path.into(), Call::Look, |tree| tree.modified(path))).await
    }
}

/// A file staged for a tree: its bytes, until it is spent.
struct FakeStaged {
    files: FakeFiles,
    path: Below,
    kept: Kept,
    held: Option<Vec<u8>>,
}

impl FakeStaged {
    /// What it holds, or the refusal of a file that is spent.
    fn open(&mut self) -> Result<&mut Vec<u8>, FilesError> {
        let path = &self.path;
        self.held.as_mut().ok_or_else(|| {
            FilesError::new(
                FilesErrorKind::Refused,
                path,
                "the file is no longer being written",
            )
        })
    }
}

impl Staged for FakeStaged {
    /// A piece is a write of the path, and fails as the next call is told to.
    async fn add(&mut self, piece: Vec<u8>) -> Result<(), FilesError> {
        self.open()?;
        let (files, path) = (self.files.clone(), self.path.clone());
        let added = awaited(|| files.answer((&path).into(), Call::Write, |_| Ok(()))).await;
        if added.is_err() {
            self.held = None;
        }
        added?;
        self.open()?.extend(piece);
        Ok(())
    }

    async fn land(&mut self) -> Result<(), FilesError> {
        let contents = std::mem::take(self.open()?);
        self.held = None;
        self.files.write(&self.path, contents, self.kept).await
    }

    fn abandon(&mut self) -> impl Future<Output = Result<(), FilesError>> + Send {
        let open = self.open().map(|_| ());
        self.held = None;
        ready(open)
    }
}

/// The time of the change `count`, which is seconds no clock runs out of.
fn at(count: u64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(Duration::from_secs(count))
}

impl Tree {
    /// Which version the file at `path` is, where there is one: the one the
    /// last change of it made.
    fn version(&self, path: &Below) -> Option<Version> {
        let written = self.files.get(path.segments())?;
        Some(Version {
            length: u64::try_from(written.contents.len()).unwrap_or(u64::MAX),
            tag: format!("\"change-{}\"", written.changed),
            modified: at(written.changed),
        })
    }

    /// The `length` bytes from `first` of the file at `path`, where it is
    /// `version`.
    fn piece(
        &self,
        path: &Below,
        version: &Version,
        first: u64,
        length: u64,
    ) -> Result<Vec<u8>, FilesError> {
        if self.version(path).as_ref() != Some(version) {
            return Err(FilesError::new(FilesErrorKind::Changed, path, ""));
        }
        let count = |bytes: u64| usize::try_from(bytes).unwrap_or(usize::MAX);
        let held = self.files.get(path.segments());
        let held = held.into_iter().flat_map(|written| &written.contents);
        Ok(held
            .skip(count(first))
            .take(count(length))
            .copied()
            .collect())
    }
}

/// A file opened in a tree, as the version it was.
struct FakeOpened {
    files: FakeFiles,
    path: Below,
    version: Version,
}

impl Opened for FakeOpened {
    fn version(&self) -> Version {
        self.version.clone()
    }

    async fn read(&mut self, first: u64, most: u64) -> Result<Vec<u8>, FilesError> {
        let (path, version) = (&self.path, &self.version);
        let length = version.holds(first, most);
        let piece = |tree: &mut Tree| tree.piece(path, version, first, length);
        awaited(|| self.files.answer(path.into(), Call::Read, piece)).await
    }
}

impl OpenedFiles for FakeFiles {
    async fn open(&self, path: &Below) -> Result<Option<Box<dyn DynOpened>>, FilesError> {
        let opened = |tree: &mut Tree| {
            // What a read refuses is refused here, whatever its length.
            tree.read(path, u64::MAX)?;
            Ok(tree.version(path))
        };
        let version = awaited(|| self.answer(path.into(), Call::Read, opened)).await?;
        Ok(version.map(|version| {
            Box::new(FakeOpened {
                files: self.clone(),
                path: path.clone(),
                version,
            }) as Box<dyn DynOpened>
        }))
    }
}

impl StagedFiles for FakeFiles {
    async fn stage(&self, path: &Below, kept: Kept) -> Result<Box<dyn DynStaged>, FilesError> {
        let way = |tree: &mut Tree| {
            let missing = tree.to_make(path, kept)?;
            tree.make(missing, kept);
            Ok(())
        };
        awaited(|| self.answer(path.into(), Call::Write, way)).await?;
        Ok(Box::new(FakeStaged {
            files: self.clone(),
            path: path.clone(),
            kept,
            held: Some(Vec::new()),
        }))
    }

    async fn sweep(&self, before: SystemTime, most: usize) -> Result<usize, FilesError> {
        awaited(|| {
            self.answer(Place::Root, Call::Remove, |tree| {
                let mut swept = 0_usize;
                tree.left.retain(|at| {
                    let goes = *at < before && swept < most;
                    swept = swept.saturating_add(usize::from(goes));
                    !goes
                });
                Ok(swept)
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests;
