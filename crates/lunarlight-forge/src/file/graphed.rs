//! A change written on a GitHub branch through its GraphQL API, in two
//! requests whatever the files it writes.
//!
//! The Git data API writes several files in a request for each blob, then
//! the tree, the commit and the move of the branch, after one compare of
//! each file at the head: twice the files and five more. The GraphQL API
//! reads the head and every file at it in one query, and `createCommitOnBranch`
//! writes them in one mutation that moves the branch from that head alone,
//! so a branch that moved on in between is not written over.

use std::fmt::Write as _;

use lunarlight_http::{Flow, Request, Response, Step};
use serde_json::{Map, Value, json};

use super::{Change, Changed, Committed, checked_change, encoded};
use crate::answer::declined;
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::{NOT_FOUND, request, sealed};
use crate::query::{Answered, answered, said};
use crate::repository::Repository;

/// The type of the error GitHub lists where the branch is no longer at the
/// head a commit expects.
const STALE: &str = "STALE_DATA";

/// The mode git gives a symbolic link: a blob, but no plain file, as
/// GitHub's contents API tells one apart.
pub(super) const LINK: u64 = 0o120_000;

/// The mutation that writes a commit on a branch from the head it expects.
const MUTATION: &str = "mutation($input: CreateCommitOnBranchInput!) { \
     createCommitOnBranch(input: $input) { commit { oid } } }";

/// Where the flow stands: the head and the files read, or the commit
/// written.
#[derive(Debug)]
enum Stage {
    Read,
    Write,
}

/// The flow that writes a [`Change`] on a GitHub branch as one commit
/// through its GraphQL API: one query reads the branch's head and each
/// file at it, which is compared with what the change expects, and one
/// mutation writes the commit from that head alone.
///
/// The commit's message is written as GitHub's GraphQL API takes one: its
/// first line as the headline, and what follows the blank line after it,
/// or the line end where there is none, as the body. Each file it makes or
/// replaces is a plain file.
///
/// Its query may be sent again; its mutation is not said to be
/// repeatable, as one sent twice is refused the second time.
#[derive(Debug)]
pub struct CommittingGraphed {
    repository: Repository,
    branch: String,
    change: Change,
    stage: Stage,
}

impl CommittingGraphed {
    /// The query of the branch's head and of each file the change writes,
    /// under an alias of its own, at it.
    fn read(&self) -> Request {
        let mut declared = String::from("$owner: String!, $name: String!, $ref: String!");
        let mut fields = String::new();
        let (owner, name) = self.repository.path().split_once('/').unwrap_or_default();
        let mut variables = Map::new();
        variables.insert("owner".to_owned(), Value::from(owner));
        variables.insert("name".to_owned(), Value::from(name));
        let qualified = format!("refs/heads/{}", self.branch);
        variables.insert("ref".to_owned(), Value::from(qualified));
        for (at, file) in self.change.files.iter().enumerate() {
            let _ = write!(declared, ", $p{at}: String!");
            let _ = write!(fields, " f{at}: file(path: $p{at}) {{ type mode oid }}");
            variables.insert(format!("p{at}"), Value::from(file.path()));
        }
        let query = format!(
            "query({declared}) {{ repository(owner: $owner, name: $name) {{ \
             ref(qualifiedName: $ref) {{ target {{ ... on Commit {{ oid{fields} }} }} }} }} }}"
        );
        request(self.repository.api(), &query, &Value::Object(variables)).repeatable()
    }

    /// The mutation that writes the change on the branch from `head`.
    fn write(&self, head: &str) -> Request {
        let files = self
            .change
            .files
            .iter()
            .map(|file| (file.path(), file.content()));
        writes(
            &self.repository,
            &self.branch,
            &self.change.message,
            head,
            files,
        )
    }
}

/// The mutation that writes a commit of `message` on `branch` from `head`
/// alone: each of `files`, its path and what it is to hold, or nothing where
/// it is removed.
pub(super) fn writes<'f>(
    repository: &Repository,
    branch: &str,
    message: &str,
    head: &str,
    files: impl Iterator<Item = (&'f str, Option<&'f [u8]>)>,
) -> Request {
    let message = match message.split_once('\n') {
        Some((headline, body)) => {
            let body = body.strip_prefix('\n').unwrap_or(body);
            json!({ "headline": headline, "body": body })
        }
        None => json!({ "headline": message }),
    };
    let mut additions = Vec::new();
    let mut deletions = Vec::new();
    for (path, content) in files {
        match content {
            Some(content) => additions.push(json!({ "path": path, "contents": encoded(content) })),
            None => deletions.push(json!({ "path": path })),
        }
    }
    let input = json!({
        "branch": {
            "repositoryNameWithOwner": repository.path(),
            "branchName": branch,
        },
        "message": message,
        "expectedHeadOid": head,
        "fileChanges": { "additions": additions, "deletions": deletions },
    });
    sealed(repository.api(), MUTATION, &json!({ "input": input }))
}

