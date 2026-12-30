//! A repository's deployments, and the states each reached: GitHub's
//! deployments with their statuses, and GitLab's. Forgejo has none.

use jiff::Timestamp;
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
#[cfg(feature = "events")]
use crate::answer::hook_at_any;
use crate::answer::{at_any, filled, json, number};
use crate::api::Forge;
#[cfg(feature = "events")]
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::list::List;
use crate::repository::{Repository, numbered, queried};

/// The environment GitHub takes as production where a deployment says
/// nothing of it, as its API's `production_environment` does.
const PRODUCTION: &str = "production";

/// Where a deployment stands, as every forge's states are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DeploymentState {
    /// Waiting for its turn: GitHub's `queued`, GitLab's `created`.
    Queued,
    /// Made, and not yet started: GitHub's `pending`.
    Pending,
    /// Waiting for a person to let it go on: GitHub's `waiting`, GitLab's
    /// `blocked`.
    Waiting,
    /// Running: GitHub's `in_progress`, GitLab's `running`.
    InProgress,
    /// Done, and it succeeded.
    Success,
    /// Done, and it failed: GitHub's `failure`, GitLab's `failed`.
    Failure,
    /// It could not run, on GitHub.
    Error,
    /// Replaced by a later deployment to its environment, on GitHub.
    Inactive,
    /// Cancelled, on GitLab.
    Cancelled,
    /// Skipped, on GitLab.
    Skipped,
    /// A state not read here, which the forge's own word names.
    Other,
}

impl DeploymentState {
    /// Every state, in this order.
    pub const ALL: [Self; 11] = [
        Self::Queued,
        Self::Pending,
        Self::Waiting,
        Self::InProgress,
        Self::Success,
        Self::Failure,
        Self::Error,
        Self::Inactive,
        Self::Cancelled,
        Self::Skipped,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Pending => "pending",
            Self::Waiting => "waiting",
            Self::InProgress => "in_progress",
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Error => "error",
            Self::Inactive => "inactive",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
            Self::Other => "other",
        }
    }

    /// The state `forge` names `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitHub, "queued") | (Forge::GitLab, "created") => Self::Queued,
            (Forge::GitHub, "pending") => Self::Pending,
            (Forge::GitHub, "waiting") | (Forge::GitLab, "blocked") => Self::Waiting,
            (Forge::GitHub, "in_progress") | (Forge::GitLab, "running") => Self::InProgress,
            (_, "success") => Self::Success,
            (Forge::GitHub, "failure") | (Forge::GitLab, "failed") => Self::Failure,
            (Forge::GitHub, "error") => Self::Error,
            (Forge::GitHub, "inactive") => Self::Inactive,
            (Forge::GitLab, "canceled") => Self::Cancelled,
            (Forge::GitLab, "skipped") => Self::Skipped,
            _ => Self::Other,
        }
    }
}

/// A deployment, as GitHub and GitLab describe it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deployment {
    id: u64,
    environment: String,
    production: bool,
    tier: Option<String>,
    reference: Option<String>,
    sha: Option<String>,
    short_sha: Option<String>,
    commit_title: Option<String>,
    task: Option<String>,
    description: Option<String>,
    creator: Option<Account>,
    state: Option<(DeploymentState, String)>,
    environment_url: Option<String>,
    log_url: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl Deployment {
    /// Its id, which its statuses are asked by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The name of the environment it went to.
    #[must_use]
    pub fn environment(&self) -> &str {
        &self.environment
    }

    /// Whether it went to production: GitHub's `production_environment`,
    /// which GitHub takes as an environment named `production` where it is
    /// not set, and GitLab's environment of the `production` tier.
    #[must_use]
    pub const fn production(&self) -> bool {
        self.production
    }

    /// The tier of the environment, in GitLab's own word: `production`,
    /// `staging`, `testing`, `development` or `other`. GitHub has none.
    #[must_use]
    pub fn tier(&self) -> Option<&str> {
        self.tier.as_deref()
    }

    /// The branch, the tag or the sha it deployed, as it was asked for.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// The sha of the commit it deployed.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.sha.as_deref()
    }

    /// The start of that commit's sha, as GitLab's hook names it: what there
    /// is of the commit where the hook names no page of it, and
    /// [`sha`](Self::sha) says nothing. It is to be shown, and is no name of
    /// one commit to ask a forge for.
    #[must_use]
    pub fn short_sha(&self) -> Option<&str> {
        self.short_sha.as_deref()
    }

    /// The first line of that commit's message, as GitLab's hook names it.
    #[must_use]
    pub fn commit_title(&self) -> Option<&str> {
        self.commit_title.as_deref()
    }

    /// What it was asked to do, on GitHub, such as `deploy`.
    #[must_use]
    pub fn task(&self) -> Option<&str> {
        self.task.as_deref()
    }

    /// What it says of itself, on GitHub.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Who made it, where the forge names them.
    #[must_use]
    pub const fn creator(&self) -> Option<&Account> {
        self.creator.as_ref()
    }

    /// Where it stands, on GitLab, which keeps one status on it; GitHub
    /// keeps its states as statuses of their own, which
    /// [`deployment_statuses`](Repository::deployment_statuses) lists.
    #[must_use]
    pub fn state(&self) -> Option<DeploymentState> {
        self.state.as_ref().map(|(state, _)| *state)
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.state.as_ref().map(|(_, said)| said.as_str())
    }

    /// Where the environment it went to is reached, on GitLab.
    #[must_use]
    pub fn environment_url(&self) -> Option<&str> {
        self.environment_url.as_deref()
    }

    /// The page of the job that ran it, on GitLab.
    #[must_use]
    pub fn log_url(&self) -> Option<&str> {
        self.log_url.as_deref()
    }

    /// When it was made.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// One state a GitHub deployment reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploymentStatus {
    id: u64,
    state: DeploymentState,
    said: String,
    description: Option<String>,
    environment_url: Option<String>,
    log_url: Option<String>,
    creator: Option<Account>,
    created: Option<Timestamp>,
}

