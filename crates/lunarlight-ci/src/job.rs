//! Which CI a job runs in, and what it says of the run, read from the
//! job's variables.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use lunarlight_encoding::percent::{self, Kept};
use lunarlight_gitconfig::Remote;
use lunarlight_json::strict::{self, Mark};
use serde_json::Value;

use crate::messages;

/// The largest number of a pull request, and the largest attempt, that is
/// read: the largest integer every language holds exactly, so that every
/// implementation reads the same numbers.
const MOST_NUMBER: u64 = (1 << 53) - 1;

/// The longest event that is read, in bytes, 25 MiB: the most GitHub sends of a
/// webhook's payload, which is what the file of a job's event holds. One
/// longer is a stranger's text and not GitHub's, and is not read.
pub const MOST_EVENT_BYTES: usize = 26_214_400;

/// The environment variables a CI set for a job, as the caller read them.
///
/// Nothing here reads the environment: the caller hands it over, as a
/// map, so a test, a replay or another process's environment reads the
/// same as the job's own. A variable set to nothing is taken as one that
/// is not set, as every CI here writes an empty value for one that does
/// not apply.
///
/// They are collected from pairs of names and values, each owned or
/// borrowed. A caller that already holds the environment as a map lends
/// its text, and none of it is copied:
///
/// ```
/// use std::collections::HashMap;
///
/// use lunarlight_ci::{Ci, Variables};
///
/// let environment: HashMap<String, String> =
///     HashMap::from([("GITLAB_CI".to_owned(), "true".to_owned())]);
/// let variables: Variables<'_> = environment.iter().collect();
/// assert_eq!(Ci::detect(&variables), Some(Ci::GitlabCi));
/// ```
///
/// A job's variables hold its tokens, so `Debug` shows their names and
/// none of their values.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Variables<'a>(BTreeMap<Cow<'a, str>, Cow<'a, str>>);

impl Variables<'_> {
    /// The value of the variable `name`, where it is set to something.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(|value| &**value)
            .filter(|value| !value.is_empty())
    }

    /// The value of the variable `name`, for a caller that cannot go on
    /// without it.
    ///
    /// # Errors
    ///
    /// [`Unset`], which names the variable, where it is not set or is set
    /// to nothing.
    pub fn required(&self, name: &str) -> Result<&str, Unset> {
        self.get(name).ok_or_else(|| Unset {
            name: name.to_owned(),
        })
    }

    /// Each variable set to something, by its name and value, in the order
    /// of the names: for a caller that looks through them all, as one
    /// that withholds the value of each whose name says it is a secret.
    pub fn each(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, value)| (&**name, &**value))
            .filter(|(_, value)| !value.is_empty())
    }

    /// Whether the variable `name` is set to `true`, which is how each CI
    /// says that it runs the job.
    #[must_use]
    pub fn says(&self, name: &str) -> bool {
        self.get(name) == Some("true")
    }

    /// Whether the job runs in a CI at all, known here or not: every CI
    /// here sets `CI`, and Azure Pipelines sets `TF_BUILD` instead. It is
    /// unset on a developer's machine.
    #[must_use]
    pub fn in_ci(&self) -> bool {
        self.get("CI").is_some() || self.get("TF_BUILD").is_some()
    }
}

/// Takes each name and value as it is handed over: a `String` is kept, and
/// a `&str` or a `&String` is borrowed for as long as the variables are.
impl<'a, K: Into<Cow<'a, str>>, V: Into<Cow<'a, str>>> FromIterator<(K, V)> for Variables<'a> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(variables: I) -> Self {
        Self(
            variables
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        )
    }
}

/// Shows the names of the variables and none of their values.
impl fmt::Debug for Variables<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Variables")
            .field(&self.0.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// A variable a caller needs is not set: it names the variable, never a
/// value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unset {
    name: String,
}

impl Unset {
    /// Its kind in every language, in `snake_case`: `not_set`, the word
    /// the crate's other errors say of a variable that is not set.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_set"
    }

    /// The name of the variable.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// `GITHUB_TOKEN is not set`.
impl Unset {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::unset(&self.name)
    }
}

lunarlight_said::says!(Unset);

impl std::error::Error for Unset {}

