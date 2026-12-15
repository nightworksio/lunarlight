//! A pull request merged by the method a caller names, at the head it
//! saw, and its branch brought up to date with its base.

use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::answer::{checked, json, refused};
use crate::api::Forge;
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::repository::{Repository, numbered};

/// How a pull request's commits are brought into its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MergeMethod {
    /// A merge commit.
    Merge,
    /// One commit of all its changes.
    Squash,
    /// Each of its commits, made again on the base.
    Rebase,
    /// The base moved on to its head, where the head holds the base: on
    /// Forgejo alone, whose call names it.
    FastForward,
}

impl MergeMethod {
    /// Every method, in this order.
    pub const ALL: [Self; 4] = [Self::Merge, Self::Squash, Self::Rebase, Self::FastForward];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Squash => "squash",
            Self::Rebase => "rebase",
            Self::FastForward => "fast_forward",
        }
    }

    /// The method as GitHub's `merge_method` and Forgejo's `Do` name it,
    /// where the forge's merge takes it by name.
    const fn named(self, forge: Forge) -> Option<&'static str> {
        match (forge, self) {
            (Forge::GitHub | Forge::Forgejo, Self::Merge) => Some("merge"),
            (Forge::GitHub | Forge::Forgejo, Self::Squash) => Some("squash"),
            (Forge::GitHub | Forge::Forgejo, Self::Rebase) => Some("rebase"),
            (Forge::Forgejo, Self::FastForward) => Some("fast-forward-only"),
            _ => None,
        }
    }
}

/// A merge a caller asks for: by which method, at which head, and with the
/// title and message of the commit it makes, where it gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    method: MergeMethod,
    head: String,
    title: Option<String>,
    message: Option<String>,
}

impl Merge {
    /// The merge by `method` of a pull request whose head is `head`, the
    /// full sha the caller saw: the forge refuses it where the branch has
    /// moved on since.
    #[must_use]
    pub fn new(method: MergeMethod, head: &str) -> Self {
        Self {
            method,
            head: head.to_owned(),
            title: None,
            message: None,
        }
    }

    /// The same merge, its commit titled `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same merge, its commit's message below its title `message`.
    #[must_use]
    pub fn message(mut self, message: &str) -> Self {
        self.message = Some(message.to_owned());
        self
    }

    /// The commit's message as GitLab takes it, its title and its message
    /// in one, parted by a blank line, where either is given.
    fn whole_message(&self) -> Option<String> {
        match (&self.title, &self.message) {
            (Some(title), Some(message)) => Some(format!("{title}\n\n{message}")),
            (Some(said), None) | (None, Some(said)) => Some(said.clone()),
            (None, None) => None,
        }
    }
}

/// What a merge came to: the commit it made, where the forge says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    sha: Option<String>,
}

impl Merged {
    /// The commit the merge left the base at: GitHub's `sha`, and GitLab's
    /// merge commit, or else its squashed commit. Forgejo answers nothing
    /// of it, and GitLab none where it moved the base on to the head.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.sha.as_deref()
    }
}

/// What GitHub answers a merge.
#[derive(Deserialize)]
struct HubMerged {
    sha: Option<String>,
}

/// What GitLab answers a merge: the merge request, merged.
#[derive(Deserialize)]
struct LabMerged {
    merge_commit_sha: Option<String>,
    squash_commit_sha: Option<String>,
}

/// The status GitLab answers a merge it cannot make as the merge request
/// stands, such as one that conflicts.
const NOT_ACCEPTABLE: u16 = 406;

/// The flow that merges a pull request, and reads what the merge came to.
///
/// Its request is not said to be repeatable: a merge sent twice may be
/// refused the second time as merged already.
#[derive(Debug)]
pub struct Merging {
    forge: Forge,
    request: Request,
}

