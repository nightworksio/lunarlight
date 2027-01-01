//! A set of files written onto a branch: each read, handed to the caller
//! to say what it should hold, and those that change committed, each only
//! where it is still as it was read.
//!
//! Each file is read through the REST API, one request a file, which
//! answers its bytes whatever they are, with the revision a write names.
//! The GraphQL query that reads many files at once answers text alone, and
//! cuts a long one short, so what it answers cannot be compared with the
//! bytes wanted.
//!
//! A file that changes is written at the revision it was read at, and one
//! that was not there is made only where none is. So a file another wrote
//! between the read and the commit is refused as a conflict, and never
//! written over.

use std::collections::BTreeSet;
use std::fmt;
use std::marker::PhantomData;

use lunarlight_http::{Flow, HttpError, Request, Response, Step};
use lunarlight_said::{Message, Said, Says, joined};

use super::{Change, Committing, File, MOST_CHANGED, ReadFile, Revision};
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::messages;
use crate::repository::{Repository, segment};

/// The most paths one set names: each is one request to read, and the
/// most that change are this many over [`MOST_CHANGED`] commits.
pub const MOST_WRITTEN: usize = 1000;

/// What the caller wants a file to hold.
#[derive(Clone, PartialEq, Eq)]
pub enum Wanted {
    /// What it holds now, or nothing where it is not there: it is left be.
    Leave,
    /// These bytes: the file is made or replaced, and left be where it
    /// holds them already.
    Hold(Vec<u8>),
    /// Nothing: the file is removed, and left be where it is not there.
    Remove,
}

impl fmt::Debug for Wanted {
    /// What a file is wanted to hold may be a credential, so it is shown by
    /// its length alone.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Leave => f.write_str("Leave"),
            Self::Hold(bytes) => write!(f, "Hold({} bytes)", bytes.len()),
            Self::Remove => f.write_str("Remove"),
        }
    }
}

/// Why a set of files was not written, or not all of it.
#[derive(Debug)]
#[non_exhaustive]
pub enum WriteError<E> {
    /// The caller's function failed for the file at `path`. Every file is
    /// read and asked of before any is written, so nothing was committed.
    Wanted {
        /// The file it was asked of.
        path: String,
        /// Why it failed, as the caller says.
        error: E,
    },
    /// A read or a commit was refused, or nothing answered it. The commits
    /// made before it stay on the branch.
    Refused {
        /// Why, as every flow of the crate says. A conflict names the file
        /// that differs where the forge says which, as GitHub's compare
        /// of several files does, or the commit wrote one file alone.
        /// GitLab and Forgejo refuse a commit of several files without
        /// saying which differed, and the conflict then names none. It is
        /// boxed, so what a flow answers stays small whatever it carries.
        error: Box<Error>,
        /// The sha of each commit made before it, in order.
        commits: Vec<String>,
    },
}

impl<E> WriteError<E> {
    /// The error's kind, in `snake_case`: `wanted`, or the kind of the
    /// refusal, as [`Error::kind`] names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Wanted { .. } => "wanted",
            Self::Refused { error, .. } => error.kind(),
        }
    }

    /// The sha of each commit made before the error, in order.
    #[must_use]
    pub fn commits(&self) -> &[String] {
        match self {
            Self::Wanted { .. } => &[],
            Self::Refused { commits, .. } => commits,
        }
    }

    /// The file the error is of, where it is of one.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Wanted { path, .. } => Some(path),
            Self::Refused { error, .. } => error.path(),
        }
    }
}

impl<E: fmt::Display> WriteError<E> {
    /// What the caller's function failed with is the caller's own words, so
    /// they are held apart from what may be shown in another language.
    fn message(&self) -> Message<'_> {
        match self {
            Self::Wanted { path, error } => {
                joined::because_words(&messages::write_untold(path), &error.to_string())
                    .into_owned()
            }
            Self::Refused { error, commits } => messages::write_refused(&**error, commits.len()),
        }
    }
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.message(), f)
    }
}

/// What it says, in no language.
impl<E: fmt::Display> Says for WriteError<E> {
    fn said(&self) -> Said<'_> {
        self.message().into()
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Wanted { error, .. } => Some(error),
            Self::Refused { error, .. } => Some(&**error),
        }
    }
}

impl<E> From<HttpError> for WriteError<E> {
    fn from(http: HttpError) -> Self {
        Self::Refused {
            error: Box::new(Error::unanswered(http)),
            commits: Vec::new(),
        }
    }
}

/// One file that changes, and how: made where it was not there, or
/// replaced or removed at the revision it was read at.
enum Kept {
    Made(String, Vec<u8>),
    Replaced(String, Vec<u8>, Revision),
    Removed(String, Revision),
}

impl Kept {
    fn path(&self) -> &str {
        match self {
            Self::Made(path, _) | Self::Replaced(path, _, _) | Self::Removed(path, _) => path,
        }
    }