/// A CI this crate reads the variables of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ci {
    /// GitHub Actions, which sets `GITHUB_ACTIONS` to `true`.
    GithubActions,
    /// Forgejo Actions, which sets `FORGEJO_ACTIONS` to `true`, and the
    /// variables of GitHub Actions beside its own.
    ForgejoActions,
    /// Gitea Actions, which sets `GITEA_ACTIONS` to `true`, and the
    /// variables of GitHub Actions beside its own.
    GiteaActions,
    /// GitLab CI, which sets `GITLAB_CI` to `true`.
    GitlabCi,
    /// Buildkite, which sets `BUILDKITE` to `true`.
    Buildkite,
    /// `CircleCI`, which sets `CIRCLECI` to `true`.
    Circleci,
    /// Azure Pipelines, which sets `TF_BUILD`, to `True`.
    AzurePipelines,
    /// Bitbucket Pipelines, which sets `BITBUCKET_BUILD_NUMBER`.
    BitbucketPipelines,
    /// Jenkins, which sets `BUILD_TAG`, to `jenkins-<job>-<build number>`.
    Jenkins,
}

impl Ci {
    /// Every CI here, in the order they are told apart: Forgejo before
    /// Gitea, which Forgejo's runner says it is too, and both before
    /// GitHub, which each says it is.
    pub const ALL: [Self; 9] = [
        Self::ForgejoActions,
        Self::GiteaActions,
        Self::GithubActions,
        Self::GitlabCi,
        Self::Buildkite,
        Self::Circleci,
        Self::AzurePipelines,
        Self::BitbucketPipelines,
        Self::Jenkins,
    ];

    /// Its name in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GithubActions => "github_actions",
            Self::ForgejoActions => "forgejo_actions",
            Self::GiteaActions => "gitea_actions",
            Self::GitlabCi => "gitlab_ci",
            Self::Buildkite => "buildkite",
            Self::Circleci => "circleci",
            Self::AzurePipelines => "azure_pipelines",
            Self::BitbucketPipelines => "bitbucket_pipelines",
            Self::Jenkins => "jenkins",
        }
    }

    /// Its name as its makers write it, for a sentence that names it.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::GithubActions => "GitHub Actions",
            Self::ForgejoActions => "Forgejo Actions",
            Self::GiteaActions => "Gitea Actions",
            Self::GitlabCi => "GitLab CI",
            Self::Buildkite => "Buildkite",
            Self::Circleci => "CircleCI",
            Self::AzurePipelines => "Azure Pipelines",
            Self::BitbucketPipelines => "Bitbucket Pipelines",
            Self::Jenkins => "Jenkins",
        }
    }

    /// The CI the job runs in, by the variable each sets in every job it
    /// runs; nothing where it is none of these.
    #[must_use]
    pub fn detect(variables: &Variables<'_>) -> Option<Self> {
        Self::ALL.into_iter().find(|ci| ci.marked(variables))
    }

    /// Whether GitHub Actions' own commands and files are read by this CI:
    /// its workflow commands, `GITHUB_OUTPUT`, `GITHUB_ENV` and the event.
    #[must_use]
    pub const fn speaks_github(self) -> bool {
        matches!(
            self,
            Self::GithubActions | Self::ForgejoActions | Self::GiteaActions
        )
    }

    fn marked(self, variables: &Variables<'_>) -> bool {
        match self {
            Self::GithubActions => variables.says("GITHUB_ACTIONS"),
            Self::ForgejoActions => variables.says("FORGEJO_ACTIONS"),
            Self::GiteaActions => variables.says("GITEA_ACTIONS"),
            Self::GitlabCi => variables.says("GITLAB_CI"),
            Self::Buildkite => variables.says("BUILDKITE"),
            Self::Circleci => variables.says("CIRCLECI"),
            Self::AzurePipelines => variables.get("TF_BUILD").is_some(),
            Self::BitbucketPipelines => variables.get("BITBUCKET_BUILD_NUMBER").is_some(),
            Self::Jenkins => variables.get("BUILD_TAG").is_some(),
        }
    }
}

/// A pull request, or a merge request, as its CI names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    number: u64,
    target: Option<String>,
    fork: Option<bool>,
}