impl DeploymentStatus {
    /// Its id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The state it says the deployment reached.
    #[must_use]
    pub const fn state(&self) -> DeploymentState {
        self.state
    }

    /// GitHub's own word for the state, which [`state`](Self::state) reads.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// What it says of the deployment, where it says anything.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Where the environment is reached, where it names it.
    #[must_use]
    pub fn environment_url(&self) -> Option<&str> {
        self.environment_url.as_deref()
    }

    /// Where the deployment's output is, its `log_url`, or else its
    /// `target_url`, which GitHub names the same page by in older statuses.
    #[must_use]
    pub fn log_url(&self) -> Option<&str> {
        self.log_url.as_deref()
    }

    /// Who set it, where GitHub names them.
    #[must_use]
    pub const fn creator(&self) -> Option<&Account> {
        self.creator.as_ref()
    }

    /// When it was set.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// A deployment, as GitHub describes it.
#[derive(Deserialize)]
pub(crate) struct HubDeployment {
    #[serde(deserialize_with = "number")]
    id: u64,
    environment: String,
    production_environment: Option<bool>,
    #[serde(rename = "ref", default, deserialize_with = "filled")]
    reference: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    sha: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    task: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    creator: Option<HubUser>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubDeployment {
    pub(crate) fn read(self) -> Result<Deployment, Error> {
        let production = self
            .production_environment
            .unwrap_or(self.environment == PRODUCTION);
        Ok(Deployment {
            id: self.id,
            environment: self.environment,
            production,
            tier: None,
            reference: self.reference,
            sha: self.sha,
            short_sha: None,
            commit_title: None,
            task: self.task,
            description: self.description,
            creator: self.creator.map(Account::from),
            state: None,
            environment_url: None,
            log_url: None,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// An environment, as GitLab names one in a deployment.
#[derive(Deserialize)]
struct LabEnvironment {
    name: String,
    #[serde(default, deserialize_with = "filled")]
    tier: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    external_url: Option<String>,
}

/// The job that ran a GitLab deployment.
#[derive(Deserialize)]
struct LabDeployable {
    #[serde(default, deserialize_with = "filled")]
    web_url: Option<String>,
}

/// A deployment, as GitLab describes it.
#[derive(Deserialize)]
struct LabDeployment {
    #[serde(deserialize_with = "number")]
    id: u64,
    status: String,
    #[serde(rename = "ref", default, deserialize_with = "filled")]
    reference: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    sha: Option<String>,
    user: Option<LabUser>,
    environment: LabEnvironment,
    deployable: Option<LabDeployable>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl LabDeployment {
    fn read(self) -> Result<Deployment, Error> {
        let environment = self.environment;
        Ok(Deployment {
            id: self.id,
            production: environment.tier.as_deref() == Some(PRODUCTION),
            tier: environment.tier,
            environment: environment.name,
            reference: self.reference,
            sha: self.sha,
            short_sha: None,
            commit_title: None,
            task: None,
            description: None,
            creator: self.user.map(Account::from),
            state: Some((
                DeploymentState::named(Forge::GitLab, &self.status),
                self.status,
            )),
            environment_url: environment.external_url,
            log_url: self.deployable.and_then(|deployable| deployable.web_url),
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// A deployment's status, as GitHub describes it.
#[derive(Deserialize)]
pub(crate) struct HubStatus {
    #[serde(deserialize_with = "number")]
    id: u64,
    state: String,
    #[serde(default, deserialize_with = "filled")]
    description: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    environment_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    log_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    target_url: Option<String>,
    creator: Option<HubUser>,
    created_at: Option<String>,
}

impl HubStatus {
    pub(crate) fn read(self) -> Result<DeploymentStatus, Error> {
        Ok(DeploymentStatus {
            id: self.id,
            state: DeploymentState::named(Forge::GitHub, &self.state),
            said: self.state,
            description: self.description,
            environment_url: self.environment_url,
            log_url: self.log_url.or(self.target_url),
            creator: self.creator.map(Account::from),
            created: at_any(self.created_at.as_deref())?,
        })
    }
}

/// A deployment, as GitLab's hook describes one: the hook itself.
#[cfg(feature = "events")]
#[derive(Deserialize)]
pub(crate) struct LabHooked {
    #[serde(deserialize_with = "number")]
    deployment_id: u64,
    status: String,
    status_changed_at: Option<String>,
    environment: String,
    #[serde(default, deserialize_with = "filled")]
    environment_tier: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    environment_external_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    deployable_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    commit_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    short_sha: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    commit_title: Option<String>,
    #[serde(rename = "ref", default, deserialize_with = "filled")]
    reference: Option<String>,
    user: Option<LabUser>,
}

#[cfg(feature = "events")]
impl LabHooked {
    /// The deployment it describes. The hook names the commit by a sha cut
    /// short and by its page, whose URL ends with the whole of it.
    pub(crate) fn read(self) -> Result<Deployment, Error> {
        let sha = self
            .commit_url
            .as_deref()
            .and_then(|url| url.rsplit('/').next())
            .filter(|sha| full_sha(sha))
            .map(str::to_owned);
        Ok(Deployment {
            id: self.deployment_id,
            production: self.environment_tier.as_deref() == Some(PRODUCTION),
            tier: self.environment_tier,
            environment: self.environment,
            reference: self.reference,
            sha,
            short_sha: self.short_sha,
            commit_title: self.commit_title,
            task: None,
            description: None,
            creator: self.user.map(Account::from),
            state: Some((
                DeploymentState::named(Forge::GitLab, &self.status),
                self.status,
            )),
            environment_url: self.environment_external_url,
            log_url: self.deployable_url,
            created: None,
            updated: hook_at_any(self.status_changed_at.as_deref())?,
        })
    }
}

/// The deployments one page of `forge`'s lists, and how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Deployment>, usize), Error> {
    let read: Vec<Deployment> = match forge {
        Forge::GitLab => json::<Vec<LabDeployment>>(body)?
            .into_iter()
            .map(LabDeployment::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubDeployment>>(body)?
            .into_iter()
            .map(HubDeployment::read)
            .collect::<Result<_, _>>()?,
    };
    let listed = read.len();
    Ok((read, listed))
}

/// The statuses one page of GitHub's lists, and how many.
fn statuses(_: Forge, body: &[u8]) -> Result<(Vec<DeploymentStatus>, usize), Error> {
    let read: Vec<DeploymentStatus> = json::<Vec<HubStatus>>(body)?
        .into_iter()
        .map(HubStatus::read)
        .collect::<Result<_, _>>()?;
    let listed = read.len();
    Ok((read, listed))
}

impl Repository {
    /// The flow that lists its deployments, the newest first, to the
    /// environment `environment` alone where it names one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which has no deployments, and
    /// [`Kind::BadName`] where `environment` is empty or longer than is
    /// read.
    pub fn deployments(&self, environment: Option<&str>) -> Result<List<Deployment>, Error> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let mut tail = match forge {
            Forge::GitHub => format!("/deployments?per_page={size}"),
            Forge::GitLab => format!("/deployments?order_by=id&sort=desc&per_page={size}"),
            Forge::Forgejo => return Err(Error::new(Kind::Unsupported)),
        };
        if let Some(environment) = environment {
            tail = format!("{tail}&environment={}", queried(environment)?);
        }
        Ok(List::new(self, &tail, page))
    }

    /// The flow that lists the statuses of the GitHub deployment `id`, the
    /// newest first: the states it reached.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab, whose deployment holds its one
    /// state itself, and on Forgejo, which has no deployments; and
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn deployment_statuses(&self, id: u64) -> Result<List<DeploymentStatus>, Error> {
        let id = numbered(id)?;
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(Forge::GitHub);
        let tail = format!("/deployments/{id}/statuses?per_page={size}");
        Ok(List::new(self, &tail, statuses))
    }
}

#[cfg(test)]
mod tests;
