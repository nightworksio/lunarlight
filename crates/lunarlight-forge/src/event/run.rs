//! A CI run requested, started or ended: a GitHub Actions workflow run, a
//! GitLab pipeline, a Forgejo Actions run.

use serde::Deserialize;

use super::{Named, Project, either};
use crate::answer::{Counted, json, number};
use crate::api::Forge;
use crate::check::{CheckState, run_state, status_state};
use crate::error::Error;

/// The event GitHub and Gitea name a workflow run's by, whose payload is
/// GitHub's shape; Forgejo's own names a status after it.
const WORKFLOW_RUN: &str = "workflow_run";

/// A CI run, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowRun {
    repository: String,
    id: u64,
    number: Option<u64>,
    attempt: Option<u64>,
    workflow: Option<String>,
    event: Option<String>,
    reference: Option<String>,
    sha: Option<String>,
    state: CheckState,
    said: String,
    url: Option<String>,
    title: Option<String>,
}

impl WorkflowRun {
    /// The full path of the repository it ran in.
    #[must_use]
    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// Its id on the forge.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its number in the repository, where the forge counts them: GitHub's
    /// `run_number`, GitLab's `iid`, Forgejo's `index_in_repo`.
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

    /// Where it stands, read as a check's state is: pending until it is
    /// done, then passed or failed.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// The forge's own word for where it stands, which
    /// [`state`](Self::state) reads: GitHub's conclusion, or its status
    /// before it has one; a pipeline's or a Forgejo run's status.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// Its web page, where the forge names one.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Its title, where the forge gives one: GitHub's `display_title`,
    /// Forgejo's `title`.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
}

/// A workflow, as GitHub and Gitea name the one a run ran.
#[derive(Deserialize)]
struct Workflow {
    name: Option<String>,
}

/// A workflow run, as GitHub and Gitea describe it. Gitea's names no
/// workflow, which its event names beside it.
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
}

/// A workflow run event, as GitHub and Gitea send it.
#[derive(Deserialize)]
struct HubEvent {
    workflow_run: HubRun,
    workflow: Option<Workflow>,
    repository: Named,
}

impl HubEvent {
    fn read(self) -> WorkflowRun {
        let run = self.workflow_run;
        WorkflowRun {
            repository: self.repository.full_name,
            id: run.id,
            number: run.run_number.map(|number| number.0),
            attempt: run.run_attempt.map(|attempt| attempt.0),
            workflow: run
                .name
                .or_else(|| self.workflow.and_then(|workflow| workflow.name)),
            event: run.event,
            reference: run.head_branch,
            sha: run.head_sha,
            state: run_state(&run.status, run.conclusion.as_deref()),
            said: run.conclusion.unwrap_or(run.status),
            url: run.html_url,
            title: run.display_title,
        }
    }
}

/// A pipeline, as GitLab's hook describes it.
#[derive(Deserialize)]
struct LabAttributes {
    #[serde(deserialize_with = "number")]
    id: u64,
    iid: Option<Counted>,
    name: Option<String>,
    #[serde(rename = "ref")]
    reference: Option<String>,
    sha: Option<String>,
    status: String,
    source: Option<String>,
    url: Option<String>,
}

/// A pipeline event, as GitLab's `Pipeline Hook` sends it.
#[derive(Deserialize)]
struct LabEvent {
    object_attributes: LabAttributes,
    project: Project,
}

impl LabEvent {
    fn read(self) -> WorkflowRun {
        let pipeline = self.object_attributes;
        WorkflowRun {
            repository: self.project.path_with_namespace,
            id: pipeline.id,
            number: pipeline.iid.map(|number| number.0),
            attempt: None,
            workflow: pipeline.name,
            event: pipeline.source,
            reference: pipeline.reference,
            sha: pipeline.sha,
            state: status_state(Forge::GitLab, &pipeline.status, false),
            said: pipeline.status,
            url: pipeline.url,
            title: None,
        }
    }
}

/// A run, as Forgejo describes it, naming its repository.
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
    repository: Named,
}

/// A run event, as Forgejo sends it.
#[derive(Deserialize)]
struct ForgejoEvent {
    run: ForgejoRun,
}

/// Where a Forgejo run whose status is `status` stands.
fn forgejo_state(status: &str) -> CheckState {
    match status {
        "success" | "skipped" => CheckState::Passed,
        "failure" | "cancelled" => CheckState::Failed,
        _ => CheckState::Pending,
    }
}

impl ForgejoEvent {
    fn read(self) -> WorkflowRun {
        let run = self.run;
        WorkflowRun {
            repository: run.repository.full_name,
            id: run.id,
            number: run.index_in_repo.map(|number| number.0),
            attempt: None,
            workflow: run.workflow_id,
            event: run.event,
            reference: run.prettyref,
            sha: run.commit_sha,
            state: forgejo_state(&run.status),
            said: run.status,
            url: run.html_url,
            title: run.title,
        }
    }
}

/// The run event `forge` sent as `body`, named `name`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, name: &str, body: &[u8]) -> Result<WorkflowRun, Error> {
    if forge == Forge::Forgejo && name != WORKFLOW_RUN {
        return json(body).map(ForgejoEvent::read);
    }
    either(
        forge,
        body,
        |event: HubEvent| Ok(event.read()),
        |event: LabEvent| Ok(event.read()),
    )
}
