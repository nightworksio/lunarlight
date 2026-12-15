//! What waits in a branch's merge queue: GitHub's merge queue's entries,
//! which its GraphQL API alone lists, a page at a time by the cursor each
//! ends at, and the merge requests on GitLab's merge train, which its REST
//! API lists, a branch's train, every branch's, or the car of one merge
//! request. Forgejo has no queue.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_http::{Response, Stamped};
use serde::Deserialize;
use serde_json::json;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{at, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::graphql::{self, Connection};
use crate::list::{Graphed, List, Weighed};
use crate::repository::{Repository, numbered, segment};
use crate::single::Get;

/// Where an entry of a merge queue stands, read into one whichever forge
/// said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum QueueState {
    /// It waits its turn: GitHub's `QUEUED`, and GitLab's `idle`, and
    /// `stale`, whose pipeline is to run again.
    Queued,
    /// Its checks run on what it would merge as: GitHub's
    /// `AWAITING_CHECKS`, and GitLab's `fresh`.
    Checking,
    /// Its checks passed, and it waits for those ahead of it: GitHub's
    /// `MERGEABLE`.
    Mergeable,
    /// It cannot be merged, and leaves the queue: GitHub's `UNMERGEABLE`.
    Unmergeable,
    /// It is being merged: GitHub's `LOCKED`, and GitLab's `merging`.
    Merging,
    /// It was merged: GitLab's `merged` and `skip_merged`, of a train
    /// listed with those it merged.
    Merged,
    /// A state this does not read, kept as the forge said it.
    Other,
}

impl QueueState {
    /// Every state, in this order.
    pub const ALL: [Self; 7] = [
        Self::Queued,
        Self::Checking,
        Self::Mergeable,
        Self::Unmergeable,
        Self::Merging,
        Self::Merged,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Checking => "checking",
            Self::Mergeable => "mergeable",
            Self::Unmergeable => "unmergeable",
            Self::Merging => "merging",
            Self::Merged => "merged",
            Self::Other => "other",
        }
    }

    /// The state `forge` names `said`, as it writes it.
    fn said(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitHub, "QUEUED") | (Forge::GitLab, "idle" | "stale") => Self::Queued,
            (Forge::GitHub, "AWAITING_CHECKS") | (Forge::GitLab, "fresh") => Self::Checking,
            (Forge::GitHub, "MERGEABLE") => Self::Mergeable,
            (Forge::GitHub, "UNMERGEABLE") => Self::Unmergeable,
            (Forge::GitHub, "LOCKED") | (Forge::GitLab, "merging") => Self::Merging,
            (Forge::GitLab, "merged" | "skip_merged") => Self::Merged,
            _ => Self::Other,
        }
    }
}

/// A pull request waiting in a branch's merge queue, as its forge lists
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    number: u64,
    state: QueueState,
    said: String,
    position: Option<u64>,
    queued: Timestamp,
    estimate: Option<Duration>,
    by: Option<Account>,
    head: Option<String>,
    url: Option<String>,
    branch: Option<String>,
}

impl QueueEntry {
    /// The number of its pull request, or of GitLab's merge request.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Where it stands.
    #[must_use]
    pub const fn state(&self) -> QueueState {
        self.state
    }

    /// The forge's own word for where it stands: GitHub's state, such as
    /// `AWAITING_CHECKS`, or GitLab's status, such as `fresh`.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// Its place in the queue, the first at `1`, where the forge numbers
    /// it: GitHub does, and GitLab lists its train in order, its first
    /// ahead, with no number.
    #[must_use]
    pub const fn position(&self) -> Option<u64> {
        self.position
    }

    /// When it was handed to the queue.
    #[must_use]
    pub const fn queued(&self) -> Timestamp {
        self.queued
    }

    /// How long GitHub reckons until it is merged, in whole seconds, where
    /// it says.
    #[must_use]
    pub const fn estimate(&self) -> Option<Duration> {
        self.estimate
    }

    /// Who handed it to the queue, where the forge says.
    #[must_use]
    pub const fn by(&self) -> Option<&Account> {
        self.by.as_ref()
    }

