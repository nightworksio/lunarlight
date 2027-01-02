//! A repository's CI runs: GitHub's workflow runs, GitLab's pipelines and
//! Forgejo's runs and tasks, listed, read one at a time and polled; the
//! jobs of a run; GitHub's check suites; and every forge's commit
//! statuses.
//!
//! Each is read into one [`CheckState`], as a check is: GitHub's by its
//! status and its conclusion, GitLab's and Forgejo's by their status, the
//! forge's own word kept beside it.

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{Counted, at_any, json, number};
use crate::api::Forge;
use crate::check::{CheckState, ran_state, run_state};
use crate::error::{Error, Kind};
use crate::list::{List, Weighed};
use crate::poll::{Pollable, sealed};
use crate::repository::{Repository, numbered, queried};
use crate::single::Get;

mod jobs;
mod statuses;
mod suites;

pub use jobs::{Job, JobQuery};
pub use statuses::CommitStatus;
#[cfg(feature = "ci")]
pub(crate) use statuses::set as status_set;
pub use suites::CheckSuite;
#[cfg(feature = "events")]
pub(crate) use suites::HubSuite;

/// Which runs a listing asks for: each it names, as the forge names it,
/// where it names one, and every run where it names none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunQuery {
    status: Option<String>,
    scope: Option<String>,
    event: Option<String>,
    branch: Option<String>,
    head_sha: Option<String>,
    changed_first: bool,
}

impl RunQuery {
    /// Every run.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Only runs whose status or conclusion the forge names `status`:
    /// GitHub's `status`, which takes either; GitLab's pipeline `status`;
    /// Forgejo's run `status`.
    #[must_use]
    pub fn status(mut self, status: &str) -> Self {
        self.status = Some(status.to_owned());
        self
    }

    /// Only GitLab's pipelines of the scope GitLab names `scope`, one of
    /// `running`, `pending`, `finished`, `branches` and `tags`: `finished` is
    /// every one that is done, however it ended, which no one `status` is, so
    /// a poll for what came of them reads fewer. GitHub and Forgejo have no
    /// scopes.
    #[must_use]
    pub fn scope(mut self, scope: &str) -> Self {
        self.scope = Some(scope.to_owned());
        self
    }

    /// Only runs started by `event`, as the forge names it: GitHub's and
    /// Forgejo's `push` or `pull_request`, GitLab's pipeline `source`,
    /// such as `merge_request_event`.
    #[must_use]
    pub fn event(mut self, event: &str) -> Self {
        self.event = Some(event.to_owned());
        self
    }

    /// Only runs on the branch `branch`: GitLab's pipelines of the ref of
    /// that name, which may be a tag's.
    #[must_use]
    pub fn branch(mut self, branch: &str) -> Self {
        self.branch = Some(branch.to_owned());
        self
    }

    /// Only runs on the commit `sha`.
    #[must_use]
    pub fn head_sha(mut self, sha: &str) -> Self {
        self.head_sha = Some(sha.to_owned());
        self
    }

    /// The runs by when each last changed, the latest first, on GitLab, in
    /// place of the newest made first: for a poll, which so finds a pipeline
    /// that ended or was retried since however many were made after it. The
    /// first of them is no branch's latest run, as an old pipeline retried
    /// comes before a newer one. GitHub and Forgejo have no such order.
    #[must_use]
    pub const fn last_changed_first(mut self) -> Self {
        self.changed_first = true;
        self
    }
}

/// A CI run: a GitHub workflow run, a GitLab pipeline, a Forgejo run, or a
/// Forgejo task, which is one job of a run run once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    id: u64,
    number: Option<u64>,
    attempt: Option<u64>,
    workflow: Option<String>,
    title: Option<String>,
    event: Option<String>,
    reference: Option<String>,
    sha: Option<String>,
    state: CheckState,
    said: String,
    actor: Option<Account>,
    url: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
    stopped: Option<Timestamp>,
}

impl Run {
    /// Its id on the forge, which a run started again keeps on GitHub.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its number in the repository, where the forge counts them: GitHub's
    /// `run_number`, GitLab's `iid`, Forgejo's `index_in_repo` and a task's
    /// `run_number`.
    #[must_use]
    pub const fn number(&self) -> Option<u64> {
        self.number
    }