impl PullRequest {
    /// Its number, from 1.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// The branch it merges into, where the CI names it.
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    /// Whether it comes from another repository than the one it merges
    /// into: `None` where the CI does not say. A run for a fork runs code
    /// its author wrote, so whatever a caller keeps from a run that is not
    /// its own, it keeps from `Some(false)` alone.
    #[must_use]
    pub const fn fork(&self) -> Option<bool> {
        self.fork
    }
}

/// The workflow a GitHub-style run is of, as `GITHUB_WORKFLOW_REF` names
/// it: `owner/repository/.github/workflows/build.yml@refs/heads/main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowRef {
    repository: String,
    path: String,
    reference: String,
}

impl WorkflowRef {
    /// `owner/repository/<path>@refs/…`, split at its first `@refs/`,
    /// which no repository's name holds; nothing where it is not in that
    /// form.
    fn read(written: &str) -> Option<Self> {
        let (named, reference) = written.split_once("@refs/")?;
        let mut parts = named.splitn(3, '/');
        let (owner, repository, path) = (parts.next()?, parts.next()?, parts.next()?);
        if owner.is_empty() || repository.is_empty() || path.is_empty() || reference.is_empty() {
            return None;
        }
        Some(Self {
            repository: format!("{owner}/{repository}"),
            path: path.to_owned(),
            reference: format!("refs/{reference}"),
        })
    }

    /// The repository the workflow file is in, as `owner/name`: the
    /// caller's own, or another's whose reusable workflow it calls.
    #[must_use]
    pub fn repository(&self) -> &str {
        &self.repository
    }

    /// The path of the workflow file in its repository, such as
    /// `.github/workflows/build.yml`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The full ref the workflow file was read at, such as
    /// `refs/heads/main`.
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }
}

/// What a job's CI says of the run it is in, each where it says it.
///
/// ```
/// use lunarlight_ci::{Ci, Job, Variables};
///
/// let variables: Variables = [
///     ("GITLAB_CI", "true"),
///     ("CI_COMMIT_REF_NAME", "feature"),
///     ("CI_DEFAULT_BRANCH", "main"),
///     ("CI_MERGE_REQUEST_IID", "7"),
///     ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "main"),
/// ]
/// .into_iter()
/// .collect();
/// let job = Job::read(&variables).unwrap();
/// assert_eq!(job.ci(), Ci::GitlabCi);
/// assert_eq!(job.reference(), Some("refs/heads/feature"));
/// assert_eq!(job.default_branch(), Some("main"));
/// assert_eq!(job.pull_request().map(|pull| pull.number()), Some(7));
/// ```
///
/// Every value is as the CI wrote it, and is `None` where it wrote none.
/// Nothing is guessed: a default branch the CI does not name is not
/// `main`, which is the caller's to decide.
///
/// GitHub, Forgejo and Gitea name the default branch, and whether a pull
/// request comes from a fork, only in the event that started the workflow,
/// a file whose path is in `GITHUB_EVENT_PATH`. The caller reads it and
/// hands its text to [`with_event`](Self::with_event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    ci: Ci,
    repository: Option<String>,
    reference: Option<String>,
    commit: Option<String>,
    default_branch: Option<String>,
    pull_request: Option<PullRequest>,
    url: Option<String>,
    pipeline: Option<String>,
    output_file: Option<String>,
    environment_file: Option<String>,
    summary_file: Option<String>,
    api_url: Option<String>,
    workflow: Option<WorkflowRef>,
    run_id: Option<String>,
    run_attempt: Option<u64>,
    id: Option<String>,
    event_name: Option<String>,
    event_file: Option<String>,
}

impl Job {
    /// What the job's variables say of its run; nothing where no CI here
    /// runs it.
    #[must_use]
    pub fn read(variables: &Variables<'_>) -> Option<Self> {
        Ci::detect(variables).map(|ci| Self::of(ci, variables))
    }

