//! Many files read in one query of a forge's GraphQL API, where it has one.
//!
//! A caller that reads every file below a directory reads each through the
//! REST API with a request of its own. GitHub's GraphQL API reads a blob by
//! an expression, a reference, `:` and its path, many under aliases of one
//! query; GitLab's reads the blobs of many paths at one reference. Each
//! answers a blob's text alone, so a file that is not text, that the
//! answer does not hold whole, or that it does not hold at all is found as
//! none, for the caller to read through the REST API as any file is.
//! Forgejo has no GraphQL API.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use lunarlight_http::{Flow, Request, Response, Step};
use serde_json::{Map, Value, json};

use super::checked_path;
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::request;
use crate::query::answered;
use crate::repository::{Repository, queried};

/// The most files one query reads: as many as GitHub answers items of a
/// connection, and GitLab a page of its blobs.
pub const MOST_TEXTS: usize = 100;

/// One file a read of many asks for: its path, at a reference, a branch, a
/// tag or a commit.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileAt {
    reference: String,
    path: String,
}

impl FileAt {
    /// The file at `path` at `reference`.
    #[must_use]
    pub fn new(reference: &str, path: &str) -> Self {
        Self {
            reference: reference.to_owned(),
            path: path.to_owned(),
        }
    }

    /// The reference it is read at.
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// The flow that reads many files in one query of the forge's GraphQL
/// API: the bytes of each, in the order asked, or none where the answer
/// does not hold it whole as text, for the caller to read through the REST
/// API.
///
/// Its query changes nothing, so its request may be sent again where it
/// failed in a way that may pass.
#[derive(Debug)]
pub struct ReadingTexts {
    forge: Forge,
    files: Vec<FileAt>,
    request: Request,
}

impl Flow for ReadingTexts {
    type Output = Vec<Option<Vec<u8>>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As a query of [`Api::graphql`](crate::Api::graphql) is refused: a
    /// token that may not use the GraphQL API is refused as the forge says,
    /// and the caller reads each file through the REST API.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let answered = answered(self.forge, &response)?;
        let data = answered.data().unwrap_or(&Value::Null);
        Ok(Step::Done(read(self.forge, data, &self.files)))
    }
}

impl Repository {
    /// The flow that reads each of `files` in one query of the forge's
    /// GraphQL API, where it has one that reads them: GitHub's, each at its
    /// own reference, and GitLab's, all at one.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `files` is empty; [`Kind::TooMany`] where it
    /// holds more than [`MOST_TEXTS`]; [`Kind::BadName`] where a reference
    /// is empty or longer than is read, and [`Kind::BadPath`] where a path
    /// is not a file's; and [`Kind::Unsupported`] where the forge has no
    /// GraphQL API that reads them: on Forgejo, for a GitLab project named
    /// by its number, which GitLab's GraphQL API names by its path, and on
    /// GitLab for files at more than one reference.
    pub fn texts(&self, files: &[FileAt]) -> Result<ReadingTexts, Error> {
        let Some(first) = files.first() else {
            return Err(Error::new(Kind::Empty));
        };
        if files.len() > MOST_TEXTS {
            return Err(Error::new(Kind::TooMany));
        }
        for file in files {
            queried(&file.reference)?;
            checked_path(&file.path)?;
        }
        let path = self.path();
        let (query, variables) = match self.forge() {
            Forge::GitHub => github(path, files),
            Forge::GitLab => {
                // A project named by its number has no `/` in its path.
                let named = path.contains('/');
                let one = files.iter().all(|file| file.reference == first.reference);
                if !named || !one {
                    return Err(Error::new(Kind::Unsupported));
                }
                let paths: Vec<&str> = files.iter().map(FileAt::path).collect();
                let variables = json!({ "path": path, "ref": first.reference, "paths": paths });
                (GITLAB.to_owned(), variables)
            }
            Forge::Forgejo => return Err(Error::new(Kind::Unsupported)),
        };
        Ok(ReadingTexts {
            forge: self.forge(),
            files: files.to_vec(),
            request: request(self.api(), &query, &variables).repeatable(),
        })
    }
}

/// GitLab's query of the blobs of many paths at one reference.
const GITLAB: &str = "query($path: ID!, $ref: String!, $paths: [String!]!) { \
     project(fullPath: $path) { repository { \
     blobs(ref: $ref, paths: $paths, first: 100) { \
     nodes { path rawTextBlob size } } } } }";

/// GitHub's query, and its variables, of each of `files` of the repository
/// at `path`: each a blob by its expression, under an alias of its own.
fn github(path: &str, files: &[FileAt]) -> (String, Value) {
    let (owner, name) = path.split_once('/').unwrap_or_default();
    let mut declared = String::from("$owner: String!, $name: String!");
    let mut fields = String::new();
    let mut variables = Map::new();
    variables.insert("owner".to_owned(), Value::from(owner));
    variables.insert("name".to_owned(), Value::from(name));
    for (at, file) in files.iter().enumerate() {
        // Writing to a `String` does not fail.
        let _ = write!(declared, ", $f{at}: String!");
        let _ = write!(
            fields,
            " f{at}: object(expression: $f{at}) {{ ... on Blob {{ text isBinary isTruncated byteSize }} }}"
        );
        let expression = format!("{}:{}", file.reference, file.path);
        variables.insert(format!("f{at}"), Value::from(expression));
    }
    let query =
        format!("query({declared}) {{ repository(owner: $owner, name: $name) {{{fields} }} }}");
    (query, Value::Object(variables))
}

/// What `data`, `forge`'s answer to the query of each of `files`, holds of
/// each: its bytes, or none where the file is to be read through the REST
/// API.
fn read(forge: Forge, data: &Value, files: &[FileAt]) -> Vec<Option<Vec<u8>>> {
    if forge == Forge::GitHub {
        let repository = data.get("repository");
        return (0..files.len())
            .map(|at| {
                let blob = repository?.get(format!("f{at}"))?;
                let whole = blob.get("isBinary") == Some(&Value::Bool(false))
                    && blob.get("isTruncated") == Some(&Value::Bool(false));
                whole
                    .then(|| text(blob.get("text")?, blob.get("byteSize")?))
                    .flatten()
            })
            .collect();
    }
    let nodes = data
        .pointer("/project/repository/blobs/nodes")
        .and_then(Value::as_array);
    let mut read: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    for node in nodes.into_iter().flatten() {
        let blob = node.get("path").and_then(Value::as_str).zip(
            node.get("rawTextBlob")
                .zip(node.get("size"))
                .and_then(|(content, size)| text(content, size)),
        );
        if let Some((path, content)) = blob {
            read.insert(path, content);
        }
    }
    files.iter().map(|file| read.remove(file.path())).collect()
}

/// The bytes of `content`, a blob's text, where it holds as many as `size`
/// says the blob does: a number, or the decimal text of one, as GitLab
/// writes a large number.
pub(super) fn text(content: &Value, size: &Value) -> Option<Vec<u8>> {
    let content = content.as_str()?;
    let size = match size {
        Value::String(size) => size.parse().ok()?,
        size => size.as_u64()?,
    };
    (u64::try_from(content.len()).ok()? == size).then(|| content.as_bytes().to_vec())
}

#[cfg(test)]
mod tests;
