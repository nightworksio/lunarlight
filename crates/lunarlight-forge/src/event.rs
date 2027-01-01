//! A forge's webhook deliveries: which forge sent one and which event it
//! is, told by its headers, and its push, release, pull request, workflow
//! run or issue read from its body into one model, whichever forge wrote
//! it; its milestones, deployments, security alerts, checks, reviews and
//! comments alike; and what an owner's references, packages, repositories and app
//! installations came to, on the forges that say so.
//!
//! Whether the delivery came from the forge is not told here. That is
//! `lunarlight-webhook`'s to verify, by the forge's scheme in its catalogue
//! and the forge's key, and a delivery is read only once it is verified:
//!
//! ```text
//! let delivery = Delivery::from_headers(&headers)?;
//! let scheme = match delivery.forge() {
//!     Forge::GitHub => &vendors::GITHUB,
//!     // A hook made with GitLab's older secret token, not a signing token.
//!     Forge::GitLab if secret_token => &vendors::GITLAB_TOKEN,
//!     Forge::GitLab => &vendors::GITLAB,
//!     _ => &vendors::FORGEJO_GITEA,
//! };
//! verify(&verifier, scheme, &headers, &body, &keys, &clock).await?;
//! let event = delivery.read(&body)?;
//! ```
//!
//! The forge a header names is only a claim until the signature under that
//! forge's key holds, which is why the scheme is chosen by it and the body
//! read after. Which of GitLab's two schemes a hook has is the caller's own
//! setting and never told from a header: the secret token signs nothing, so
//! a sender that could choose it would choose the weaker. A caller that
//! takes deliveries of one forge alone names it with
//! [`Delivery::from_forge`], and reads no other forge's headers.

mod alert;
mod check;
mod comment;
mod deployment;
mod issue;
mod milestone;
mod owner;
mod pull;
mod push;
mod queue;
mod release;
mod review;
mod run;
mod told;

use jiff::Timestamp;
use lunarlight_http::{Headers, TooLong};

use crate::account::Account;
use crate::answer::{Counted, hook_at, json};
use crate::api::Forge;
use crate::error::{Error, Kind};

pub use alert::{AlertAction, AlertEvent};
pub use check::{CheckEvent, CheckSuiteEvent, GITHUB_MOST_STATUS_BRANCHES};
pub use comment::{CommentAction, CommentEvent, CommentOn};
pub use deployment::DeploymentEvent;
pub use issue::{IssueAction, IssueEvent};
pub use milestone::MilestoneEvent;
pub use owner::{CreateEvent, InstallationRepositoriesEvent, PackageEvent, RepositoryEvent};
pub use pull::{PullAction, PullEvent};
pub use push::{Push, PushedCommit};
pub use queue::MergeGroupEvent;
pub use release::{ReleaseAction, ReleaseEvent};
pub use review::{ReviewAction, ReviewEvent};
pub use run::WorkflowRun;

/// The most bytes of a delivery's body read, where the caller sets no
/// other: GitHub delivers no payload larger than 25 MB, and the other
/// forges send less.
pub const MOST_EVENT_BYTES: usize = 25 << 20;

/// The most commits of a push read, where the caller sets no other: the
/// most a GitHub push event lists, which is the most any forge lists.
pub const MOST_PUSHED: usize = 2_048;

/// The most commits GitHub lists in a push, where the caller sets no
/// other: "The array includes a maximum of 2048 commits", as GitHub's
/// documentation of the `push` event says
/// (<https://docs.github.com/en/webhooks/webhook-events-and-payloads#push>).
/// GitHub says nothing of how many were pushed, so a push that lists this
/// many may have been cut short. The 20 its REST API's timeline of events
/// lists is that API's, not a delivery's.
pub const GITHUB_PUSHED: usize = 2_048;

/// The header GitHub names a delivery's event in.
const GITHUB_EVENT: &str = "x-github-event";
/// The header GitLab names a delivery's event in.
const GITLAB_EVENT: &str = "x-gitlab-event";
/// The header Forgejo names a delivery's event in.
const FORGEJO_EVENT: &str = "x-forgejo-event";
/// The header Gitea names a delivery's event in, which Forgejo sends too.
const GITEA_EVENT: &str = "x-gitea-event";

