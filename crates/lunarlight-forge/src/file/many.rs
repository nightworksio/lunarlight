//! Many files read at one commit, each with the revision a write names.
//!
//! GitHub's GraphQL API reads a hundred files in one query, each blob with
//! its sha, which is the revision a write compares. It says of a link the
//! path it leads to, of a file that is not text nothing, and of a long one a
//! part, so what it does not hold whole as a plain file is read through the
//! REST API, whose answer says which it is. GitLab's says no commit a file
//! was last changed by, which is what its writes compare, and Forgejo has no
//! such API: on both each file is one request.

use std::fmt::Write as _;

use lunarlight_http::{Flow, Request, Response, Step};
use serde_json::{Map, Value};

use super::graphed::LINK;
use super::texts::text;
use super::{File, MOST_TEXTS, ReadFile, Revision};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::request;
use crate::query::answered;
use crate::repository::Repository;

/// What a read of many files found at one path.
///
/// Whoever may write to a branch may put anything at a path of it, so what
/// is no file, or is too long to read, is told of its own path and leaves
/// the rest read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileRead {
    /// The file.
    File(File),
    /// Nothing is there.
    Nothing,
    /// What is there is no file: a directory, a link or a submodule.
    NotAFile,
    /// The file is longer than an answer is read within, or than the
    /// operator of a Forgejo lets it answer.
    TooLong,
}

impl FileRead {
    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::File(_) => "file",
            Self::Nothing => "nothing",
            Self::NotAFile => "not_a_file",
            Self::TooLong => "too_long",
        }
    }

    /// The file, taken, where there is one that was read.
    #[must_use]
    pub fn into_file(self) -> Option<File> {
        match self {
            Self::File(file) => Some(file),
            Self::Nothing | Self::NotAFile | Self::TooLong => None,
        }
    }
}

/// The flow that reads many files at one commit: what is at each path, in
/// the order asked, a file with the [`Revision`] a write names to replace it.
///
/// On GitHub one query reads them all, and each it does not hold whole as a
/// plain file is read through the REST API, as every one is where the token
/// may not use the GraphQL API. A file the query read carries no `ETag`.
///
/// Each request changes nothing, so it may be sent again where it failed in
/// a way that may pass.
#[derive(Debug)]
pub struct ReadingFiles {
    files: Vec<ReadFile>,
    first: Request,
    queried: bool,
    read: Vec<Option<FileRead>>,
    /// The file being read through the REST API, by its index, and none
    /// while the query is answered.
    reading: Option<(usize, ReadFile)>,
}

impl ReadingFiles {
    /// Keeps each file the query's answer holds whole.
    ///
    /// # Errors
    ///
    /// Where the forge may answer the query later: one that refuses it is
    /// asked for each file in a request of its own.
    fn queried(&mut self, response: &Response) -> Result<(), Error> {
        let answered = match answered(Forge::GitHub, response) {
            Ok(answered) => answered,
            Err(error) if error.transient() => return Err(error),
            Err(_) => return Ok(()),
        };
        let commit = answered
            .data()
            .and_then(|data| data.pointer("/repository/object"));
        for (at, (slot, file)) in self.read.iter_mut().zip(&self.files).enumerate() {
            *slot = commit
                .and_then(|commit| commit.get(format!("f{at}")))
                .and_then(|entry| whole(&file.path, entry))
                .map(FileRead::File);
        }
        Ok(())
    }

    /// The request of the first file that is not read yet, or what was read
    /// of each where none is left.
    fn next(&mut self) -> Step<Vec<FileRead>> {
        let unread = self.read.iter().position(Option::is_none);
        match unread.and_then(|at| Some((at, self.files.get(at)?.clone()))) {
            Some((at, mut file)) => {
                let request = file.start();
                self.reading = Some((at, file));
                Step::Send(request)
            }
            None => Step::Done(
                std::mem::take(&mut self.read)
                    .into_iter()
                    .flatten()
                    .collect(),
            ),
        }
    }
}