    /// What the job's variables say of its run on `ci`, read as that CI
    /// writes them, whatever says which CI it is: for a caller that knows,
    /// or a runner that sets another CI's variables, as a self-hosted one
    /// may, or a test.
    #[must_use]
    pub fn of(ci: Ci, variables: &Variables<'_>) -> Self {
        let get = |name: &str| variables.get(name).map(str::to_owned);
        let mut job = Self {
            ci,
            repository: None,
            reference: None,
            commit: None,
            default_branch: None,
            pull_request: None,
            url: None,
            pipeline: None,
            output_file: None,
            environment_file: None,
            summary_file: None,
            api_url: None,
            workflow: None,
            run_id: None,
            run_attempt: None,
            id: None,
            event_name: None,
            event_file: None,
        };
        match ci {
            Ci::GithubActions | Ci::ForgejoActions | Ci::GiteaActions => {
                github(&mut job, variables);
            }
            Ci::GitlabCi => gitlab(&mut job, variables),
            Ci::Buildkite => {
                let number = variables
                    .get("BUILDKITE_PULL_REQUEST")
                    .filter(|number| *number != "false");
                job.repository = joined(
                    variables,
                    "BUILDKITE_ORGANIZATION_SLUG",
                    "BUILDKITE_PIPELINE_SLUG",
                );
                job.reference = reference(variables, "BUILDKITE_TAG", "BUILDKITE_BRANCH");
                job.commit = get("BUILDKITE_COMMIT");
                job.default_branch = get("BUILDKITE_PIPELINE_DEFAULT_BRANCH");
                job.pull_request = pull(number, get("BUILDKITE_PULL_REQUEST_BASE_BRANCH"), None);
                job.url = get("BUILDKITE_BUILD_URL");
                job.pipeline = get("BUILDKITE_PIPELINE_NAME");
                job.run_id = get("BUILDKITE_BUILD_ID");
                job.run_attempt = retried(variables.get("BUILDKITE_RETRY_COUNT"));
                job.event_name = get("BUILDKITE_SOURCE");
            }
            Ci::Circleci => {
                // The link is GitHub's, `…/pull/<n>`, or Bitbucket's,
                // `…/pull-requests/<n>`.
                let number = variables
                    .get("CIRCLE_PULL_REQUEST")
                    .and_then(|url| {
                        url.rsplit_once("/pull/")
                            .or_else(|| url.rsplit_once("/pull-requests/"))
                    })
                    .map(|(_, number)| number);
                job.repository = joined(
                    variables,
                    "CIRCLE_PROJECT_USERNAME",
                    "CIRCLE_PROJECT_REPONAME",
                );
                job.reference = reference(variables, "CIRCLE_TAG", "CIRCLE_BRANCH");
                job.commit = get("CIRCLE_SHA1");
                job.pull_request = pull(number, None, None);
                job.url = get("CIRCLE_BUILD_URL");
                job.pipeline = get("CIRCLE_JOB");
                job.run_id = get("CIRCLE_WORKFLOW_ID");
            }
            Ci::AzurePipelines => azure(&mut job, variables),
            Ci::BitbucketPipelines => {
                job.repository = get("BITBUCKET_REPO_FULL_NAME");
                job.reference = reference(variables, "BITBUCKET_TAG", "BITBUCKET_BRANCH");
                job.commit = get("BITBUCKET_COMMIT");
                job.pull_request = pull(
                    variables.get("BITBUCKET_PR_ID"),
                    get("BITBUCKET_PR_DESTINATION_BRANCH"),
                    None,
                );
                job.url = job
                    .repository
                    .as_deref()
                    .zip(variables.get("BITBUCKET_BUILD_NUMBER"))
                    .map(|(repository, number)| {
                        format!("https://bitbucket.org/{repository}/pipelines/results/{number}")
                    });
                job.run_id = get("BITBUCKET_PIPELINE_UUID");
                job.run_attempt = attempt(variables.get("BITBUCKET_STEP_RUN_NUMBER"));
            }
            Ci::Jenkins => jenkins(&mut job, variables),
        }
        job
    }