/// The headers a delivery's event is named in, in the order they are read,
/// each with the forge that sends it. Forgejo sends Gitea's header beside
/// its own, and both send GitHub's as well, so the one only Forgejo sends
/// is read first and GitHub's, which the others copy, last.
const NAMED: [(&str, Forge); 4] = [
    (FORGEJO_EVENT, Forge::Forgejo),
    (GITEA_EVENT, Forge::Forgejo),
    (GITLAB_EVENT, Forge::GitLab),
    (GITHUB_EVENT, Forge::GitHub),
];

/// What a forge's event names say Forgejo's workflow runs by, before the
/// run's status, such as `workflow_run_failure`: one name for each status
/// in newer releases, and one for each way a run ends in older ones.
const FORGEJO_RUNS: [&str; 2] = ["workflow_run_", "action_run_"];

/// Which of the events read here a delivery is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EventKind {
    /// Commits or a tag pushed, or a branch or a tag made or removed by a
    /// push: GitHub's, Forgejo's and Gitea's `push`, and GitLab's `Push
    /// Hook` and `Tag Push Hook` alike, the reference telling a branch from
    /// a tag.
    Push,
    /// A release published, edited or deleted: `release`, and GitLab's
    /// `Release Hook`.
    Release,
    /// A pull request opened, pushed to, closed or merged: `pull_request`,
    /// and GitLab's `Merge Request Hook`. GitLab tells an approval as one of
    /// a merge request's actions, `approved`, and that one is read as the
    /// [`Event::Review`] it is.
    PullRequest,
    /// A CI run requested, started or ended: GitHub's and Gitea's
    /// `workflow_run`, Forgejo's `workflow_run_*` and `action_run_*`, and
    /// GitLab's `Pipeline Hook`.
    WorkflowRun,
    /// An issue opened, edited, closed, reopened or deleted: `issues`, and
    /// GitLab's `Issue Hook` and `Confidential Issue Hook` alike, the issue
    /// telling whether it is confidential.
    Issue,
    /// A branch or a tag made: GitHub's, Forgejo's and Gitea's `create`,
    /// which says so beside the push. GitLab sends the push alone.
    Create,
    /// A package's version published, changed or deleted: GitHub's
    /// `package` and `registry_package`, and Forgejo's and Gitea's
    /// `package`.
    Package,
    /// A repository made, deleted or changed: GitHub's, Forgejo's and
    /// Gitea's `repository`.
    Repository,
    /// An app's installation given repositories or losing them: GitHub's
    /// `installation_repositories`.
    InstallationRepositories,
    /// A milestone opened, edited, closed or deleted: GitHub's `milestone`,
    /// and GitLab's `Milestone Hook`.
    Milestone,
    /// A deployment made, or come to stand elsewhere: GitHub's `deployment`
    /// and `deployment_status`, and GitLab's `Deployment Hook`.
    Deployment,
    /// A security alert raised, closed or raised again: GitHub's
    /// `code_scanning_alert`, `dependabot_alert` and
    /// `secret_scanning_alert`, and GitLab's `Vulnerability Hook`.
    Alert,
    /// A check run or a commit status come to stand elsewhere: GitHub's
    /// `check_run`, and GitHub's and Gitea's `status`.
    Check,
    /// A check suite asked for or ended: GitHub's `check_suite`.
    CheckSuite,
    /// A pull request reviewed: GitHub's `pull_request_review`, and
    /// Forgejo's and Gitea's `pull_request_approved`,
    /// `pull_request_rejected` and `pull_request_comment`.
    Review,
    /// A comment written, edited or deleted: GitHub's, Forgejo's and Gitea's
    /// `issue_comment`, GitHub's `pull_request_review_comment` and
    /// `commit_comment`, and GitLab's `Note Hook` and `Confidential Note
    /// Hook` alike, the event telling whether it is confidential.
    Comment,
    /// The checks of a merge queue's group asked for: GitHub's
    /// `merge_group`.
    MergeGroup,
    /// Any other event, which is not read.
    Other,
}