    /// `change`, writing this file too.
    fn onto(&self, change: Change) -> Change {
        match self {
            Self::Made(path, to) => change.create(path, to.clone()),
            Self::Replaced(path, to, at) => change.update(path, to.clone(), at.clone()),
            Self::Removed(path, at) => change.delete(path, at.clone()),
        }
    }
}

/// What the file read as `held` changes to where `wanted` is wanted of it,
/// or nothing where it is left be.
fn changed(path: &str, held: Option<File>, wanted: Wanted) -> Option<Kept> {
    let path = path.to_owned();
    match (wanted, held) {
        (Wanted::Leave, _) | (Wanted::Remove, None) => None,
        (Wanted::Hold(bytes), None) => Some(Kept::Made(path, bytes)),
        (Wanted::Hold(bytes), Some(file)) if file.content() == bytes => None,
        (Wanted::Hold(bytes), Some(file)) => Some(Kept::Replaced(path, bytes, file.revision)),
        (Wanted::Remove, Some(file)) => Some(Kept::Removed(path, file.revision)),
    }
}

/// The message of the commit of index `at` of `of` in all: the caller's
/// alone where one commit writes every file, and where several do, the
/// caller's with which of them it is, counted from one.
fn message_of(message: &str, at: usize, of: usize) -> String {
    if of <= 1 {
        return message.to_owned();
    }
    format!("{message} ({}/{of})", at.saturating_add(1))
}

/// One file to read: its path, and the flow that reads it.
#[derive(Clone)]
struct Read {
    path: String,
    flow: ReadFile,
}

/// The flow that writes a set of files onto a branch, committing only
/// what changes and writing over nothing.
///
/// Each path is read, in the order given, and the caller's function is
/// handed the path and the bytes the file holds, or nothing where it is
/// not there. It answers what is [`Wanted`] of it. Every file is read
/// and asked of before any is written.
///
/// The files that change are committed [`MOST_CHANGED`] at a time, in the
/// order given, and the flow finds the sha of each commit, in order: none
/// where nothing changed, and then nothing was asked of the forge but the
/// reads.
///
/// Each is written at the revision it was read at, or made only where
/// none is, as [`Committing`] compares them: a file another changed
/// meanwhile is refused as a [`Kind::Conflict`]. GitLab compares a
/// revision apart from the commit it then makes, as [`Committing`] says.
///
/// Where several commits are made they are not one step: those made
/// before a refusal stay, and the [`WriteError::Refused`] names them. A
/// caller that calls again writes the rest, as what was written reads as
/// wanted already.
pub struct Writing<W, E> {
    repository: Repository,
    branch: String,
    message: String,
    /// The first file to read, and each after it, as every run starts.
    first: Read,
    rest: Vec<Read>,
    /// The file read, and the index among the rest of the one after it.
    reading: Read,
    next: usize,
    wanted: W,
    kept: Vec<Kept>,
    commits: Vec<String>,
    /// The commit written and its index, once the files are read.
    committing: Option<(usize, Box<Committing>)>,
    failed: PhantomData<fn() -> E>,
}

impl<W, E> fmt::Debug for Writing<W, E> {
    /// What the files come to hold is not shown: only where they are.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Writing")
            .field("repository", &self.repository.path())
            .field("branch", &self.branch)
            .field("paths", &self.paths().collect::<Vec<_>>())
            .field("commits", &self.commits)
            .finish_non_exhaustive()
    }
}

impl<W, E> Writing<W, E> {
    /// Each path the set names, in the order given.
    fn paths(&self) -> impl Iterator<Item = &str> {
        let all = std::iter::once(&self.first).chain(&self.rest);
        all.map(|read| read.path.as_str())
    }

    /// A refusal, with the commits made before it.
    fn refused(&mut self, error: Error) -> WriteError<E> {
        WriteError::Refused {
            error: Box::new(error),
            commits: std::mem::take(&mut self.commits),
        }
    }

    /// How many commits the files that change are written in.
    fn chunks(&self) -> usize {
        self.kept.len().div_ceil(MOST_CHANGED)
    }

    /// The step that writes the commit of index `at`, or the end, with
    /// every commit made, where none is left to write.
    fn commit(&mut self, at: usize) -> Result<Step<Vec<String>>, WriteError<E>> {
        let from = at.saturating_mul(MOST_CHANGED);
        let chunk = self.kept.iter().skip(from).take(MOST_CHANGED);
        let message = message_of(&self.message, at, self.chunks());
        let change = chunk.fold(Change::new(&message), |change, kept| kept.onto(change));
        if change.is_empty() {
            return Ok(Step::Done(std::mem::take(&mut self.commits)));
        }
        let made = self.repository.commit_files(&self.branch, &change);
        let mut flow = made.map_err(|error| self.refused(error))?;
        let request = flow.start();
        self.committing = Some((at, Box::new(flow)));
        Ok(Step::Send(request))
    }

