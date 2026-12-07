//! Files below a directory, in memory.

use std::collections::BTreeMap;

use lunarlight_files::{Below, Files, FilesError, FilesErrorKind, Kept};

use crate::awaited::awaited;
use crate::held::Held;

/// A [`Files`] in memory, for the test of what keeps its state in files, with
/// no disk under it. It passes
/// [`files_conformance`](crate::conformance::files_conformance) as a
/// directory of a real file system does.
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
///
/// Every directory it makes is the writer's own, and it holds no link, so
/// it never refuses a write as [`FilesErrorKind::NotOwned`] or a link as
/// `Escaped` of its own accord: a test that needs either asks for it with
/// [`FakeFiles::fail_next`].
///
/// It counts the reads, writes and removals of each path that were waited
/// for, whatever they answered: what a test asks to see that a file was
/// read once, or not written again when nothing in it changed.
///
/// A call nobody waits for does nothing, as with a real directory, and is
/// not counted. Its `Debug` shows nothing of what it holds, which may be a
/// credential.
#[derive(Debug, Default)]
pub struct FakeFiles(Held<Tree>);

/// What it holds, each path as its segments.
#[derive(Default)]
struct Tree {
    fails: Option<FilesError>,
    files: BTreeMap<Vec<String>, Written>,
    /// Each directory below the root, with the mode it was made with.
    directories: BTreeMap<Vec<String>, u32>,
    /// The calls each path was asked, there or not.
    counted: BTreeMap<Vec<String>, Counted>,
}

/// How many times a path was read, written and removed.
#[derive(Default, Clone, Copy)]
struct Counted {
    reads: usize,
    writes: usize,
    removals: usize,
}

/// A call to the port, as it is counted.
#[derive(Clone, Copy)]
enum Call {
    Read,
    Write,
    Remove,
}

impl Counted {
    /// The count of `call`.
    const fn of(&mut self, call: Call) -> &mut usize {
        match call {
            Call::Read => &mut self.reads,
            Call::Write => &mut self.writes,
            Call::Remove => &mut self.removals,
        }
    }
}

/// A file, and how it was asked to be kept.
struct Written {
    contents: Vec<u8>,
    kept: Kept,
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

    fn write(&mut self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        let missing = match self.way(path)? {
            Way::Open => Vec::new(),
            Way::Missing(missing) if kept.makes() => missing,
            Way::Missing(_) => {
                return Err(FilesError::new(
                    FilesErrorKind::Absent,
                    path,
                    "the write makes no directory",
                ));
            }
        };
        if self.is_directory(path) {
            return Err(FilesError::new(
                FilesErrorKind::Refused,
                path,
                "a directory stands where the file would go",
            ));
        }
        for directory in missing {
            self.directories.insert(directory, kept.directory_mode());
        }
        self.files
            .insert(path.segments().to_vec(), Written { contents, kept });
        Ok(())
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

impl FakeFiles {
    /// Files below an empty directory.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Fails the next call with `error`, with nothing read, written or
    /// removed: a link on the way, a directory that is somebody else's, a
    /// full disk.
    pub fn fail_next(&self, error: FilesError) {
        self.0.lock().fails = Some(error);
    }

    /// Makes the directory `path`, and each that is missing above it, made
    /// as `mode`, as another program or the operator would before the test
    /// runs: where a write that makes no directory goes.
    ///
    /// # Errors
    ///
    /// [`FilesErrorKind::Escaped`] where a file stands at `path` or on the
    /// way to it.
    pub fn make_directory(&self, path: &Below, mode: u32) -> Result<(), FilesError> {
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
            tree.directories.entry(step.to_vec()).or_insert(mode);
        }
        Ok(())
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
        self.counted(path).reads
    }

    /// How many times `path` was written, whatever each write answered.
    #[must_use]
    pub fn writes(&self, path: &Below) -> usize {
        self.counted(path).writes
    }

    /// How many times `path` was removed, whatever each removal answered.
    #[must_use]
    pub fn removals(&self, path: &Below) -> usize {
        self.counted(path).removals
    }

    fn counted(&self, path: &Below) -> Counted {
        self.0
            .lock()
            .counted
            .get(path.segments())
            .copied()
            .unwrap_or_default()
    }

    /// The tree, counted as `call` of `path`, unless this call is to fail.
    fn answer<T>(
        &self,
        path: &Below,
        call: Call,
        answer: impl FnOnce(&mut Tree) -> Result<T, FilesError>,
    ) -> Result<T, FilesError> {
        let mut tree = self.0.lock();
        let count = tree
            .counted
            .entry(path.segments().to_vec())
            .or_default()
            .of(call);
        // No test makes `usize::MAX` calls; past it, the count stays there.
        *count = count.saturating_add(1);
        match tree.fails.take() {
            Some(error) => Err(error),
            None => answer(&mut tree),
        }
    }
}

impl Files for FakeFiles {
    async fn read(&self, path: &Below, most: u64) -> Result<Option<Vec<u8>>, FilesError> {
        awaited(|| self.answer(path, Call::Read, |tree| tree.read(path, most))).await
    }

    async fn write(&self, path: &Below, contents: Vec<u8>, kept: Kept) -> Result<(), FilesError> {
        awaited(|| self.answer(path, Call::Write, |tree| tree.write(path, contents, kept))).await
    }

    async fn remove(&self, path: &Below) -> Result<bool, FilesError> {
        awaited(|| self.answer(path, Call::Remove, |tree| tree.remove(path))).await
    }
}

#[cfg(test)]
mod tests;
