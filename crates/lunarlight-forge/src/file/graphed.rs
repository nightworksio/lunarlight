//! A change written on a GitHub branch through its GraphQL API, in two
//! requests whatever the files it writes.
//!
//! The Git data API writes several files in a request for each blob, then
//! the tree, the commit and the move of the branch, after one compare of
//! each file at the head: twice the files and four more. The GraphQL API
//! reads the head and every file at it in one query, and `createCommitOnBranch`
//! writes them in one mutation that moves the branch from that head alone,
//! so a branch that moved on in between is not written over.

use std::fmt::Write as _;

use lunarlight_http::{Flow, Request, Response, Step};
use lunarlight_secret::withheld::Quoted;
use serde_json::{Map, Value, json};

use super::{Change, Changed, Committed, checked_change, encoded};
use crate::answer::declined;
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::{request, sealed};
use crate::query::answered;
use crate::repository::Repository;

/// The type of the error GitHub lists where the branch is no longer at the
/// head a commit expects.
const STALE: &str = "STALE_DATA";

/// The mode git gives a symbolic link: a blob, but no plain file, as
/// GitHub's contents API tells one apart.
const LINK: u64 = 0o120_000;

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
        let message = &self.change.message;
        let message = match message.split_once('\n') {
            Some((headline, body)) => {
                let body = body.strip_prefix('\n').unwrap_or(body);
                json!({ "headline": headline, "body": body })
            }
            None => json!({ "headline": message }),
        };
        let mut additions = Vec::new();
        let mut deletions = Vec::new();
        for file in &self.change.files {
            match file.content() {
                Some(content) => {
                    additions.push(json!({ "path": file.path(), "contents": encoded(content) }));
                }
                None => deletions.push(json!({ "path": file.path() })),
            }
        }
        let input = json!({
            "branch": {
                "repositoryNameWithOwner": self.repository.path(),
                "branchName": self.branch,
            },
            "message": message,
            "expectedHeadOid": head,
            "fileChanges": { "additions": additions, "deletions": deletions },
        });
        sealed(self.repository.api(), MUTATION, &json!({ "input": input }))
    }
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
    /// is refused; [`Kind::Declined`] where the mutation is refused for
    /// any other reason, saying what GitHub said; and
    /// [`Kind::Malformed`] where it answers no commit and says nothing.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let answered = answered(Forge::GitHub, &response)?;
        let data = answered.data();
        match std::mem::replace(&mut self.stage, Stage::Read) {
            Stage::Read => {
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
            Stage::Write => {
                let commit = data
                    .and_then(|data| data.pointer("/createCommitOnBranch/commit/oid"))
                    .and_then(Value::as_str);
                if let Some(commit) = commit {
                    let commit = commit.to_owned();
                    return Ok(Step::Done(Committed { commit }));
                }
                let errors = answered.errors();
                if errors.is_empty() {
                    return Err(Error::new(Kind::Malformed));
                }
                if errors.iter().any(|error| error.kind() == Some(STALE)) {
                    return Err(Error::new(Kind::Conflict));
                }
                let said: Vec<&str> = errors
                    .iter()
                    .filter_map(|error| error.message().map(Quoted::as_str))
                    .collect();
                Err(declined(response.status, &said.join("; ")))
            }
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
    /// a change whole.
    pub fn commit_files_graphed(
        &self,
        branch: &str,
        change: &Change,
    ) -> Result<CommittingGraphed, Error> {
        checked_change(branch, change)?;
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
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