    /// Which attempt it is, on GitHub, which runs one again under the same
    /// id.
    #[must_use]
    pub const fn attempt(&self) -> Option<u64> {
        self.attempt
    }

    /// The workflow it ran, where the forge names it: GitHub's name of it,
    /// a GitLab pipeline's name, Forgejo's file of it.
    #[must_use]
    pub fn workflow(&self) -> Option<&str> {
        self.workflow.as_deref()
    }

    /// Its title, where the forge gives one: GitHub's `display_title`,
    /// Forgejo's `title` and a task's `display_title`.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// What started it, as the forge names that: `push`, `pull_request`,
    /// GitLab's `merge_request_event`.
    #[must_use]
    pub fn event(&self) -> Option<&str> {
        self.event.as_deref()
    }

    /// The branch or tag it ran on, by its name.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// The commit it ran on.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.sha.as_deref()
    }

    /// Where it stands: pending until it is done, then passed or failed.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads, and how it ended once it is not
    /// pending: GitHub's conclusion, or its status before it has one; a
    /// pipeline's or a Forgejo run's status.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// Who started it, where the forge says: GitHub's `actor`, Forgejo's
    /// `trigger_user`, and the `user` of a GitLab pipeline read one at a
    /// time, which its listing does not name.
    #[must_use]
    pub const fn actor(&self) -> Option<&Account> {
        self.actor.as_ref()
    }

    /// Its web page, where the forge names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// When it was made, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, where the forge says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// When it stopped, once it is not pending, where the forge says: a
    /// GitLab pipeline's `finished_at`, a Forgejo run's `stopped`. GitHub
    /// names no such time; Forgejo writes one of a run that has not stopped
    /// too, which is not read.
    #[must_use]
    pub const fn stopped(&self) -> Option<Timestamp> {
        self.stopped
    }
}