impl Flow for ReadingFiles {
    type Output = Vec<FileRead>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.read = vec![None; self.files.len()];
        self.reading = if self.queried {
            None
        } else {
            self.files.first().map(|file| (0, file.clone()))
        };
        self.first.clone()
    }

    /// # Errors
    ///
    /// As a read of one file is refused, but where what is at its path is no
    /// file or is too long to read, which is found of that path.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let Some((at, mut file)) = self.reading.take() else {
            self.queried(&response)?;
            return Ok(self.next());
        };
        let read = match file.answer(response) {
            Ok(Step::Send(request)) => {
                self.reading = Some((at, file));
                return Ok(Step::Send(request));
            }
            Ok(Step::Done(Some(file))) => FileRead::File(file),
            Ok(Step::Done(None)) => FileRead::Nothing,
            Err(error) => match error.reason() {
                Kind::NotAFile => FileRead::NotAFile,
                Kind::TooLong => FileRead::TooLong,
                _ => return Err(error),
            },
        };
        if let Some(slot) = self.read.get_mut(at) {
            *slot = Some(read);
        }
        Ok(self.next())
    }
}

/// The file at `path`, where `entry`, what GitHub's GraphQL API says is
/// there, is a plain one whose text it holds whole.
fn whole(path: &str, entry: &Value) -> Option<File> {
    let blob = entry.get("object")?;
    let mode = entry.get("mode")?;
    let plain =
        entry.get("type")?.as_str()? == "blob" && mode.is_number() && mode.as_u64() != Some(LINK);
    let held = blob.get("isBinary")? == &Value::Bool(false)
        && blob.get("isTruncated")? == &Value::Bool(false);
    if !(plain && held) {
        return None;
    }
    let sha = blob.get("oid")?.as_str()?.to_owned();
    Some(File {
        path: path.to_owned(),
        revision: Revision::new(sha.clone()),
        sha,
        content: text(blob.get("text")?, blob.get("byteSize")?)?,
        etag: None,
    })
}

/// GitHub's query, and its variables, of the file at each of `paths` at the
/// commit `reference` names in the repository at `path`, each under an alias
/// of its own. The commit is named once, so every file is of one commit
/// where `reference` is a branch that moves meanwhile.
fn query(path: &str, reference: &str, paths: &[&str]) -> (String, Value) {
    let (owner, name) = path.split_once('/').unwrap_or_default();
    let mut declared = String::from("$owner: String!, $name: String!, $at: String!");
    let mut fields = String::new();
    let mut variables = Map::new();
    variables.insert("owner".to_owned(), Value::from(owner));
    variables.insert("name".to_owned(), Value::from(name));
    variables.insert("at".to_owned(), Value::from(reference));
    for (at, path) in paths.iter().enumerate() {
        // Writing to a `String` does not fail.
        let _ = write!(declared, ", $p{at}: String!");
        let _ = write!(
            fields,
            " f{at}: file(path: $p{at}) {{ type mode object {{ ... on Blob {{ \
             oid text isBinary isTruncated byteSize }} }} }}"
        );
        variables.insert(format!("p{at}"), Value::from(*path));
    }
    let query = format!(
        "query({declared}) {{ repository(owner: $owner, name: $name) {{ \
         object(expression: $at) {{ ... on Commit {{{fields} }} }} }} }}"
    );
    (query, Value::Object(variables))
}

impl Repository {
    /// The flow that reads the file at each of `paths` at `reference`, a
    /// commit, a branch or a tag, with the revision a write names to replace
    /// it: on GitHub in one query of its GraphQL API, and elsewhere in a
    /// request each, as [`file`](Self::file) reads one.
    ///
    /// A caller that names a commit reads every file as of that commit. One
    /// that names a branch may be answered files of two commits where it
    /// moves between two requests.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `paths` is empty; [`Kind::TooMany`] where it
    /// holds more than [`MOST_TEXTS`]; [`Kind::BadName`] where `reference`
    /// is empty or longer than is read; and [`Kind::BadPath`] where a path
    /// is not a file's.
    pub fn read_files(&self, reference: &str, paths: &[&str]) -> Result<ReadingFiles, Error> {
        if paths.len() > MOST_TEXTS {
            return Err(Error::new(Kind::TooMany));
        }
        let files = paths
            .iter()
            .map(|path| self.file(reference, path))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(first) = files.first() else {
            return Err(Error::new(Kind::Empty));
        };
        let queried = self.forge() == Forge::GitHub;
        let first = if queried {
            let (query, variables) = query(self.path(), reference, paths);
            request(self.api(), &query, &variables).repeatable()
        } else {
            first.request.clone()
        };
        Ok(ReadingFiles {
            read: Vec::new(),
            files,
            first,
            queried,
            reading: None,
        })
    }
}

#[cfg(test)]
mod tests;
