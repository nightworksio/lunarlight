//! A commit's statuses, every one the forge keeps, each set from outside
//! or, on GitLab, by a job of a pipeline.

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{at_any, json, number};
use crate::api::Forge;
use crate::check::{CheckState, status_state};
use crate::error::Error;
use crate::list::{List, Weighed};
use crate::poll::{Pollable, sealed};
use crate::repository::{Repository, segment};

/// One status of a commit: GitHub's and Forgejo's, by its context, or
/// GitLab's, by its name, a pipeline's job or one set from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitStatus {
    id: u64,
    context: String,
    state: CheckState,
    said: String,
    description: Option<String>,
    url: Option<String>,
    sha: Option<String>,
    creator: Option<Account>,
    allowed_to_fail: bool,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl CommitStatus {
    /// Its id on the forge.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// What it is of: GitHub's and Forgejo's context, GitLab's name. A
    /// branch requires a check by this name.
    #[must_use]
    pub fn context(&self) -> &str {
        &self.context
    }

    /// Where it stands, as a status checked is read.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// What it says of itself, where it says anything.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Where its details are, its `target_url`, where it names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The commit it is of, where the forge names it in each status, as
    /// GitLab does.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.sha.as_deref()
    }

    /// Who set it, where the forge says: GitHub's and Forgejo's `creator`,
    /// GitLab's `author`.
    #[must_use]
    pub const fn creator(&self) -> Option<&Account> {
        self.creator.as_ref()
    }

    /// Whether it may fail without standing in the way, as a GitLab job
    /// that allows failure may; no other forge has such a status.
    #[must_use]
    pub const fn allowed_to_fail(&self) -> bool {
        self.allowed_to_fail
    }

    /// When it was set, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, where the forge says: GitHub's and Forgejo's
    /// `updated_at`, which a status set never changes from when it was
    /// set; GitLab's job's `finished_at`, or else its `started_at`.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// A status, as GitHub describes it, and Forgejo but for the name of its
/// state.
#[derive(Deserialize)]
struct HubStatus {
    #[serde(deserialize_with = "number")]
    id: u64,
    context: String,
    #[serde(alias = "status")]
    state: String,
    description: Option<String>,
    target_url: Option<String>,
    creator: Option<HubUser>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubStatus {
    fn read(self, forge: Forge) -> Result<CommitStatus, Error> {
        Ok(CommitStatus {
            id: self.id,
            state: status_state(forge, &self.state, false),
            said: self.state,
            context: self.context,
            description: self.description,
            url: self.target_url,
            sha: None,
            creator: self.creator.map(Account::from),
            allowed_to_fail: false,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// A status, as GitLab describes it.
#[derive(Deserialize)]
struct LabStatus {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    status: String,
    sha: Option<String>,
    description: Option<String>,
    target_url: Option<String>,
    #[serde(default)]
    allow_failure: bool,
    author: Option<LabUser>,
    created_at: Option<String>,
    started_at: Option<String>,
    finished_at: Option<String>,
}

impl LabStatus {
    fn read(self) -> Result<CommitStatus, Error> {
        let started = at_any(self.started_at.as_deref())?;
        let finished = at_any(self.finished_at.as_deref())?;
        Ok(CommitStatus {
            id: self.id,
            state: status_state(Forge::GitLab, &self.status, self.allow_failure),
            said: self.status,
            context: self.name,
            description: self.description,
            url: self.target_url,
            sha: self.sha,
            creator: self.author.map(Account::from),
            allowed_to_fail: self.allow_failure,
            created: at_any(self.created_at.as_deref())?,
            updated: finished.or(started),
        })
    }
}

/// The statuses one page of `forge`'s lists, each weighed as a poll does:
/// by its id and when it last changed, or else when it was set.
fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<CommitStatus>>, Error> {
    let statuses: Vec<CommitStatus> = match forge {
        Forge::GitLab => json::<Vec<LabStatus>>(body)?
            .into_iter()
            .map(LabStatus::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubStatus>>(body)?
            .into_iter()
            .map(|status| status.read(forge))
            .collect::<Result<_, _>>()?,
    };
    let weighed = |status: CommitStatus| {
        let at = status.updated.or(status.created);
        (Stamped::new(status.id.to_string(), at), Some(status))
    };
    Ok(statuses.into_iter().map(weighed).collect())
}

/// The status `forge` answered one set on a commit with, as it lists one.
#[cfg(feature = "ci")]
pub(crate) fn set(forge: Forge, body: &[u8]) -> Result<CommitStatus, Error> {
    match forge {
        Forge::GitLab => json::<LabStatus>(body)?.read(),
        Forge::GitHub | Forge::Forgejo => json::<HubStatus>(body)?.read(forge),
    }
}

impl sealed::Sealed for CommitStatus {
    /// On Forgejo, asked by when each last changed, newest first.
    fn by_change(list: List<Self>) -> List<Self> {
        if list.forge() == Forge::Forgejo {
            list.asking("sort", "recentupdate")
        } else {
            list
        }
    }

    /// On GitLab, whose job's status changes as it runs, and which lists
    /// a commit's statuses by when each was made.
    fn by_made(forge: Forge) -> bool {
        forge == Forge::GitLab
    }
}

/// A status is weighed by its id and when it last changed. GitHub lists a
/// commit's statuses newest first, each set once and never changed, and
/// Forgejo is asked for them by when each last changed, so a poll stops at
/// one the poll before had read; GitLab's are read whole at every poll.
impl Pollable for CommitStatus {}

impl Repository {
    /// The flow that lists every status of the commit `reference` names,
    /// each the forge keeps, not only the latest of each context, as
    /// [`checks`](Self::checks) reads them: on GitHub and Forgejo a sha, a
    /// branch or a tag, on GitLab a sha.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `reference` is empty,
    /// `.` or `..`, or longer than [`MOST_NAME`](crate::MOST_NAME).
    pub fn statuses(&self, reference: &str) -> Result<List<CommitStatus>, Error> {
        let reference = segment(reference)?;
        let size = self.api().read_within().page_on(self.forge());
        let tail = match self.forge() {
            Forge::GitHub => format!("/commits/{reference}/statuses?per_page={size}"),
            Forge::GitLab => {
                format!("/repository/commits/{reference}/statuses?all=true&per_page={size}")
            }
            Forge::Forgejo => format!("/commits/{reference}/statuses?limit={size}"),
        };
        Ok(List::stamped(self, &tail, page))
    }
}
