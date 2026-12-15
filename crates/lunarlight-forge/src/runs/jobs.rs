//! The jobs of a run: GitHub's workflow jobs, GitLab's pipeline jobs and
//! Forgejo's run jobs, listed and read one at a time.

use serde::Deserialize;

use super::ran_state;
use crate::answer::{Counted, json, number};
use crate::api::Forge;
use crate::check::{CheckState, run_state, status_state};
use crate::error::{Error, Kind};
use crate::list::{End, List, Page};
use crate::repository::{Repository, numbered};
use crate::single::Get;

/// Which of a run's jobs a listing asks for: each job at its latest
/// attempt where it names nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JobQuery {
    failed: bool,
    retried: bool,
}

impl JobQuery {
    /// Every job, at its latest attempt.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Only the jobs that failed, as [`Job::state`] reads them: GitLab is
    /// asked for its failed and cancelled jobs, and GitHub's and Forgejo's
    /// are each read and kept where they failed, as neither is asked so.
    #[must_use]
    pub const fn failed(mut self) -> Self {
        self.failed = true;
        self
    }

    /// The jobs of every attempt too, each run again listed beside the job
    /// that ran it again: GitHub's of every attempt of the run, and
    /// GitLab's retried jobs.
    #[must_use]
    pub const fn retried(mut self) -> Self {
        self.retried = true;
        self
    }
}

/// One job of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    id: u64,
    name: String,
    state: CheckState,
    said: String,
    run: Option<u64>,
    sha: Option<String>,
    attempt: Option<u64>,
    allowed_to_fail: bool,
    retried: bool,
    url: Option<String>,
}

impl Job {
    /// Its id in the repository, which a job is started again by, as
    /// [`Repository::rerun_job`] does.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name, which a check of it is named by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where it stands, as a check's state is read.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads: GitHub's conclusion, or its status
    /// before it has one; a GitLab or Forgejo job's status.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The id of the run it is of, where the forge names it.
    #[must_use]
    pub const fn run(&self) -> Option<u64> {
        self.run
    }

    /// The commit it ran on, where the forge names it: GitHub's
    /// `head_sha`, the sha of a GitLab job's pipeline.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.sha.as_deref()
    }

    /// Which attempt of its run it ran in, where the forge counts them:
    /// GitHub's `run_attempt`, Forgejo's `attempt`.
    #[must_use]
    pub const fn attempt(&self) -> Option<u64> {
        self.attempt
    }

    /// Whether it may fail without standing in the way, as a GitLab job
    /// that allows failure may; no other forge has such a job.
    #[must_use]
    pub const fn allowed_to_fail(&self) -> bool {
        self.allowed_to_fail
    }

    /// Whether GitLab ran it again as a newer job of the same name, which
    /// a listing of its retried jobs lists beside it; a job of another
    /// forge is told by its [`attempt`](Self::attempt).
    #[must_use]
    pub const fn retried(&self) -> bool {
        self.retried
    }

    /// Its web page, where the forge names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// A job, as GitHub describes it.
#[derive(Deserialize)]
struct HubJob {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    status: String,
    conclusion: Option<String>,
    run_id: Option<Counted>,
    run_attempt: Option<Counted>,
    head_sha: Option<String>,
    html_url: Option<String>,
}

impl HubJob {
    fn read(self) -> Job {
        Job {
            id: self.id,
            state: run_state(&self.status, self.conclusion.as_deref()),
            said: self.conclusion.unwrap_or(self.status),
            name: self.name,
            run: self.run_id.map(|id| id.0),
            sha: self.head_sha,
            attempt: self.run_attempt.map(|attempt| attempt.0),
            allowed_to_fail: false,
            retried: false,
            url: self.html_url,
        }
    }
}

/// A page of GitHub's jobs of a run.
#[derive(Deserialize)]
struct HubJobs {
    jobs: Vec<HubJob>,
}

/// The pipeline a GitLab job is of.
#[derive(Deserialize)]
struct LabPipelineOf {
    id: Option<Counted>,
    sha: Option<String>,
}

/// A job, as GitLab describes it.
#[derive(Deserialize)]
struct LabJob {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    status: String,
    #[serde(default)]
    allow_failure: bool,
    #[serde(default)]
    retried: bool,
    pipeline: Option<LabPipelineOf>,
    web_url: Option<String>,
}

impl LabJob {
    fn read(self) -> Job {
        let (run, sha) = self.pipeline.map_or((None, None), |pipeline| {
            (pipeline.id.map(|id| id.0), pipeline.sha)
        });
        Job {
            id: self.id,
            state: status_state(Forge::GitLab, &self.status, self.allow_failure),
            said: self.status,
            name: self.name,
            run,
            sha,
            attempt: None,
            allowed_to_fail: self.allow_failure,
            retried: self.retried,
            url: self.web_url,
        }
    }
}

