//! A branch's merge queue: a pull request handed to it or taken out of it,
//! what waits in it listed, and whether a pull request waits in it.
//! GitHub's merge queue, which its GraphQL API alone takes, and GitLab's
//! merge trains. Forgejo has no queue.

#[cfg(feature = "pulls")]
mod asking;
mod entries;

#[cfg(feature = "pulls")]
pub use asking::Asking;
pub use entries::{QueueEntry, QueueState};

use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};

use crate::answer::{Counted, checked, declined, json, reasoned};
use crate::api::Forge;
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::graphql;
use crate::repository::{Repository, numbered};

/// The mutation handing a pull request to GitHub's merge queue, naming the
/// head GitHub must find on it.
const ENQUEUE: &str = "mutation($id: ID!, $head: GitObjectID!) { enqueuePullRequest(input: { pullRequestId: $id, expectedHeadOid: $head }) { mergeQueueEntry { id } } }";

/// The mutation taking a pull request out of GitHub's merge queue.
const DEQUEUE: &str =
    "mutation($id: ID!) { dequeuePullRequest(input: { id: $id }) { mergeQueueEntry { id } } }";

/// GitLab's cancel of a merge request's automatic merge, which takes it off
/// its merge train too: GitLab 19.5 and later answer it.
const CANCEL: &str = "cancel_auto_merge";

/// The cancel [`CANCEL`] replaced, which a GitLab before 19.5 answers, and
/// which says in its body whether it cancelled anything.
const OLDER_CANCEL: &str = "cancel_merge_when_pipeline_succeeds";

/// The statuses a GitLab answers a call it does not route with, by which
/// one older than [`CANCEL`] is told.
const UNROUTED: [u16; 2] = [404, 405];

/// What [`OLDER_CANCEL`] says where it cancelled the merge.
const CANCELLED: &str = "success";

/// Where a [`Queueing`] stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// GitHub's pull request is read for the id its GraphQL API names it
    /// by.
    Node,
    /// GitHub's mutation is sent.
    Mutation,
    /// GitLab's merge request is added to its train.
    Added,
    /// GitLab's automatic merge is cancelled.
    Cancel,
    /// GitLab's automatic merge is cancelled the older way.
    OlderCancel,
}

/// The flow that hands a pull request to its forge's merge queue, or takes
/// it out of it, and reads only whether the forge did.
#[derive(Debug)]
pub struct Queueing {
    repository: Repository,
    number: u64,
    head: Option<String>,
    node: Option<String>,
    first: Stage,
    stage: Stage,
}

/// A pull request, as GitHub names it to its GraphQL API.
#[derive(Deserialize)]
struct Node {
    node_id: String,
}

/// What GitHub's mutation answers: the entry of the queue it acted on.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mutated {
    enqueue_pull_request: Option<Entry>,
    dequeue_pull_request: Option<Entry>,
}

/// An entry of GitHub's merge queue, where the mutation names one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    merge_queue_entry: Option<IgnoredAny>,
}

/// What GitLab's older cancel answers: whether it cancelled, why not, or
/// the merge request it cancelled the merge of.
#[derive(Deserialize)]
struct Cancelled {
    status: Option<String>,
    message: Option<Value>,
    iid: Option<Counted>,
}

impl Queueing {
    fn new(repository: &Repository, number: u64, head: Option<String>) -> Self {
        let first = match (repository.forge(), &head) {
            (Forge::GitLab, Some(_)) => Stage::Added,
            (Forge::GitLab, None) => Stage::Cancel,
            (Forge::GitHub | Forge::Forgejo, _) => Stage::Node,
        };
        Self {
            repository: repository.clone(),
            number,
            head,
            node: None,
            first,
            stage: first,
        }
    }

    /// The same flow, of the pull request GitHub's GraphQL API names `id`,
    /// as [`PullRequest::node_id`](crate::PullRequest::node_id) reads it:
    /// GitHub's is sent its mutation at once, with no read of the pull
    /// request first. GitLab's is the same flow, as GitLab names a merge
    /// request by its number alone.
    #[must_use]
    pub fn with_node(mut self, id: &str) -> Self {
        if self.repository.forge() == Forge::GitHub {
            self.node = Some(id.to_owned());
            self.first = Stage::Mutation;
        }
        self
    }

    /// The request GitLab cancels the merge request's automatic merge
    /// with, by `call`.
    fn cancel(&self, call: &str) -> Request {
        let tail = format!("/merge_requests/{}/{call}", self.number);
        self.repository
            .api()
            .request(Method::Post, self.repository.below(&tail))
    }