/// A workflow run, as GitHub describes it.
#[derive(Deserialize)]
struct HubRun {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: Option<String>,
    run_number: Option<Counted>,
    run_attempt: Option<Counted>,
    event: Option<String>,
    status: String,
    conclusion: Option<String>,
    head_branch: Option<String>,
    head_sha: Option<String>,
    html_url: Option<String>,
    display_title: Option<String>,
    actor: Option<HubUser>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubRun {
    fn read(self) -> Result<Run, Error> {
        Ok(Run {
            id: self.id,
            number: self.run_number.map(|number| number.0),
            attempt: self.run_attempt.map(|attempt| attempt.0),
            workflow: self.name,
            title: self.display_title,
            event: self.event,
            reference: self.head_branch,
            sha: self.head_sha,
            state: run_state(&self.status, self.conclusion.as_deref()),
            said: self.conclusion.unwrap_or(self.status),
            actor: self.actor.map(Account::from),
            url: self.html_url,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            stopped: None,
        })
    }
}

/// A pipeline, as GitLab describes it.
#[derive(Deserialize)]
struct LabPipeline {
    #[serde(deserialize_with = "number")]
    id: u64,
    iid: Option<Counted>,
    name: Option<String>,
    #[serde(rename = "ref")]
    reference: Option<String>,
    sha: Option<String>,
    status: String,
    source: Option<String>,
    web_url: Option<String>,
    user: Option<LabUser>,
    created_at: Option<String>,
    updated_at: Option<String>,
    finished_at: Option<String>,
}

impl LabPipeline {
    fn read(self) -> Result<Run, Error> {
        let state = ran_state(Forge::GitLab, &self.status, false);
        let stopped = at_any(self.finished_at.as_deref())?;
        Ok(Run {
            id: self.id,
            number: self.iid.map(|number| number.0),
            attempt: None,
            workflow: self.name,
            title: None,
            event: self.source,
            reference: self.reference,
            sha: self.sha,
            state,
            said: self.status,
            actor: self.user.map(Account::from),
            url: self.web_url,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            stopped: stopped.filter(|_| state != CheckState::Pending),
        })
    }
}

/// A run, as Forgejo describes it.
#[derive(Deserialize)]
struct ForgejoRun {
    #[serde(deserialize_with = "number")]
    id: u64,
    index_in_repo: Option<Counted>,
    workflow_id: Option<String>,
    title: Option<String>,
    status: String,
    event: Option<String>,
    prettyref: Option<String>,
    commit_sha: Option<String>,
    html_url: Option<String>,
    trigger_user: Option<HubUser>,
    created: Option<String>,
    updated: Option<String>,
    stopped: Option<String>,
}

impl ForgejoRun {
    fn read(self) -> Result<Run, Error> {
        let state = ran_state(Forge::Forgejo, &self.status, false);
        let stopped = at_any(self.stopped.as_deref())?;
        Ok(Run {
            id: self.id,
            number: self.index_in_repo.map(|number| number.0),
            attempt: None,
            workflow: self.workflow_id,
            title: self.title,
            event: self.event,
            reference: self.prettyref,
            sha: self.commit_sha,
            state,
            said: self.status,
            actor: self.trigger_user.map(Account::from),
            url: self.html_url,
            created: at_any(self.created.as_deref())?,
            updated: at_any(self.updated.as_deref())?,
            // Forgejo writes the start of 1970 of a run that has not
            // stopped.
            stopped: stopped.filter(|_| state != CheckState::Pending),
        })
    }
}

/// A task, as Forgejo describes it: one job of a run, run once.
#[derive(Deserialize)]
struct ForgejoTask {
    #[serde(deserialize_with = "number")]
    id: u64,
    run_number: Option<Counted>,
    workflow_id: Option<String>,
    display_title: Option<String>,
    event: Option<String>,
    head_branch: Option<String>,
    head_sha: Option<String>,
    status: String,
    url: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl ForgejoTask {
    fn read(self) -> Result<Run, Error> {
        Ok(Run {
            id: self.id,
            number: self.run_number.map(|number| number.0),
            attempt: None,
            workflow: self.workflow_id,
            title: self.display_title,
            event: self.event,
            reference: self.head_branch,
            sha: self.head_sha,
            state: ran_state(Forge::Forgejo, &self.status, false),
            said: self.status,
            actor: None,
            url: self.url,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            stopped: None,
        })
    }
}

/// A page of GitHub's or Forgejo's runs, or of Forgejo's tasks, each
/// listed under `workflow_runs`.
#[derive(Deserialize)]
struct Listing<T> {
    workflow_runs: Vec<T>,
}

/// `run`, weighed as a poll does: by its id and when it last changed, or
/// else when it was made.
fn weighed(run: Run) -> Weighed<Run> {
    (
        Stamped::new(run.id.to_string(), run.updated.or(run.created)),
        Some(run),
    )
}

/// The runs one page of `forge`'s lists, each weighed as a poll does.
fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Run>>, Error> {
    let runs: Vec<Run> = match forge {
        Forge::GitHub => json::<Listing<HubRun>>(body)?
            .workflow_runs
            .into_iter()
            .map(HubRun::read)
            .collect::<Result<_, _>>()?,
        Forge::GitLab => json::<Vec<LabPipeline>>(body)?
            .into_iter()
            .map(LabPipeline::read)
            .collect::<Result<_, _>>()?,
        Forge::Forgejo => json::<Listing<ForgejoRun>>(body)?
            .workflow_runs
            .into_iter()
            .map(ForgejoRun::read)
            .collect::<Result<_, _>>()?,
    };
    Ok(runs.into_iter().map(weighed).collect())
}

/// The tasks one page of Forgejo's lists, each weighed as a poll does.
fn tasks(_forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Run>>, Error> {
    let tasks = json::<Listing<ForgejoTask>>(body)?.workflow_runs;
    let runs: Vec<Run> = tasks
        .into_iter()
        .map(ForgejoTask::read)
        .collect::<Result<_, _>>()?;
    Ok(runs.into_iter().map(weighed).collect())
}

/// The run `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Run>, Error> {
    match forge {
        Forge::GitHub => json::<HubRun>(body)?.read().map(Some),
        Forge::GitLab => json::<LabPipeline>(body)?.read().map(Some),
        Forge::Forgejo => json::<ForgejoRun>(body)?.read().map(Some),
    }
}

impl sealed::Sealed for Run {}

/// A run is weighed by its id and when it last changed. Every forge lists
/// runs by when each was made, newest first, and a run made before a poll
/// and changed since, as one that ends after it is read, is found where it
/// is listed on a page the read reaches: one that runs while more runs were
/// made than the pages read list is not, and nothing says so. GitLab asked
/// for those [last changed first](RunQuery::last_changed_first) leaves out
/// none: a poll stops at one the poll before had read.
impl Pollable for Run {}

impl Repository {
    /// The flow that lists the runs `query` asks for, the newest made
    /// first: GitHub's workflow runs, GitLab's pipelines by their ids, which
    /// count up as they are made, and Forgejo's runs. A Forgejo older than
    /// its runs' API has no such listing, and it finds nothing there, as it
    /// does where the forge has no such repository.
    ///
    /// The latest run of a branch is the first this lists of a query of
    /// that branch, read within [`Limits::items`](crate::Limits::items) and
    /// [`Limits::page`](crate::Limits::page) of 1: the one made last,
    /// whatever older one was retried since. It is not where the query asks
    /// for the runs [last changed first](RunQuery::last_changed_first).
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where a value `query` names is empty or longer
    /// than [`MOST_NAME`](crate::MOST_NAME); and [`Kind::Unsupported`]
    /// where it names a scope or asks for the runs last changed first, and
    /// the forge is not GitLab.
    pub fn runs(&self, query: &RunQuery) -> Result<List<Run>, Error> {
        let forge = self.forge();
        let gitlab_alone = query.scope.is_some() || query.changed_first;
        if gitlab_alone && forge != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(forge);
        let order = if query.changed_first {
            "updated_at"
        } else {
            "id"
        };
        let (tail, names) = match forge {
            Forge::GitHub => (
                format!("/actions/runs?per_page={size}"),
                ["status", "event", "branch", "head_sha"],
            ),
            Forge::GitLab => (
                format!("/pipelines?per_page={size}&order_by={order}&sort=desc"),
                ["status", "source", "ref", "sha"],
            ),
            Forge::Forgejo => (
                format!("/actions/runs?limit={size}"),
                ["status", "event", "ref", "head_sha"],
            ),
        };
        let values = [&query.status, &query.event, &query.branch, &query.head_sha];
        let mut list = List::stamped(self, &tail, page);
        if let Some(scope) = &query.scope {
            list = list.asking("scope", &queried(scope)?);
        }
        for (name, value) in names.into_iter().zip(values) {
            if let Some(value) = value {
                let mut asked = queried(value)?;
                // Forgejo names a run's branch by its full reference.
                if forge == Forge::Forgejo && name == "ref" {
                    asked = format!("refs%2Fheads%2F{asked}");
                }
                list = list.asking(name, &asked);
            }
        }
        Ok(list)
    }

    /// The flow that lists Forgejo's tasks, the newest first: each one job
    /// of a run, run once, read as a [`Run`] of its workflow, numbered by
    /// its run. A Forgejo older than its tasks' API has no such listing,
    /// and it finds nothing there.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitHub and GitLab, which list jobs below
    /// their run, as [`jobs`](Self::jobs) does.
    pub fn tasks(&self) -> Result<List<Run>, Error> {
        if self.forge() != Forge::Forgejo {
            return Err(Error::new(Kind::Unsupported));
        }
        let size = self.api().read_within().page_on(self.forge());
        Ok(List::stamped(
            self,
            &format!("/actions/tasks?limit={size}"),
            tasks,
        ))
    }

    /// The flow that reads the run `id`: GitHub's workflow run, GitLab's
    /// pipeline or Forgejo's run, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn run(&self, id: u64) -> Result<Get<Run>, Error> {
        let id = numbered(id)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/pipelines/{id}"),
            Forge::GitHub | Forge::Forgejo => format!("/actions/runs/{id}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }
}

#[cfg(test)]
mod tests;