    /// `error`, a commit's, naming the file it wrote where it is a
    /// conflict of the commit of index `at`, the forge named none, and the
    /// commit wrote one file alone.
    fn named(&self, at: usize, error: Error) -> Error {
        let from = at.saturating_mul(MOST_CHANGED);
        let mut chunk = self.kept.iter().skip(from).take(MOST_CHANGED);
        match (chunk.next(), chunk.next()) {
            (Some(only), None) if error.reason() == Kind::Conflict && error.path().is_none() => {
                error.of_file(only.path())
            }
            _ => error,
        }
    }
}

impl<W, E> Flow for Writing<W, E>
where
    W: FnMut(&str, Option<&[u8]>) -> Result<Wanted, E>,
{
    type Output = Vec<String>;
    type Error = WriteError<E>;

    fn start(&mut self) -> Request {
        self.kept.clear();
        self.commits.clear();
        self.committing = None;
        self.reading = self.first.clone();
        self.next = 0;
        self.reading.flow.start()
    }

    /// # Errors
    ///
    /// [`WriteError::Wanted`] where the caller's function fails, and
    /// [`WriteError::Refused`] as a [`ReadFile`] or a [`Committing`]
    /// fails, with the commits made before it.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Self::Error> {
        if let Some((at, mut flow)) = self.committing.take() {
            return match flow.answer(response) {
                Ok(Step::Send(next)) => {
                    self.committing = Some((at, flow));
                    Ok(Step::Send(next))
                }
                Ok(Step::Done(made)) => {
                    self.commits.push(made.commit().to_owned());
                    self.commit(at.saturating_add(1))
                }
                Err(error) => {
                    let error = self.named(at, error);
                    Err(self.refused(error))
                }
            };
        }
        let held = match self.reading.flow.answer(response) {
            Ok(Step::Done(held)) => held,
            Ok(Step::Send(next)) => return Ok(Step::Send(next)),
            Err(error) => return Err(self.refused(error)),
        };
        let path = self.reading.path.as_str();
        let wanted = (self.wanted)(path, held.as_ref().map(File::content));
        let wanted = wanted.map_err(|error| WriteError::Wanted {
            path: path.to_owned(),
            error,
        })?;
        self.kept.extend(changed(path, held, wanted));
        let Some(after) = self.rest.get(self.next) else {
            return self.commit(0);
        };
        self.reading = after.clone();
        self.next = self.next.saturating_add(1);
        Ok(Step::Send(self.reading.flow.start()))
    }

    /// Nothing answered: the commits made before it are named, as they are
    /// for any refusal.
    fn unanswered(&self, http: HttpError) -> Self::Error {
        WriteError::Refused {
            error: Box::new(Error::unanswered(http)),
            commits: self.commits.clone(),
        }
    }
}

impl Repository {
    /// The flow that writes the files at `paths` onto `branch`: each is
    /// read, `wanted` is asked what it should hold, and those that change
    /// are committed with `message`, each only where it is still as it was
    /// read. It finds the sha of each commit made, in order.
    ///
    /// Where the files that change are more than [`MOST_CHANGED`], each
    /// commit's message is `message` with which of them it is after it, as
    /// `(2/3)`.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `paths` is empty or `message` is blank;
    /// [`Kind::TooMany`] where `paths` holds more than [`MOST_WRITTEN`] or
    /// one twice; [`Kind::BadName`] where `branch` is empty, `.` or `..`,
    /// or longer than is read; and [`Kind::BadPath`] where a path is not a
    /// file's.
    pub fn write_files<W, E>(
        &self,
        branch: &str,
        paths: &[&str],
        message: &str,
        wanted: W,
    ) -> Result<Writing<W, E>, Error>
    where
        W: FnMut(&str, Option<&[u8]>) -> Result<Wanted, E>,
    {
        if blank(message) {
            return Err(Error::new(Kind::Empty));
        }
        // A read takes any name a query holds, and a commit only one that
        // is a segment of a path: the branch is held to that before a file
        // is read, so no set is read that could not be written.
        segment(branch)?;
        if paths.len() > MOST_WRITTEN {
            return Err(Error::new(Kind::TooMany));
        }
        let mut named = BTreeSet::new();
        let mut reads = Vec::with_capacity(paths.len());
        for path in paths {
            reads.push(Read {
                path: (*path).to_owned(),
                flow: self.file(branch, path)?,
            });
            if !named.insert(*path) {
                return Err(Error::new(Kind::TooMany));
            }
        }
        let mut reads = reads.into_iter();
        let Some(first) = reads.next() else {
            return Err(Error::new(Kind::Empty));
        };
        Ok(Writing {
            repository: self.clone(),
            branch: branch.to_owned(),
            message: message.to_owned(),
            reading: first.clone(),
            first,
            rest: reads.collect(),
            next: 0,
            wanted,
            kept: Vec::new(),
            commits: Vec::new(),
            committing: None,
            failed: PhantomData,
        })
    }
}

#[cfg(test)]
mod tests;