impl Flow for Merging {
    type Output = Merged;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the head has moved on from the one named,
    /// as each forge answers with `409`; [`Kind::Declined`] where the forge
    /// cannot merge the pull request as it stands, a draft, closed,
    /// conflicting or held by its branch's rules, as each answers with
    /// `405`, and GitLab too with `406`, each with what the forge said of
    /// why; [`Kind::Missing`] where there is no such pull request, or the
    /// token may not see it; and as the forge refuses otherwise.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.forge;
        let kind = match (forge, response.status) {
            (_, status::CONFLICT) => Some(Kind::Conflict),
            (_, status::METHOD_NOT_ALLOWED) | (Forge::GitLab, NOT_ACCEPTABLE) => {
                Some(Kind::Declined)
            }
            (_, status::NOT_FOUND) => Some(Kind::Missing),
            _ => None,
        };
        if let Some(kind) = kind {
            return Err(reasoned(kind, forge, &response));
        }
        let body = checked(forge, &response)?;
        let sha = match forge {
            Forge::GitHub => json::<HubMerged>(body)?.sha,
            Forge::GitLab => {
                let merged: LabMerged = json(body)?;
                merged.merge_commit_sha.or(merged.squash_commit_sha)
            }
            // Forgejo answers a merge with no body.
            Forge::Forgejo => None,
        };
        Ok(Step::Done(Merged { sha }))
    }
}

/// An error of `kind`, of the status `response` answered, with what the
/// forge said of it.
pub(crate) fn reasoned(kind: Kind, forge: Forge, response: &Response) -> Error {
    let said = refused(forge, response).said().cloned();
    Error::answered(kind, response.status, said)
}

/// How a pull request's branch is brought up to date with its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Update {
    /// The base merged into it: GitHub's and Forgejo's.
    Merge,
    /// It rebased onto the base: GitLab's and Forgejo's.
    Rebase,
}

impl Update {
    /// Every way, in this order.
    pub const ALL: [Self; 2] = [Self::Merge, Self::Rebase];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Rebase => "rebase",
        }
    }
}

/// What GitHub says of an update it refused where the branch conflicts
/// with its base, in lower case.
const CONFLICTING: &str = "conflict";

/// The flow that brings a pull request's branch up to date with its base,
/// and reads only whether the forge took it: GitHub and GitLab do it after
/// they answer, so a caller reads the pull request again to see it done.
///
/// Its request is not said to be repeatable: an update sent twice may
/// merge or rebase twice.
#[derive(Debug)]
pub struct Updating {
    forge: Forge,
    request: Request,
}

impl Flow for Updating {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where the branch conflicts with its base: GitHub's
    /// `422` that says so, and Forgejo's `409`; [`Kind::Missing`] where
    /// there is no such pull request, or the token may not see it; and as
    /// the forge refuses otherwise, GitHub's `422` too where the head has
    /// moved on from the one named.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.forge;
        let conflict = match (forge, response.status) {
            (Forge::Forgejo, status::CONFLICT) => true,
            (Forge::GitHub, status::UNPROCESSABLE) => refused(forge, &response)
                .said()
                .is_some_and(|said| said.as_str().to_ascii_lowercase().contains(CONFLICTING)),
            _ => false,
        };
        if conflict {
            return Err(reasoned(Kind::Conflict, forge, &response));
        }
        if response.status == status::NOT_FOUND {
            return Err(reasoned(Kind::Missing, forge, &response));
        }
        checked(forge, &response).map(|_| Step::Done(()))
    }
}