    /// The job, with what the event that started its workflow says: the
    /// default branch, and the pull request it is for, its number, the
    /// branch it merges into and whether it comes from a fork. `event` is
    /// the text of the file `GITHUB_EVENT_PATH` names.
    ///
    /// What the event says is taken over what the variables say. An event
    /// that is not JSON, or longer than [`MOST_EVENT_BYTES`], says nothing,
    /// and a CI that does not speak GitHub's language is handed none, so
    /// neither changes the job.
    ///
    /// A pull request comes from a fork where its head is in another
    /// repository than its base, or in one that is gone, which the event
    /// writes as a head repository of `null`; a head repository whose name
    /// cannot be read is taken as a fork, the side that keeps nothing. An
    /// event that names no head repository at all does not say, so the
    /// job's answer is then what its variables said, which for GitHub's
    /// language is `None`: an event of a shape this crate does not know is
    /// never taken for a run of the repository's own.
    #[must_use]
    pub fn with_event(mut self, event: &str) -> Self {
        if !self.ci.speaks_github() || event.len() > MOST_EVENT_BYTES {
            return self;
        }
        // Read by `json`'s reader of a stranger's text, within as many bytes
        // as the runner wrote: of two members with one name `serde_json`
        // keeps the later and other readers the first.
        let within = lunarlight_json::Limits::new().bytes(event.len());
        let Ok(event) = strict::unique::<Value>(event, within, Mark::Refused) else {
            return self;
        };
        if let Some(branch) = at(&event, &["repository", "default_branch"]).and_then(text) {
            self.default_branch = Some(branch);
        }
        if let Some(pull) = event.get("pull_request").filter(|pull| pull.is_object()) {
            let number = pull
                .get("number")
                .and_then(Value::as_u64)
                .filter(|number| (1..=MOST_NUMBER).contains(number));
            let existing = self.pull_request.take();
            let number = number.or_else(|| existing.as_ref().map(PullRequest::number));
            let fork = forked(pull).or_else(|| existing.as_ref().and_then(PullRequest::fork));
            self.pull_request = number.map(|number| PullRequest {
                number,
                target: at(pull, &["base", "ref"])
                    .and_then(text)
                    .or_else(|| existing.and_then(|existing| existing.target)),
                fork,
            });
        }
        self
    }

    /// The CI that runs the job.
    #[must_use]
    pub const fn ci(&self) -> Ci {
        self.ci
    }