impl EventKind {
    /// Every kind, in this order.
    pub const ALL: [Self; 18] = [
        Self::Push,
        Self::Release,
        Self::PullRequest,
        Self::WorkflowRun,
        Self::Issue,
        Self::Create,
        Self::Package,
        Self::Repository,
        Self::InstallationRepositories,
        Self::Milestone,
        Self::Deployment,
        Self::Alert,
        Self::Check,
        Self::CheckSuite,
        Self::Review,
        Self::Comment,
        Self::MergeGroup,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Release => "release",
            Self::PullRequest => "pull_request",
            Self::WorkflowRun => "workflow_run",
            Self::Issue => "issue",
            Self::Create => "create",
            Self::Package => "package",
            Self::Repository => "repository",
            Self::InstallationRepositories => "installation_repositories",
            Self::Milestone => "milestone",
            Self::Deployment => "deployment",
            Self::Alert => "alert",
            Self::Check => "check",
            Self::CheckSuite => "check_suite",
            Self::Review => "review",
            Self::Comment => "comment",
            Self::MergeGroup => "merge_group",
            Self::Other => "other",
        }
    }

    /// The kind of the event `forge` names `name`.
    fn named(forge: Forge, name: &str) -> Self {
        match (forge, name) {
            (Forge::GitLab, "Push Hook" | "Tag Push Hook")
            | (Forge::GitHub | Forge::Forgejo, "push") => Self::Push,
            (Forge::GitLab, "Release Hook") | (Forge::GitHub | Forge::Forgejo, "release") => {
                Self::Release
            }
            (Forge::GitLab, "Merge Request Hook")
            | (Forge::GitHub | Forge::Forgejo, "pull_request") => Self::PullRequest,
            (Forge::GitLab, "Pipeline Hook") | (Forge::GitHub | Forge::Forgejo, "workflow_run") => {
                Self::WorkflowRun
            }
            (Forge::GitLab, "Issue Hook" | "Confidential Issue Hook")
            | (Forge::GitHub | Forge::Forgejo, "issues") => Self::Issue,
            (Forge::GitHub | Forge::Forgejo, "create") => Self::Create,
            (Forge::GitHub, "package" | "registry_package") | (Forge::Forgejo, "package") => {
                Self::Package
            }
            (Forge::GitHub | Forge::Forgejo, "repository") => Self::Repository,
            (Forge::GitHub, "installation_repositories") => Self::InstallationRepositories,
            (Forge::Forgejo, _) if forgejo_run(name) => Self::WorkflowRun,
            _ => Self::of_the_rest(forge, name),
        }
    }

    /// The kind of the event `forge` names `name`, where it is of what a
    /// repository says of its code and its people.
    fn of_the_rest(forge: Forge, name: &str) -> Self {
        match (forge, name) {
            (Forge::GitLab, "Milestone Hook") | (Forge::GitHub, "milestone") => Self::Milestone,
            (Forge::GitLab, "Deployment Hook")
            | (Forge::GitHub, "deployment" | "deployment_status") => Self::Deployment,
            (Forge::GitLab, "Vulnerability Hook")
            | (Forge::GitHub, alert::CODE | alert::DEPENDENCY | alert::SECRET) => Self::Alert,
            (Forge::GitHub, check::RUN) | (Forge::GitHub | Forge::Forgejo, "status") => Self::Check,
            (Forge::GitHub, "check_suite") => Self::CheckSuite,
            (Forge::GitHub, review::REVIEW)
            | (Forge::Forgejo, review::APPROVED | review::REJECTED | review::COMMENTED) => {
                Self::Review
            }
            (Forge::GitLab, "Note Hook" | comment::CONFIDENTIAL)
            | (Forge::GitHub | Forge::Forgejo, "issue_comment")
            | (Forge::GitHub, "pull_request_review_comment" | "commit_comment") => Self::Comment,
            (Forge::GitHub, "merge_group") => Self::MergeGroup,
            _ => Self::Other,
        }
    }
}

/// Whether Forgejo names a run's event `name`: one of [`FORGEJO_RUNS`]
/// followed by a status.
fn forgejo_run(name: &str) -> bool {
    FORGEJO_RUNS.iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|status| !status.is_empty())
    })
}

/// How much of a delivery is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventLimits {
    bytes: usize,
    commits: usize,
    github_pushed: usize,
}

/// [`MOST_EVENT_BYTES`], [`MOST_PUSHED`] and [`GITHUB_PUSHED`].
impl Default for EventLimits {
    fn default() -> Self {
        Self::new()
    }
}

