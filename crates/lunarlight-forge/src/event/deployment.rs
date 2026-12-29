//! A deployment made, or come to stand elsewhere.

use jiff::Timestamp;
use serde::Deserialize;

use super::told::{Told, sourced, told};
use crate::account::{Account, HubUser, LabUser};
use crate::answer::json;
use crate::api::Forge;
use crate::deployment::{
    Deployment, DeploymentState, DeploymentStatus, HubDeployment, HubStatus, LabHooked,
};
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};

/// A deployment event: GitHub's `deployment`, which says one was made, and
/// `deployment_status`, which says what it came to, and GitLab's `Deployment
/// Hook`, which says both. Forgejo has no deployments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploymentEvent {
    source: RepositoryInfo,
    told: Told,
    deployment: Deployment,
    status: Option<DeploymentStatus>,
}

told!(DeploymentEvent);
sourced!(DeploymentEvent);

impl DeploymentEvent {
    /// The deployment. GitLab's hook names it with where it stands, and not
    /// when it was made.
    #[must_use]
    pub const fn deployment(&self) -> &Deployment {
        &self.deployment
    }

    /// The status it was given, on GitHub, where the event is of one.
    #[must_use]
    pub const fn status(&self) -> Option<&DeploymentStatus> {
        self.status.as_ref()
    }

    /// Where it came to stand: GitHub's status of it, and GitLab's own. None
    /// where GitHub says it was made. An approval GitLab tells, `approved` or
    /// `rejected`, is [`DeploymentState::Other`], as it moves nothing yet.
    #[must_use]
    pub fn state(&self) -> Option<DeploymentState> {
        self.status
            .as_ref()
            .map(DeploymentStatus::state)
            .or_else(|| self.deployment.state())
    }

    /// When it came to stand so, or was made, where the forge says.
    #[must_use]
    pub fn changed(&self) -> Option<Timestamp> {
        let status = self.status.as_ref().and_then(DeploymentStatus::created);
        status.or_else(|| self.deployment.updated())
    }
}

/// A deployment event, as GitHub sends either of its two.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    deployment: HubDeployment,
    deployment_status: Option<HubStatus>,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// What GitLab's `Deployment Hook` says beside the deployment.
#[derive(Deserialize)]
struct LabEvent {
    status: String,
    project: LabInfo,
    user: Option<LabUser>,
    /// Who approved it or rejected it, where the event is of that.
    approver: Option<LabUser>,
}

/// The deployment event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<DeploymentEvent, Error> {
    if forge == Forge::GitLab {
        let event: LabEvent = json(body)?;
        let deployment: LabHooked = json(body)?;
        return Ok(DeploymentEvent {
            source: event.project.read(),
            told: Told {
                said: event.status,
                actor: event.approver.or(event.user).map(Account::from),
            },
            deployment: deployment.read()?,
            status: None,
        });
    }
    let event: HubEvent = json(body)?;
    Ok(DeploymentEvent {
        source: event.repository.read(forge),
        told: Told {
            said: event.action,
            actor: event.sender.map(Account::from),
        },
        deployment: event.deployment.read()?,
        status: event.deployment_status.map(HubStatus::read).transpose()?,
    })
}
