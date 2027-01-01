//! What a test tells files in memory beforehand: which calls fail, and what
//! another writer does between two of them.

use lunarlight_files::{Below, FilesError, Kept};

use super::{Call, FakeFiles};

/// How often the calls a test tells to fail do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fails {
    /// The next one alone.
    Once,
    /// Each one, until [`FakeFiles::mend`].
    Always,
}

/// What runs after a read, as another writer that comes between it and what
/// the reader does next.
type Between = Box<dyn FnOnce(&FakeFiles) + Send>;

/// What the test told, the first told first.
#[derive(Default)]
pub(super) struct Told {
    faults: Vec<Fault>,
    between: Vec<(Vec<String>, Between)>,
    /// Whether a file made only where nothing stands takes its name empty.
    empty_first: bool,
    taken: Vec<(Vec<String>, Between)>,
}

/// Calls that fail.
struct Fault {
    kind: Kind,
    /// The path whose calls fail, or every path's.
    path: Option<Vec<String>>,
    fails: Fails,
    error: FilesError,
}

/// The calls that fail together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Read,
    /// Whatever puts bytes at a path, in place of a file or where none is.
    Write,
}

impl Kind {
    /// Which of the two `call` is, where it is either.
    const fn of(call: Call) -> Option<Self> {
        match call {
            Call::Read => Some(Self::Read),
            Call::Write | Call::Create => Some(Self::Write),
            Call::Remove | Call::Move | Call::Make | Call::Look => None,
        }
    }
}

impl Fault {
    /// Whether `call` of `path` is one that fails.
    fn meets(&self, path: &[String], call: Call) -> bool {
        Kind::of(call) == Some(self.kind) && self.path.as_deref().is_none_or(|of| of == path)
    }
}

impl Told {
    /// What `call` of `path` fails with, where the test told it to.
    pub(super) fn fault(&mut self, path: &[String], call: Call) -> Option<FilesError> {
        let at = self
            .faults
            .iter()
            .position(|fault| fault.meets(path, call))?;
        let fault = self.faults.get(at)?;
        let error = fault.error.clone();
        if fault.fails == Fails::Once {
            self.faults.remove(at);
        }
        Some(error)
    }

    /// What runs after `call` of `path`, where that is a read the test had
    /// something follow. It is taken, so a read of its own does not run it
    /// again.
    pub(super) fn between(&mut self, path: &[String], call: Call) -> Option<Between> {
        if Kind::of(call) != Some(Kind::Read) {
            return None;
        }
        let at = self
            .between
            .iter()
            .position(|(of, _)| of.as_slice() == path)?;
        Some(self.between.remove(at).1)
    }
}

impl Told {
    pub(super) const fn names_empty_first(&self) -> bool {
        self.empty_first
    }

    /// What runs once the name `path` was taken by an empty file, where the
    /// test had something follow. It is taken.
    pub(super) fn taken(&mut self, path: &[String]) -> Option<Between> {
        let mut taken = self.taken.iter();
        let at = taken.position(|(of, _)| of.as_slice() == path)?;
        Some(self.taken.remove(at).1)
    }
}

impl FakeFiles {
    /// Has each file that is made only where nothing stands take its name as an
    /// empty file first, and then go over that, as on a file system with
    /// neither a rename that refuses to replace nor hard links, such as exFAT
    /// on a Mac. One that is to be [named whole](Kept::named_whole) is refused
    /// as [`FilesErrorKind::Unsupported`](lunarlight_files::FilesErrorKind::Unsupported).
    pub fn name_empty_first(&self) {
        self.0.lock().told.empty_first = true;
    }

    /// Runs `between` once, when `path` is next made only where nothing stands
    /// and its name was taken by an empty file, before that is filled: another
    /// that comes in that moment. It follows nothing unless these files
    /// [name a file empty first](Self::name_empty_first).
    ///
    /// The file goes over the name after it, whether the empty one stands there
    /// still or was taken away, and is not made where that holds anything.
    pub fn after_name_taken(&self, path: &Below, between: impl FnOnce(&Self) + Send + 'static) {
        let path = path.segments().to_vec();
        self.0.lock().told.taken.push((path, Box::new(between)));
    }

    /// Fails the reads of `path` with `error`, the next one or each, and no
    /// other call.
    pub fn fail_reads(&self, path: &Below, fails: Fails, error: FilesError) {
        self.fail(Kind::Read, Some(path), fails, error);
    }

    /// Fails the writes of `path` with `error`, the next one or each, and no
    /// other call. A file made only where nothing stands is written too.
    /// Nothing is written, unless the error is that it was not flushed.
    pub fn fail_writes(&self, path: &Below, fails: Fails, error: FilesError) {
        self.fail(Kind::Write, Some(path), fails, error);
    }

    /// Fails each write of every path with `error`, until
    /// [`mend`](Self::mend), as a full disk does: what is there is still
    /// read, moved and removed.
    pub fn fail_every_write(&self, error: FilesError) {
        self.fail(Kind::Write, None, Fails::Always, error);
    }

    /// Answers every call again, whatever was told to fail. What follows a
    /// read still does.
    pub fn mend(&self) {
        let mut tree = self.0.lock();
        tree.fails = None;
        tree.told.faults.clear();
    }

    /// Runs `between` once, after the next read of `path` that is waited
    /// for, whatever it answers, and before the reader is told: another
    /// writer that changes the file between a read and the write that
    /// follows from it. It is handed these files, which it changes with
    /// [`hold_file`](Self::hold_file) and [`take_away`](Self::take_away).
    /// Of several for one path, each follows a read of its own, in turn.
    pub fn after_read(&self, path: &Below, between: impl FnOnce(&Self) + Send + 'static) {
        let path = path.segments().to_vec();
        self.0.lock().told.between.push((path, Box::new(between)));
    }

    /// Writes `contents` at `path` as another program would, kept as `kept`
    /// says. It is not asked of the port, so it is not counted and does not
    /// fail as a call is told to.
    ///
    /// # Errors
    ///
    /// As [`write`](lunarlight_files::Files::write) refuses what stands at
    /// `path` or on the way to it.
    pub fn hold_file(&self, path: &Below, contents: &[u8], kept: Kept) -> Result<(), FilesError> {
        self.0.lock().write(path, contents.to_vec(), kept)
    }

    /// Removes the file at `path` as another program would, and answers
    /// whether one was there. It is neither counted nor told to fail, as
    /// [`hold_file`](Self::hold_file) is not.
    ///
    /// # Errors
    ///
    /// As [`remove`](lunarlight_files::Files::remove) refuses what stands at
    /// `path` or on the way to it.
    pub fn take_away(&self, path: &Below) -> Result<bool, FilesError> {
        self.0.lock().remove(path)
    }

    fn fail(&self, kind: Kind, path: Option<&Below>, fails: Fails, error: FilesError) {
        self.0.lock().told.faults.push(Fault {
            kind,
            path: path.map(|path| path.segments().to_vec()),
            fails,
            error,
        });
    }
}

#[cfg(test)]
mod tests;