    /// The sha of the head of the pull request it holds, on GitHub.
    #[must_use]
    pub fn head(&self) -> Option<&str> {
        self.head.as_deref()
    }

    /// The web page of its pull request, where the forge names it.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The branch whose queue it is in, where the forge names it: GitLab
    /// does, as it lists every branch's train at once.
    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }
}

/// The query of one page of the entries of a GitHub branch's merge queue,
/// its first ahead, each who handed it there named with the kind of its
/// account as `type`, as GitHub's REST API writes one, and how many wait in
/// all.
pub(crate) const QUERY: &str = "query($owner: String!, $name: String!, $branch: String!, \
$first: Int!, $after: String) { repository(owner: $owner, name: $name) { \
mergeQueue(branch: $branch) { entries(first: $first, after: $after) { nodes { position state \
enqueuedAt estimatedTimeToMerge enqueuer { login type: __typename } headCommit { oid } \
pullRequest { number url } } pageInfo { hasNextPage endCursor } totalCount } } } }";

/// The data of one page.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    repository: Option<Queued>,
}

/// The repository a page is of.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    merge_queue: Option<Queue>,
}

/// A branch's merge queue.
#[derive(Deserialize)]
struct Queue {
    entries: Option<Connection<HubEntry>>,
}

/// A commit, as GitHub names one by its object id.
#[derive(Deserialize)]
struct Oid {
    oid: String,
}

/// A pull request, as an entry of GitHub's merge queue names it.
#[derive(Deserialize)]
struct HubPull {
    #[serde(deserialize_with = "number")]
    number: u64,
    url: Option<String>,
}

/// An entry of GitHub's merge queue, as its GraphQL API describes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HubEntry {
    #[serde(deserialize_with = "number")]
    position: u64,
    state: String,
    enqueued_at: String,
    estimated_time_to_merge: Option<Seconds>,
    enqueuer: Option<HubUser>,
    head_commit: Option<Oid>,
    pull_request: Option<HubPull>,
}