    /// The repository, as `owner/name`, or as the CI names a project.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.repository.as_deref()
    }

    /// The full ref the job builds, such as `refs/heads/main`,
    /// `refs/tags/v1.0.0` or, on GitHub, `refs/pull/7/merge`.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// The branch the job builds, where its ref is a branch.
    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.reference.as_deref()?.strip_prefix("refs/heads/")
    }

    /// The tag the job builds, where its ref is a tag.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        self.reference.as_deref()?.strip_prefix("refs/tags/")
    }

    /// The commit the job builds, in full.
    #[must_use]
    pub fn commit(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    /// The repository's default branch.
    #[must_use]
    pub fn default_branch(&self) -> Option<&str> {
        self.default_branch.as_deref()
    }

    /// The pull request or merge request the job runs for.
    #[must_use]
    pub const fn pull_request(&self) -> Option<&PullRequest> {
        self.pull_request.as_ref()
    }

    /// The link to the run.
    ///
    /// Forgejo and Gitea link a run by a number none of their variables is
    /// known to hold, so they have none.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The name of the workflow, pipeline or job the run is of.
    #[must_use]
    pub fn pipeline(&self) -> Option<&str> {
        self.pipeline.as_deref()
    }

    /// The file a step appends its outputs to ([`output`](crate::output)).
    #[must_use]
    pub fn output_file(&self) -> Option<&str> {
        self.output_file.as_deref()
    }

    /// The file a step appends the environment of the steps after it to.
    #[must_use]
    pub fn environment_file(&self) -> Option<&str> {
        self.environment_file.as_deref()
    }

    /// The file a step appends its summary to, in Markdown
    /// ([`Summary`](crate::Summary)).
    #[must_use]
    pub fn summary_file(&self) -> Option<&str> {
        self.summary_file.as_deref()
    }

    /// The root of the forge's REST API, such as
    /// `https://api.github.com`, which a GitHub Enterprise Server, Forgejo,
    /// Gitea or a GitLab of one's own puts elsewhere: `GITHUB_API_URL`, and
    /// GitLab's `CI_API_V4_URL`.
    #[must_use]
    pub fn api_url(&self) -> Option<&str> {
        self.api_url.as_deref()
    }

    /// The workflow file the run is of, its repository and the ref it was
    /// read at, as GitHub, Forgejo and Gitea name it.
    #[must_use]
    pub const fn workflow(&self) -> Option<&WorkflowRef> {
        self.workflow.as_ref()
    }

    /// The id of the run, which stays the same when a job of it runs
    /// again: GitHub's run, GitLab's pipeline, Buildkite's build,
    /// `CircleCI`'s workflow, Azure's build, Bitbucket's pipeline and
    /// Jenkins' build number.
    #[must_use]
    pub fn run_id(&self) -> Option<&str> {
        self.run_id.as_deref()
    }

    /// Which time the job runs, from 1, so that what a run keeps of
    /// itself is told apart from an earlier attempt's. GitLab and
    /// Buildkite count the retries from 0, and the attempt is that count
    /// plus 1, so it means the same on every CI. GitLab counts them from
    /// its release 19.3 on, and names [`job_id`](Self::job_id) on every
    /// release. `CircleCI` and Jenkins count none.
    #[must_use]
    pub const fn run_attempt(&self) -> Option<u64> {
        self.run_attempt
    }

    /// The id of this one job of the run, as GitLab names it in
    /// `CI_JOB_ID`: no other job on its instance has it, a job of the same
    /// pipeline included, and a retry runs as a job with an id of its own.
    ///
    /// It is what tells one job's attempt from every other's on GitLab,
    /// where the attempt alone does not: two jobs of one pipeline run
    /// their first attempt at once, and a GitLab before 19.3 counts no
    /// retries. A count is not an id, so it is not
    /// [`run_attempt`](Self::run_attempt); and an id is not a number to
    /// add to, so it is kept as written. The CIs whose variables name no
    /// job's attempt by an id of its own have none.
    #[must_use]
    pub fn job_id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// What started the run, as the CI names it: GitHub's event, such as
    /// `push` or `pull_request`; GitLab's pipeline source, such as
    /// `merge_request_event`; Buildkite's source, such as `webhook`; and
    /// Azure's build reason, such as `PullRequest`.
    #[must_use]
    pub fn event_name(&self) -> Option<&str> {
        self.event_name.as_deref()
    }

    /// The path of the file that holds the event that started the run, as
    /// GitHub, Forgejo and Gitea write it, whose text
    /// [`with_event`](Self::with_event) reads.
    #[must_use]
    pub fn event_file(&self) -> Option<&str> {
        self.event_file.as_deref()
    }
}

/// GitHub Actions, and Forgejo and Gitea, which set its variables.
fn github(job: &mut Job, variables: &Variables<'_>) {
    let get = |name: &str| variables.get(name).map(str::to_owned);
    let reference = variables.get("GITHUB_REF");
    // A `pull_request` event runs on the merge ref of its pull request,
    // `refs/pull/<number>/merge`; GitHub's other events for a pull request
    // run on its base branch, and name it in their event alone.
    let number = reference
        .filter(|_| variables.get("GITHUB_EVENT_NAME") == Some("pull_request"))
        .and_then(|reference| reference.strip_prefix("refs/pull/"))
        .and_then(|rest| rest.split_once('/'))
        .map(|(number, _)| number);
    job.repository = get("GITHUB_REPOSITORY");
    job.reference = reference.map(str::to_owned);
    job.commit = get("GITHUB_SHA");
    job.pull_request = pull(number, get("GITHUB_BASE_REF"), None);
    job.pipeline = get("GITHUB_WORKFLOW");
    job.output_file = get("GITHUB_OUTPUT");
    job.environment_file = get("GITHUB_ENV");
    job.summary_file = get("GITHUB_STEP_SUMMARY");
    job.api_url = get("GITHUB_API_URL");
    job.workflow = variables
        .get("GITHUB_WORKFLOW_REF")
        .and_then(WorkflowRef::read);
    job.run_id = get("GITHUB_RUN_ID");
    job.run_attempt = attempt(variables.get("GITHUB_RUN_ATTEMPT"));
    job.event_name = get("GITHUB_EVENT_NAME");
    job.event_file = get("GITHUB_EVENT_PATH");
    if job.ci == Ci::GithubActions {
        let server = variables
            .get("GITHUB_SERVER_URL")
            .unwrap_or("https://github.com");
        job.url = job
            .repository
            .as_deref()
            .zip(variables.get("GITHUB_RUN_ID"))
            .map(|(repository, run)| format!("{server}/{repository}/actions/runs/{run}"));
    }
}

