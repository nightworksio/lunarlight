//! A check of a commit come to stand elsewhere: a check run, a commit
//! status, or a check suite.

use jiff::Timestamp;
use serde::Deserialize;

use super::latest;
use super::told::{Told, sourced, told};
use crate::account::{Account, HubUser};
use crate::answer::json;
use crate::api::Forge;
use crate::check::{Check, HubRun, HubStatus};
use crate::error::Error;
use crate::info::{HubInfo, RepositoryInfo};
use crate::runs::{CheckSuite, HubSuite};

/// The most branches GitHub names in a `status` event: "The array includes a
/// maximum of 10 branches", as its documentation of the event says
/// (<https://docs.github.com/en/webhooks/webhook-events-and-payloads#status>).
pub const MOST_GITHUB_STATUS_BRANCHES: usize = 10;

/// The event GitHub names a check run's by.
pub(super) const RUN: &str = "check_run";

/// A check's event: GitHub's `check_run`, and GitHub's and Gitea's `status`,
/// which the check's [`kind`](Check::kind) tells apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckEvent {
    source: RepositoryInfo,
    told: Told,
    check: Check,
    sha: String,
    changed: Option<Timestamp>,
    branches: Option<Vec<String>>,
}

told!(CheckEvent);
sourced!(CheckEvent);

impl CheckEvent {
    /// The check, as it is after the event.
    #[must_use]
    pub const fn check(&self) -> &Check {
        &self.check
    }

    /// The commit it checks.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// When it came to stand so, where the forge says: when a check run
    /// ended, or before that began, and when a status was set.
    #[must_use]
    pub const fn changed(&self) -> Option<Timestamp> {
        self.changed
    }

    /// The branches the commit is on, as GitHub's `status` event names them:
    /// none of them where it is on no branch, and nothing where the forge
    /// did not say, as no check run's event does. The commit may be behind
    /// the head of each.
    #[must_use]
    pub fn branches(&self) -> Option<&[String]> {
        self.branches.as_deref()
    }

    /// Whether the commit may be on more branches than
    /// [`branches`](Self::branches) names, as GitHub names at most
    /// [`MOST_GITHUB_STATUS_BRANCHES`] and says nothing of the rest: a
    /// caller that looks for one branch and does not find it does not know.
    #[must_use]
    pub fn branches_cut_short(&self) -> bool {
        self.branches()
            .is_some_and(|branches| branches.len() >= MOST_GITHUB_STATUS_BRANCHES)
    }
}

/// A check suite's event, GitHub's `check_suite`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckSuiteEvent {
    source: RepositoryInfo,
    told: Told,
    suite: CheckSuite,
}

told!(CheckSuiteEvent);
sourced!(CheckSuiteEvent);

impl CheckSuiteEvent {
    /// The check suite, as it is after the event.
    #[must_use]
    pub const fn suite(&self) -> &CheckSuite {
        &self.suite
    }
}

/// What a check run's event names of it beside the check.
#[derive(Deserialize)]
struct HubRan {
    head_sha: String,
    completed_at: Option<String>,
    started_at: Option<String>,
}

/// A check run's event, as GitHub sends it, the run read as `T`.
#[derive(Deserialize)]
struct RunEvent<T> {
    action: String,
    check_run: T,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// A branch a commit is on, as a status's event names one.
#[derive(Deserialize)]
struct HubBranch {
    name: String,
}

/// What a commit status's event says beside the status, which is the event
/// itself.
#[derive(Deserialize)]
struct StatusEvent {
    sha: String,
    updated_at: Option<String>,
    created_at: Option<String>,
    branches: Option<Vec<HubBranch>>,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// A check suite's event, as GitHub sends it.
#[derive(Deserialize)]
struct SuiteEvent {
    action: String,
    check_suite: HubSuite,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// The check event `forge` sent as `body`, named `name`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, name: &str, body: &[u8]) -> Result<CheckEvent, Error> {
    if name == RUN {
        let of: RunEvent<HubRan> = json(body)?;
        let event: RunEvent<HubRun> = json(body)?;
        return Ok(CheckEvent {
            source: event.repository.read(forge),
            told: Told {
                said: event.action,
                actor: event.sender.map(Account::from),
            },
            check: event.check_run.read(),
            changed: latest([of.check_run.completed_at, of.check_run.started_at])?,
            sha: of.check_run.head_sha,
            branches: None,
        });
    }
    let event: StatusEvent = json(body)?;
    let status: HubStatus = json(body)?;
    Ok(CheckEvent {
        source: event.repository.read(forge),
        told: Told {
            said: String::new(),
            actor: event.sender.map(Account::from),
        },
        check: status.read(forge),
        changed: latest([event.updated_at, event.created_at])?,
        sha: event.sha,
        branches: event
            .branches
            .map(|branches| branches.into_iter().map(|branch| branch.name).collect()),
    })
}

/// The check suite event GitHub sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn suite(forge: Forge, body: &[u8]) -> Result<CheckSuiteEvent, Error> {
    let event: SuiteEvent = json(body)?;
    Ok(CheckSuiteEvent {
        source: event.repository.read(forge),
        told: Told {
            said: event.action,
            actor: event.sender.map(Account::from),
        },
        suite: event.check_suite.read()?,
    })
}