/// A count of seconds GitHub wrote, read as a number is.
#[derive(Deserialize)]
struct Seconds(#[serde(deserialize_with = "number")] u64);

/// A merge request, as GitLab's merge train names it.
#[derive(Deserialize)]
struct LabRequest {
    #[serde(deserialize_with = "number")]
    iid: u64,
    web_url: Option<String>,
}

/// A merge request on GitLab's merge train, as its REST API lists one.
#[derive(Deserialize)]
struct LabCar {
    merge_request: LabRequest,
    user: Option<LabUser>,
    status: String,
    created_at: String,
    target_branch: Option<String>,
}

impl HubEntry {
    /// The entry, weighed by its pull request's number; none where GitHub
    /// names no pull request the token may see, which is weighed and
    /// passed over.
    fn read(self) -> Result<Weighed<QueueEntry>, Error> {
        let queued = at(&self.enqueued_at)?;
        let Some(pull) = self.pull_request else {
            return Ok((Stamped::new(self.position.to_string(), None), None));
        };
        let entry = QueueEntry {
            number: pull.number,
            state: QueueState::said(Forge::GitHub, &self.state),
            said: self.state,
            position: Some(self.position),
            queued,
            estimate: self
                .estimated_time_to_merge
                .map(|seconds| Duration::from_secs(seconds.0)),
            by: self.enqueuer.map(Account::from),
            head: self.head_commit.map(|commit| commit.oid),
            url: pull.url,
            branch: None,
        };
        Ok((Stamped::new(entry.number.to_string(), None), Some(entry)))
    }
}

impl LabCar {
    fn read(self) -> Result<QueueEntry, Error> {
        Ok(QueueEntry {
            number: self.merge_request.iid,
            state: QueueState::said(Forge::GitLab, &self.status),
            said: self.status,
            position: None,
            queued: at(&self.created_at)?,
            estimate: None,
            by: self.user.map(Account::from),
            head: None,
            url: self.merge_request.web_url,
            branch: self.target_branch,
        })
    }
}

/// One page of a GitHub branch's merge queue, and the cursor the next
/// begins after: nothing where GitHub has no such repository, or shows
/// none to the token, which it answers with an error that says so, or the
/// branch has no queue.
///
/// # Errors
///
/// Where GitHub refuses the page, answers one that is too long or not a
/// page of entries, or lists other errors, which [`Kind::Declined`] says,
/// or [`Kind::RateLimited`] where they are the rate limit's; and
/// [`Kind::Malformed`] where it says there is a next page but names no
/// cursor for it.
fn page(forge: Forge, response: &Response) -> Result<Option<Graphed<QueueEntry>>, Error> {
    graphql::found::<Data>(forge, response)?
        .and_then(|data| data.repository)
        .and_then(|repository| repository.merge_queue)
        .and_then(|queue| queue.entries)
        .map(|entries| entries.graphed(HubEntry::read))
        .transpose()
}

/// The merge requests one page of GitLab's train lists, and how many.
fn train(_forge: Forge, body: &[u8]) -> Result<(Vec<QueueEntry>, usize), Error> {
    let read = json::<Vec<LabCar>>(body)?
        .into_iter()
        .map(LabCar::read)
        .collect::<Result<Vec<_>, _>>()?;
    let count = read.len();
    Ok((read, count))
}

/// The car of one merge request on GitLab's train.
fn car(_forge: Forge, body: &[u8]) -> Result<Option<QueueEntry>, Error> {
    json::<LabCar>(body)?.read().map(Some)
}

impl Repository {
    /// The flow that lists the merge requests on every one of GitLab's
    /// merge trains of the project, those still on them, the first to have
    /// joined ahead: each names its branch, and none its place, which is
    /// among those of its branch alone.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub, whose merge queue is listed a
    /// branch at a time by [`queue`](Self::queue), and on Forgejo, which
    /// has none.
    pub fn merge_trains(&self) -> Result<List<QueueEntry>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(self.forge());
        let tail = format!("/merge_trains?scope=active&sort=asc&per_page={size}");
        Ok(List::new(self, &tail, train))
    }

    /// The flow that reads the car of the merge request `number` on its
    /// GitLab merge train: nothing where it is on none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] but on GitLab, and [`Kind::BadName`] where
    /// `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn car(&self, number: u64) -> Result<Get<QueueEntry>, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let number = numbered(number)?;
        let tail = format!("/merge_trains/merge_requests/{number}");
        Ok(Get::new(self.forge(), self.get(&tail), car))
    }

    /// The flow that lists what waits in the merge queue of `branch`, its
    /// first ahead: GitHub's merge queue's entries, each page asked of its
    /// GraphQL API, and nothing where the branch has no queue; and the
    /// merge requests on GitLab's merge train of the branch, those still
    /// on it. Its [`total`](crate::Listed::total) is how many wait: the
    /// `totalCount` GitHub's queue answers, and GitLab's count of the
    /// train.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which has no merge queue, and
    /// [`Kind::BadName`] where `branch` is empty, `.` or `..`, or longer
    /// than [`MOST_NAME`](crate::MOST_NAME).
    pub fn queue(&self, branch: &str) -> Result<List<QueueEntry>, Error> {
        if self.forge() == Forge::Forgejo {
            return Err(Error::new(Kind::Unsupported));
        }
        let named = segment(branch)?;
        let api = self.api();
        let size = api.read_within().page_on(self.forge());
        match self.forge() {
            Forge::GitHub => {
                let (owner, name) = self.path().split_once('/').unwrap_or_default();
                let variables = json!({
                    "owner": owner,
                    "name": name,
                    "branch": branch,
                    "first": size,
                    "after": null,
                });
                Ok(List::graphed(api, QUERY, variables, page))
            }
            Forge::GitLab | Forge::Forgejo => {
                let tail = format!("/merge_trains/{named}?scope=active&sort=asc&per_page={size}");
                Ok(List::new(self, &tail, train))
            }
        }
    }
}

#[cfg(test)]
mod tests;