/// A job, as Forgejo describes it.
#[derive(Deserialize)]
struct ForgejoJob {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    status: String,
    run_id: Option<Counted>,
    attempt: Option<Counted>,
    html_url: Option<String>,
}

impl ForgejoJob {
    fn read(self) -> Job {
        Job {
            id: self.id,
            state: ran_state(Forge::Forgejo, &self.status, false),
            said: self.status,
            name: self.name,
            run: self.run_id.map(|id| id.0),
            sha: None,
            attempt: self.attempt.map(|attempt| attempt.0),
            allowed_to_fail: false,
            retried: false,
            url: self.html_url,
        }
    }
}

/// Every job one page of `forge`'s lists.
fn read(forge: Forge, body: &[u8]) -> Result<Vec<Job>, Error> {
    Ok(match forge {
        Forge::GitHub => json::<HubJobs>(body)?
            .jobs
            .into_iter()
            .map(HubJob::read)
            .collect(),
        Forge::GitLab => json::<Vec<LabJob>>(body)?
            .into_iter()
            .map(LabJob::read)
            .collect(),
        Forge::Forgejo => json::<Vec<ForgejoJob>>(body)?
            .into_iter()
            .map(ForgejoJob::read)
            .collect(),
    })
}

/// The jobs one page of `forge`'s lists, and how many it lists in all.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Job>, usize), Error> {
    let jobs = read(forge, body)?;
    let listed = jobs.len();
    Ok((jobs, listed))
}

/// The jobs one page of `forge`'s lists that failed, and how many it lists
/// in all.
fn failed(forge: Forge, body: &[u8]) -> Result<(Vec<Job>, usize), Error> {
    let (mut jobs, listed) = page(forge, body)?;
    jobs.retain(|job| job.state == CheckState::Failed);
    Ok((jobs, listed))
}

/// Every job of a Forgejo run, which it answers in one page, the whole
/// listing, as it pages none of them.
fn whole(forge: Forge, _below: &str, body: &[u8]) -> Result<Page<Job>, Error> {
    let items = read(forge, body)?;
    Ok(Page {
        listed: items.len(),
        items,
        end: End::Last,
    })
}

/// The failed jobs of a Forgejo run, which it answers in one page, the
/// whole listing.
fn whole_failed(forge: Forge, below: &str, body: &[u8]) -> Result<Page<Job>, Error> {
    let mut found = whole(forge, below, body)?;
    found.items.retain(|job| job.state == CheckState::Failed);
    Ok(found)
}

/// The job `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Job>, Error> {
    Ok(Some(match forge {
        Forge::GitHub => json::<HubJob>(body)?.read(),
        Forge::GitLab => json::<LabJob>(body)?.read(),
        Forge::Forgejo => json::<ForgejoJob>(body)?.read(),
    }))
}

impl Repository {
    /// The flow that lists the jobs of the run `run` that `query` asks
    /// for, in the order the forge lists them, or nothing where there is no
    /// such run. Forgejo answers every job of a run in one page.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where `query` asks for retried jobs on
    /// Forgejo, which lists each job once, at its latest attempt; and
    /// [`Kind::BadName`] where `run` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn jobs(&self, run: u64, query: &JobQuery) -> Result<List<Job>, Error> {
        let run = numbered(run)?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let read = if query.failed { failed } else { page };
        Ok(match forge {
            Forge::GitHub => {
                let filter = if query.retried { "all" } else { "latest" };
                let tail = format!("/actions/runs/{run}/jobs?per_page={size}&filter={filter}");
                List::new(self, &tail, read)
            }
            Forge::GitLab => {
                let mut tail = format!("/pipelines/{run}/jobs?per_page={size}");
                if query.failed {
                    tail.push_str("&scope%5B%5D=failed&scope%5B%5D=canceled");
                }
                if query.retried {
                    tail.push_str("&include_retried=true");
                }
                List::new(self, &tail, read)
            }
            Forge::Forgejo if query.retried => return Err(Error::new(Kind::Unsupported)),
            Forge::Forgejo => {
                let read = if query.failed { whole_failed } else { whole };
                List::below(self, &format!("/actions/runs/{run}/jobs"), read, "")
            }
        })
    }

    /// The flow that reads the job `id`, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn job(&self, id: u64) -> Result<Get<Job>, Error> {
        let id = numbered(id)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/jobs/{id}"),
            Forge::GitHub | Forge::Forgejo => format!("/actions/jobs/{id}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }
}