/// The commit GitHub `answered`, with `status`, that the mutation of
/// [`writes`] made.
///
/// # Errors
///
/// [`Kind::Conflict`] where the branch is not at the head the mutation
/// expects; [`Kind::Missing`] where the repository or the branch is not
/// there; [`Kind::Declined`] where it is refused for any other reason, saying
/// what GitHub said; and [`Kind::Malformed`] where it answers no commit and
/// says nothing.
pub(super) fn landed(status: u16, answered: &Answered) -> Result<Committed, Error> {
    let commit = answered
        .data()
        .and_then(|data| data.pointer("/createCommitOnBranch/commit/oid"))
        .and_then(Value::as_str);
    if let Some(commit) = commit {
        let commit = commit.to_owned();
        return Ok(Committed { commit });
    }
    let errors = answered.errors();
    let named = |kind: &str| errors.iter().any(|error| error.kind() == Some(kind));
    Err(if errors.is_empty() {
        Error::new(Kind::Malformed)
    } else if named(STALE) {
        Error::new(Kind::Conflict)
    } else if named(NOT_FOUND) {
        Error::new(Kind::Missing)
    } else {
        declined(status, &said(errors))
    })
}

/// Why the read GitHub `answered`, with `status`, says nothing of the branch,
/// where it lists an error of anything but what is not there: a repository
/// or a file it shows the token none of is `null`, as one that is not there
/// is, and is not to be taken for it, or a file there would be written over
/// as one made.
fn refused(status: u16, answered: &Answered) -> Option<Error> {
    let errors = answered.errors();
    let refused = errors.iter().any(|error| error.kind() != Some(NOT_FOUND));
    refused.then(|| declined(status, &said(errors)))
}

impl Flow for CommittingGraphed {
    type Output = Committed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Stage::Read;
        self.read()
    }

    /// # Errors
    ///
    /// [`Kind::Missing`] where the repository or the branch is not there;
    /// [`Kind::Conflict`] where the branch holds other than the change
    /// expects, naming the file that differs, or moved on from the head
    /// read before the commit was written; as a query of the GraphQL API
    /// is refused; [`Kind::Declined`] where GitHub shows the token none of
    /// the repository or of a file, or refuses the mutation for any other
    /// reason, saying what GitHub said; and
    /// [`Kind::Malformed`] where it answers no commit and says nothing.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let answered = answered(Forge::GitHub, &response)?;
        let data = answered.data();
        match std::mem::replace(&mut self.stage, Stage::Read) {
            Stage::Read => {
                if let Some(refused) = refused(response.status, &answered) {
                    return Err(refused);
                }
                let head = data.and_then(|data| data.pointer("/repository/ref/target"));
                let oid = head
                    .and_then(|head| head.get("oid"))
                    .and_then(Value::as_str);
                let (Some(head), Some(oid)) = (head, oid) else {
                    return Err(Error::new(Kind::Missing));
                };
                for (at, file) in self.change.files.iter().enumerate() {
                    if !holds(file, head.get(format!("f{at}"))) {
                        return Err(Error::new(Kind::Conflict).of_file(file.path()));
                    }
                }
                let request = self.write(oid);
                self.stage = Stage::Write;
                Ok(Step::Send(request))
            }
            Stage::Write => landed(response.status, &answered).map(Step::Done),
        }
    }
}

/// Whether `entry`, what the head holds at `file`'s path, is what the
/// change expects there: no file where it makes one, and else a plain file
/// at its revision.
fn holds(file: &Changed, entry: Option<&Value>) -> bool {
    let Some(revision) = file.revision() else {
        return entry.is_none_or(Value::is_null);
    };
    entry.is_some_and(|entry| {
        entry.get("type").and_then(Value::as_str) == Some("blob")
            && entry.get("mode").and_then(Value::as_u64) != Some(LINK)
            && entry.get("oid").and_then(Value::as_str) == Some(revision.as_str())
    })
}

impl Repository {
    /// The flow that writes `change` on the GitHub branch `branch` as one
    /// commit through GitHub's GraphQL API, in two requests whatever the
    /// files it writes, each of its files compared with what it expects at
    /// the head the commit is written from.
    ///
    /// # Errors
    ///
    /// As [`commit_files`](Self::commit_files) refuses a change, and
    /// [`Kind::Unsupported`] on GitLab and Forgejo, whose commits APIs take
    /// a change whole, and where the change names an author or a committer,
    /// which GitHub's GraphQL API does not take.
    pub fn commit_files_graphed(
        &self,
        branch: &str,
        change: &Change,
    ) -> Result<CommittingGraphed, Error> {
        checked_change(branch, change)?;
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        change.signed.unnamed()?;
        Ok(CommittingGraphed {
            repository: self.clone(),
            branch: branch.to_owned(),
            change: change.clone(),
            stage: Stage::Read,
        })
    }
}

#[cfg(test)]
mod tests;