impl EventLimits {
    /// The reader's own limits: [`MOST_EVENT_BYTES`] of a body, and
    /// [`MOST_PUSHED`] of a push's commits, a GitHub push of
    /// [`GITHUB_PUSHED`] commits taken as cut short.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: MOST_EVENT_BYTES,
            commits: MOST_PUSHED,
            github_pushed: GITHUB_PUSHED,
        }
    }

    /// The same limits, reading at most `bytes` of a body.
    #[must_use]
    pub const fn bytes(self, bytes: usize) -> Self {
        Self { bytes, ..self }
    }

    /// The same limits, reading at most `commits` of a push's commits, and
    /// at least one. A push that lists more is cut short.
    #[must_use]
    pub fn commits(self, commits: usize) -> Self {
        Self {
            commits: commits.max(1),
            ..self
        }
    }

    /// The same limits, taking a GitHub push that lists `commits` or more
    /// as cut short, at least one: as many as GitHub lists at most.
    #[must_use]
    pub fn github_pushed(self, commits: usize) -> Self {
        Self {
            github_pushed: commits.max(1),
            ..self
        }
    }

    /// The most bytes of a body read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most commits of a push read.
    #[must_use]
    pub const fn most_commits(self) -> usize {
        self.commits
    }

    /// How many commits a GitHub push lists at most.
    #[must_use]
    pub const fn most_github_pushed(self) -> usize {
        self.github_pushed
    }
}

/// A webhook delivery, as its headers name it: the forge that sent it and
/// its event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    forge: Forge,
    name: String,
    kind: EventKind,
}

impl Delivery {
    /// The delivery `headers` name: by the first of `X-Forgejo-Event`,
    /// `X-Gitea-Event`, `X-Gitlab-Event` and `X-GitHub-Event` they carry
    /// with a value, in any case. Forgejo sends the first two and GitHub's,
    /// and Gitea the second and GitHub's, so each is told by the one only
    /// it sends; Gitea is read as Forgejo, whose API and payloads are
    /// Gitea's. Where a header is sent twice, its first value is read.
    ///
    /// # Errors
    ///
    /// [`Kind::NotAnEvent`] where they carry none of them.
    pub fn from_headers(headers: &Headers) -> Result<Self, Error> {
        NAMED
            .iter()
            .find_map(|&(header, forge)| Self::named(forge, headers, header))
            .ok_or_else(|| Error::new(Kind::NotAnEvent))
    }

    /// The delivery `headers` name, read as `forge`'s alone: by its own
    /// header, and on Forgejo by `X-Forgejo-Event` or else
    /// `X-Gitea-Event`.
    ///
    /// # Errors
    ///
    /// [`Kind::NotAnEvent`] where they carry none of them.
    pub fn from_forge(forge: Forge, headers: &Headers) -> Result<Self, Error> {
        NAMED
            .iter()
            .filter(|&&(_, sender)| sender == forge)
            .find_map(|&(header, _)| Self::named(forge, headers, header))
            .ok_or_else(|| Error::new(Kind::NotAnEvent))
    }

    /// The delivery of `forge` whose event `header` of `headers` names,
    /// where it carries one.
    fn named(forge: Forge, headers: &Headers, header: &str) -> Option<Self> {
        let value = headers.get(header)?.expose();
        let name = value.as_str();
        (!name.is_empty()).then(|| Self {
            forge,
            name: name.to_owned(),
            kind: EventKind::named(forge, name),
        })
    }

    /// The forge that sent it, by the header that named its event.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.forge
    }

    /// Its event's name, as the forge wrote it: `push`, `Tag Push Hook`,
    /// `workflow_run_success`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Which of the events read here it is.
    #[must_use]
    pub const fn kind(&self) -> EventKind {
        self.kind
    }

    /// Its `body` read as its event, within [`EventLimits::new`].
    ///
    /// # Errors
    ///
    /// As [`read_within`](Self::read_within) says.
    pub fn read(&self, body: &[u8]) -> Result<Event, Error> {
        self.read_within(body, &EventLimits::new())
    }

    /// Its `body` read as its event, within `limits`: [`Event::Other`],
    /// its body unread, where it is of none read here.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLong`] where the body is longer than `limits` reads, and
    /// [`Kind::Malformed`] where it is not the JSON its event is.
    pub fn read_within(&self, body: &[u8], limits: &EventLimits) -> Result<Event, Error> {
        let forge = self.forge;
        let within = || {
            if body.len() > limits.bytes {
                return Err(Error::from(TooLong::new(limits.bytes)));
            }
            Ok(body)
        };
        match self.kind {
            EventKind::Push => Ok(Event::Push(push::read(forge, within()?, limits)?)),
            EventKind::Release => Ok(Event::Release(release::read(forge, within()?)?)),
            EventKind::PullRequest => pull::read(forge, within()?),
            EventKind::WorkflowRun => {
                Ok(Event::WorkflowRun(run::read(forge, &self.name, within()?)?))
            }
            EventKind::Issue => Ok(Event::Issue(issue::read(forge, within()?)?)),
            EventKind::Create => Ok(Event::Create(owner::create(forge, within()?)?)),
            EventKind::Package => Ok(Event::Package(owner::package(forge, within()?)?)),
            EventKind::Repository => Ok(Event::Repository(owner::repository(forge, within()?)?)),
            EventKind::InstallationRepositories => Ok(Event::InstallationRepositories(
                owner::installed(within()?)?,
            )),
            EventKind::Milestone => Ok(Event::Milestone(milestone::read(forge, within()?)?)),
            EventKind::Deployment => Ok(Event::Deployment(deployment::read(forge, within()?)?)),
            EventKind::Alert => Ok(Event::Alert(alert::read(forge, &self.name, within()?)?)),
            EventKind::Check => Ok(Event::Check(check::read(forge, &self.name, within()?)?)),
            EventKind::CheckSuite => Ok(Event::CheckSuite(check::suite(forge, within()?)?)),
            EventKind::Review => Ok(Event::Review(review::read(forge, &self.name, within()?)?)),
            EventKind::Comment => Ok(Event::Comment(comment::read(forge, &self.name, within()?)?)),
            EventKind::MergeGroup => Ok(Event::MergeGroup(queue::read(forge, within()?)?)),
            EventKind::Other => Ok(Event::Other),
        }
    }
}