/// GitLab CI, which names a merge request's projects, a fork where they
/// differ, each job by an id of its own, and counts a job's retries from 0.
fn gitlab(job: &mut Job, variables: &Variables<'_>) {
    let get = |name: &str| variables.get(name).map(str::to_owned);
    let fork = variables
        .get("CI_MERGE_REQUEST_SOURCE_PROJECT_ID")
        .zip(variables.get("CI_MERGE_REQUEST_PROJECT_ID"))
        .map(|(source, target)| source != target);
    job.repository = get("CI_PROJECT_PATH");
    job.reference = reference(variables, "CI_COMMIT_TAG", "CI_COMMIT_REF_NAME");
    job.commit = get("CI_COMMIT_SHA");
    job.default_branch = get("CI_DEFAULT_BRANCH");
    job.pull_request = pull(
        variables.get("CI_MERGE_REQUEST_IID"),
        get("CI_MERGE_REQUEST_TARGET_BRANCH_NAME"),
        fork,
    );
    job.url = get("CI_PIPELINE_URL");
    job.pipeline = get("CI_PIPELINE_NAME");
    job.api_url = get("CI_API_V4_URL");
    job.run_id = get("CI_PIPELINE_ID");
    job.run_attempt = retried(variables.get("CI_JOB_RETRY_COUNT"));
    job.id = get("CI_JOB_ID");
    job.event_name = get("CI_PIPELINE_SOURCE");
}

fn azure(job: &mut Job, variables: &Variables<'_>) {
    let get = |name: &str| variables.get(name).map(str::to_owned);
    // Azure sets the number of a GitHub pull request where it differs from
    // the id it gives the pull request itself.
    let number = variables
        .get("SYSTEM_PULLREQUEST_PULLREQUESTNUMBER")
        .or_else(|| variables.get("SYSTEM_PULLREQUEST_PULLREQUESTID"));
    let target = variables
        .get("SYSTEM_PULLREQUEST_TARGETBRANCH")
        .map(|branch| {
            branch
                .strip_prefix("refs/heads/")
                .unwrap_or(branch)
                .to_owned()
        });
    let fork = variables
        .get("SYSTEM_PULLREQUEST_ISFORK")
        .and_then(|fork| {
            [("true", true), ("false", false)]
                .into_iter()
                .find(|(written, _)| fork.eq_ignore_ascii_case(written))
        })
        .map(|(_, fork)| fork);
    job.repository = get("BUILD_REPOSITORY_NAME");
    job.reference = get("BUILD_SOURCEBRANCH");
    job.commit = get("BUILD_SOURCEVERSION");
    if variables.get("BUILD_REASON") == Some("PullRequest") {
        job.pull_request = pull(number, target, fork);
    }
    job.url = match (
        variables.get("SYSTEM_COLLECTIONURI"),
        variables.get("SYSTEM_TEAMPROJECT"),
        variables.get("BUILD_BUILDID"),
    ) {
        (Some(collection), Some(project), Some(build)) => Some(format!(
            "{collection}{}/_build/results?buildId={build}",
            percent::encode(project.as_bytes(), Kept::UNRESERVED)
        )),
        _ => None,
    };
    job.pipeline = get("BUILD_DEFINITIONNAME");
    job.run_id = get("BUILD_BUILDID");
    job.run_attempt = attempt(variables.get("SYSTEM_JOBATTEMPT"));
    job.event_name = get("BUILD_REASON");
}