impl Repository {
    /// The flow that merges the pull request `number` as `merge` asks, on
    /// the condition that its head is the one `merge` names: GitHub's and
    /// Forgejo's merge by the method's name, and GitLab's, which merges by
    /// the method its project is set to, squashed where it is asked to
    /// squash. Where the merge names a title or a message, GitLab takes
    /// them as one message, parted by a blank line.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the forge has no merge by the method:
    /// [`MergeMethod::FastForward`] but on Forgejo, and
    /// [`MergeMethod::Rebase`] on GitLab, whose project's setting decides
    /// it; and [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER) or the head is not a full sha in
    /// lower case.
    pub fn merge(&self, number: u64, merge: &Merge) -> Result<Merging, Error> {
        let number = numbered(number)?;
        if !full_sha(&merge.head) {
            return Err(Error::new(Kind::BadName));
        }
        let forge = self.forge();
        let mut body = Map::new();
        let request = match forge {
            Forge::GitLab => {
                let squash = match merge.method {
                    MergeMethod::Merge => false,
                    MergeMethod::Squash => true,
                    MergeMethod::Rebase | MergeMethod::FastForward => {
                        return Err(Error::new(Kind::Unsupported));
                    }
                };
                body.insert("sha".to_owned(), json!(merge.head));
                body.insert("squash".to_owned(), json!(squash));
                if let Some(message) = merge.whole_message() {
                    let key = if squash {
                        "squash_commit_message"
                    } else {
                        "merge_commit_message"
                    };
                    body.insert(key.to_owned(), json!(message));
                }
                let tail = format!("/merge_requests/{number}/merge");
                self.send(Method::Put, &tail, &Value::Object(body))
            }
            Forge::GitHub | Forge::Forgejo => {
                let method = merge
                    .method
                    .named(forge)
                    .ok_or_else(|| Error::new(Kind::Unsupported))?;
                let (head, how, title, message, verb) = match forge {
                    Forge::GitHub => (
                        "sha",
                        "merge_method",
                        "commit_title",
                        "commit_message",
                        Method::Put,
                    ),
                    _ => (
                        "head_commit_id",
                        "Do",
                        "MergeTitleField",
                        "MergeMessageField",
                        Method::Post,
                    ),
                };
                body.insert(head.to_owned(), json!(merge.head));
                body.insert(how.to_owned(), json!(method));
                if let Some(said) = &merge.title {
                    body.insert(title.to_owned(), json!(said));
                }
                if let Some(said) = &merge.message {
                    body.insert(message.to_owned(), json!(said));
                }
                let tail = format!("/pulls/{number}/merge");
                self.send(verb, &tail, &Value::Object(body))
            }
        };
        Ok(Merging { forge, request })
    }

    /// The flow that brings the branch of the pull request `number` up to
    /// date with its base as `update` says, where its head is `head`, the
    /// full sha the caller saw: GitHub's update of the branch, which merges
    /// the base into it and is refused where the head has moved on;
    /// GitLab's rebase; and Forgejo's update, by merge or by rebase.
    /// GitLab and Forgejo name no head to hold it to, so `head` is held to
    /// alone on GitHub.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the forge has no update of the kind:
    /// [`Update::Rebase`] on GitHub and [`Update::Merge`] on GitLab; and
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER) or `head` is not a full sha in
    /// lower case.
    pub fn update_branch(
        &self,
        number: u64,
        update: Update,
        head: &str,
    ) -> Result<Updating, Error> {
        let number = numbered(number)?;
        if !full_sha(head) {
            return Err(Error::new(Kind::BadName));
        }
        let forge = self.forge();
        let request = match (forge, update) {
            (Forge::GitHub, Update::Merge) => self.send(
                Method::Put,
                &format!("/pulls/{number}/update-branch"),
                &json!({ "expected_head_sha": head }),
            ),
            (Forge::GitLab, Update::Rebase) => self.api().request(
                Method::Put,
                self.below(&format!("/merge_requests/{number}/rebase")),
            ),
            (Forge::Forgejo, _) => self.api().request(
                Method::Post,
                self.below(&format!("/pulls/{number}/update?style={}", update.name())),
            ),
            (Forge::GitHub, Update::Rebase) | (Forge::GitLab, Update::Merge) => {
                return Err(Error::new(Kind::Unsupported));
            }
        };
        Ok(Updating { forge, request })
    }
}

#[cfg(test)]
mod tests;