/// A delivery's event, read into one model whichever forge wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// Commits or a tag pushed.
    Push(Push),
    /// A release published, edited or deleted.
    Release(ReleaseEvent),
    /// A pull request opened, pushed to, closed or merged.
    PullRequest(PullEvent),
    /// A CI run requested, started or ended.
    WorkflowRun(WorkflowRun),
    /// An issue opened, edited, closed, reopened or deleted.
    Issue(IssueEvent),
    /// A branch or a tag made.
    Create(CreateEvent),
    /// A package's version published, changed or deleted.
    Package(PackageEvent),
    /// A repository made, deleted or changed.
    Repository(RepositoryEvent),
    /// An app's installation given repositories or losing them.
    InstallationRepositories(InstallationRepositoriesEvent),
    /// A milestone opened, edited, closed or deleted.
    Milestone(MilestoneEvent),
    /// A deployment made, or come to stand elsewhere.
    Deployment(DeploymentEvent),
    /// A security alert raised, closed or raised again.
    Alert(AlertEvent),
    /// A check run or a commit status come to stand elsewhere.
    Check(CheckEvent),
    /// A check suite asked for or ended.
    CheckSuite(CheckSuiteEvent),
    /// A pull request reviewed.
    Review(ReviewEvent),
    /// A comment written, edited or deleted.
    Comment(CommentEvent),
    /// The checks of a merge queue's group asked for.
    MergeGroup(MergeGroupEvent),
    /// An event not read here, of the [`EventKind::Other`] kind.
    Other,
}

/// The moment the first of `written` that names one writes: a forge written
/// in Go writes a time it has none of as the first there is, or as the first
/// of 1970, and neither is when anything of a forge happened.
///
/// # Errors
///
/// [`Kind::Malformed`] where one before it, or it, is no time.
fn latest<const N: usize>(written: [Option<String>; N]) -> Result<Option<Timestamp>, Error> {
    for text in written.into_iter().flatten() {
        let moment = hook_at(&text)?;
        if moment > Timestamp::UNIX_EPOCH {
            return Ok(Some(moment));
        }
    }
    Ok(None)
}

/// Whether `acted`, the account GitLab's hook says acted, is its `author`,
/// whom the hook names by an id alone.
fn wrote(acted: &Account, author: Option<Counted>) -> bool {
    author.is_some_and(|Counted(author)| acted.id() == Some(author))
}

/// `body` read as GitLab writes its `L` where `forge` is GitLab, and as
/// GitHub, Forgejo and Gitea write their `H` otherwise, made into what is
/// read by `lab` or `hub`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not, or where what it says cannot be
/// read.
fn either<H, L, T>(
    forge: Forge,
    body: &[u8],
    hub: impl FnOnce(H) -> Result<T, Error>,
    lab: impl FnOnce(L) -> Result<T, Error>,
) -> Result<T, Error>
where
    H: serde::de::DeserializeOwned,
    L: serde::de::DeserializeOwned,
{
    match forge {
        Forge::GitLab => lab(json(body)?),
        Forge::GitHub | Forge::Forgejo => hub(json(body)?),
    }
}

#[cfg(test)]
mod tests;