/// Jenkins: the repository is the path its remote's URL names on its
/// forge, read as git reads a remote, a GitLab project's whole path as
/// GitLab CI names it, or none where the URL names none or where what it
/// names holds an `@`, a `?` or a `#`, as a token there would; the ref is the
/// tag a build builds, else the branch a pull request comes from, else the
/// branch; the pipeline is the job.
fn jenkins(job: &mut Job, variables: &Variables<'_>) {
    let get = |name: &str| variables.get(name).map(str::to_owned);
    let branch = variables
        .get("CHANGE_BRANCH")
        .or_else(|| variables.get("BRANCH_NAME"));
    // A multibranch build of a pull request from a fork names the fork's
    // owner here; what leaves it unset does not say.
    let fork = variables.get("CHANGE_FORK").map(|_| true);
    // A remote's URL may carry a token, `https://user:token@host/…`, so
    // only the path `Remote` reads of it is kept: a URL it reads no
    // repository of is never the repository as it is written. A token may
    // ride in what is read as the path too, in a query,
    // `…/app.git?private_token=…`, or before the host of a remote written
    // as scp writes one, `user:token@host:acme/app`, so a path that holds
    // an `@`, a `?` or a `#`, which no forge names a repository with, is
    // none.
    job.repository = variables
        .get("GIT_URL")
        .and_then(Remote::read)
        .map(|remote| remote.path().to_owned())
        .filter(|path| !path.contains(['@', '?', '#']));
    job.reference = match (variables.get("TAG_NAME"), branch) {
        (Some(tag), _) => Some(format!("refs/tags/{tag}")),
        (None, Some(branch)) => Some(format!("refs/heads/{branch}")),
        (None, None) => None,
    };
    job.commit = get("GIT_COMMIT");
    job.pull_request = pull(variables.get("CHANGE_ID"), get("CHANGE_TARGET"), fork);
    job.url = get("BUILD_URL");
    job.pipeline = get("JOB_NAME");
    job.run_id = get("BUILD_NUMBER");
}

/// The ref of the tag `tag` names, or else of the branch `branch` names.
fn reference(variables: &Variables<'_>, tag: &str, branch: &str) -> Option<String> {
    match (variables.get(tag), variables.get(branch)) {
        (Some(tag), _) => Some(format!("refs/tags/{tag}")),
        (None, Some(branch)) => Some(format!("refs/heads/{branch}")),
        (None, None) => None,
    }
}

/// `<first>/<second>`, where both are set.
fn joined(variables: &Variables<'_>, first: &str, second: &str) -> Option<String> {
    variables
        .get(first)
        .zip(variables.get(second))
        .map(|(first, second)| format!("{first}/{second}"))
}

/// The pull request numbered `written`, where it is one: a whole number
/// from 1, in digits alone, with no zero before it.
fn pull(written: Option<&str>, target: Option<String>, fork: Option<bool>) -> Option<PullRequest> {
    let written = written?;
    if written.starts_with('0') || !written.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = written
        .parse()
        .ok()
        .filter(|number| *number <= MOST_NUMBER)?;
    Some(PullRequest {
        number,
        target,
        fork,
    })
}

/// A count `written` in digits alone, with no zero before it but the one
/// that is 0, up to [`MOST_NUMBER`].
fn count(written: Option<&str>) -> Option<u64> {
    let written = written?;
    if (written.starts_with('0') && written != "0")
        || !written.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    written.parse().ok().filter(|count| *count <= MOST_NUMBER)
}

/// The attempt a CI counts from 1.
fn attempt(written: Option<&str>) -> Option<u64> {
    count(written).filter(|attempt| *attempt >= 1)
}

/// The attempt of a CI that counts the retries from 0: one more than
/// their count.
fn retried(written: Option<&str>) -> Option<u64> {
    count(written)
        .and_then(|retries| retries.checked_add(1))
        .filter(|attempt| *attempt <= MOST_NUMBER)
}

/// Whether the pull request of an event comes from a fork, where the event
/// says: an event that names no head repository does not.
fn forked(pull: &Value) -> Option<bool> {
    let head = at(pull, &["head", "repo"])?;
    let base = at(pull, &["base", "repo"]);
    Some(match (full_name(head), base.and_then(full_name)) {
        (Some(head), Some(base)) => head != base,
        _ => true,
    })
}

/// The name of a repository of an event, as `owner/name`.
fn full_name(repository: &Value) -> Option<&str> {
    repository.get("full_name").and_then(Value::as_str)
}

/// The value at `path` below `value`, where there is one.
fn at<'v>(value: &'v Value, path: &[&str]) -> Option<&'v Value> {
    path.iter().try_fold(value, |value, name| value.get(name))
}

/// A text of an event, where it is one and is not empty.
fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests;