    /// The mutation that hands the pull request GitHub names `id` to the
    /// queue, or takes it out.
    fn mutation(&self, id: &str) -> Request {
        let api = self.repository.api();
        match &self.head {
            Some(head) => graphql::request(api, ENQUEUE, &json!({ "id": id, "head": head })),
            None => graphql::request(api, DEQUEUE, &json!({ "id": id })),
        }
    }
}

impl Flow for Queueing {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = self.first;
        match self.stage {
            Stage::Added => {
                let tail = format!("/merge_trains/merge_requests/{}", self.number);
                let head = self.head.as_deref().unwrap_or_default();
                self.repository.send(
                    Method::Post,
                    &tail,
                    &json!({ "sha": head, "auto_merge": true }),
                )
            }
            Stage::Cancel => self.cancel(CANCEL),
            Stage::Mutation => self.mutation(self.node.as_deref().unwrap_or_default()),
            _ => self.repository.get(&format!("/pulls/{}", self.number)),
        }
    }

    /// # Errors
    ///
    /// [`Kind::Missing`] where the pull request is not there, or the token
    /// may not see it; [`Kind::Declined`] where GitHub's GraphQL API lists
    /// errors, or GitLab's older cancel says it cancelled nothing, each
    /// saying why; and as the forge refuses otherwise.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        let missing = || Err(reasoned(Kind::Missing, forge, &response));
        match self.stage {
            Stage::Cancel if UNROUTED.contains(&response.status) => {
                self.stage = Stage::OlderCancel;
                return Ok(Step::Send(self.cancel(OLDER_CANCEL)));
            }
            _ if response.status == status::NOT_FOUND => return missing(),
            _ => {}
        }
        match self.stage {
            Stage::Node => {
                let node: Node = json(checked(forge, &response)?)?;
                self.stage = Stage::Mutation;
                Ok(Step::Send(self.mutation(&node.node_id)))
            }
            Stage::Mutation => {
                let mutated = graphql::data::<Mutated>(forge, &response)?;
                let entry = mutated.and_then(|mutated| {
                    mutated
                        .enqueue_pull_request
                        .or(mutated.dequeue_pull_request)
                });
                match entry.and_then(|entry| entry.merge_queue_entry) {
                    Some(_) => Ok(Step::Done(())),
                    None => Err(Error::new(Kind::Malformed)),
                }
            }
            Stage::OlderCancel => {
                let cancelled: Cancelled = json(checked(forge, &response)?)?;
                match (cancelled.status.as_deref(), cancelled.iid) {
                    (Some(CANCELLED), _) | (None, Some(_)) => Ok(Step::Done(())),
                    (Some(_), _) => {
                        let said = match cancelled.message {
                            Some(Value::String(text)) => text,
                            Some(other) => other.to_string(),
                            None => String::new(),
                        };
                        Err(declined(response.status, &said))
                    }
                    (None, None) => Err(Error::new(Kind::Malformed)),
                }
            }
            Stage::Added | Stage::Cancel => checked(forge, &response).map(|_| Step::Done(())),
        }
    }
}

impl Repository {
    /// The flow that hands the pull request `number` to the merge queue of
    /// its base, on the condition that its head is `head`, a full sha: the
    /// forge refuses it where the branch has moved on. GitHub's merge
    /// queue takes it through GitHub's GraphQL API, the pull request read
    /// first for the id that API names it by; GitLab adds the merge
    /// request to its train once its pipeline passes, as GitHub's queue
    /// waits for its checks.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which has no merge queue, and
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER) or `head` is not a full sha in
    /// lower case.
    pub fn enqueue(&self, number: u64, head: &str) -> Result<Queueing, Error> {
        self.queued(number)?;
        if !full_sha(head) {
            return Err(Error::new(Kind::BadName));
        }
        Ok(Queueing::new(self, number, Some(head.to_owned())))
    }

    /// The flow that takes the pull request `number` out of its merge
    /// queue: through GitHub's GraphQL API, or by cancelling the merge
    /// request's automatic merge on GitLab, which takes it off its train,
    /// the way a GitLab before 19.5 does it where the newer is not routed.
    ///
    /// # Errors
    ///
    /// As [`enqueue`](Self::enqueue) says, but for the head.
    pub fn dequeue(&self, number: u64) -> Result<Queueing, Error> {
        self.queued(number)?;
        Ok(Queueing::new(self, number, None))
    }

    /// The number of a pull request handed to the queue, where the forge
    /// has one.
    fn queued(&self, number: u64) -> Result<u64, Error> {
        if self.forge() == Forge::Forgejo {
            return Err(Error::new(Kind::Unsupported));
        }
        numbered(number)
    }
}

#[cfg(test)]
mod tests;
