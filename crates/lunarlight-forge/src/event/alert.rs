//! A security alert raised, closed or raised again.

use serde::Deserialize;

use super::told::{Told, told};
use crate::account::{Account, HubUser};
use crate::alert::{Alert, AlertTool, HubAlert, LabHooked};
use crate::answer::{Counted, json};
use crate::api::Forge;
use crate::error::Error;
use crate::info::{HubInfo, RepositoryInfo};

/// The event GitHub names a code scanning alert's by.
pub(super) const CODE: &str = "code_scanning_alert";

/// The event GitHub names a Dependabot alert's by.
pub(super) const DEPENDENCY: &str = "dependabot_alert";

/// The event GitHub names a secret scanning alert's by.
pub(super) const SECRET: &str = "secret_scanning_alert";

/// What an alert event did, as GitHub's actions are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AlertAction {
    /// Raised it: `created`.
    Raised,
    /// Closed it, which its [`state`](Alert::state) says how: `fixed`,
    /// `dismissed`, `auto_dismissed`, `closed_by_user` and `resolved`.
    Closed,
    /// Raised it again: `reopened`, `reopened_by_user`, `auto_reopened` and
    /// `reintroduced`.
    Reopened,
    /// Anything else, such as one assigned or a secret leaked in public,
    /// which the event's [`said`](AlertEvent::said) names; and every event
    /// of GitLab's, whose hook says no more than what the alert is.
    Other,
}

impl AlertAction {
    /// Every one, in this order.
    pub const ALL: [Self; 4] = [Self::Raised, Self::Closed, Self::Reopened, Self::Other];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raised => "raised",
            Self::Closed => "closed",
            Self::Reopened => "reopened",
            Self::Other => "other",
        }
    }

    /// The action GitHub names `said`.
    fn named(said: &str) -> Self {
        match said {
            "created" => Self::Raised,
            "fixed" | "dismissed" | "auto_dismissed" | "closed_by_user" | "resolved" => {
                Self::Closed
            }
            "reopened" | "reopened_by_user" | "auto_reopened" | "reintroduced" => Self::Reopened,
            _ => Self::Other,
        }
    }
}

/// A security alert's event: GitHub's `code_scanning_alert`,
/// `dependabot_alert` and `secret_scanning_alert`, which the alert's
/// [`tool`](Alert::tool) tells apart, and GitLab's `Vulnerability Hook`.
///
/// What a secret scanning alert found is never read of it, whatever GitHub
/// sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertEvent {
    source: Option<RepositoryInfo>,
    project: Option<u64>,
    told: Told,
    action: AlertAction,
    alert: Alert,
}

told!(AlertEvent);

impl AlertEvent {
    /// The repository it was raised in, as GitHub describes it. GitLab's
    /// hook names the project by its number alone, as
    /// [`project`](Self::project) answers.
    #[must_use]
    pub const fn source(&self) -> Option<&RepositoryInfo> {
        self.source.as_ref()
    }

    /// The number of the GitLab project it was raised in, which
    /// [`Api::project`](crate::Api::project) names it by.
    #[must_use]
    pub const fn project(&self) -> Option<u64> {
        self.project
    }

    /// What it did to the alert.
    #[must_use]
    pub const fn action(&self) -> AlertAction {
        self.action
    }

    /// The alert, as it is after the event.
    #[must_use]
    pub const fn alert(&self) -> &Alert {
        &self.alert
    }
}

/// An alert's event, as GitHub sends each of its three.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    alert: HubAlert,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// The project GitLab's `Vulnerability Hook` names beside the alert.
#[derive(Deserialize)]
struct LabProject {
    project_id: Option<Counted>,
}

/// A vulnerability event, as GitLab's `Vulnerability Hook` sends it.
#[derive(Deserialize)]
struct LabEvent<T> {
    object_attributes: T,
}

/// The alert event `forge` sent as `body`, named `name`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, name: &str, body: &[u8]) -> Result<AlertEvent, Error> {
    if forge == Forge::GitLab {
        let of: LabEvent<LabProject> = json(body)?;
        let event: LabEvent<LabHooked> = json(body)?;
        return Ok(AlertEvent {
            source: None,
            project: of.object_attributes.project_id.map(|Counted(id)| id),
            told: Told {
                said: String::new(),
                actor: None,
            },
            action: AlertAction::Other,
            alert: event.object_attributes.read()?,
        });
    }
    let tool = match name {
        CODE => AlertTool::CodeScanning,
        DEPENDENCY => AlertTool::DependencyScanning,
        _ => AlertTool::SecretScanning,
    };
    let event: HubEvent = json(body)?;
    Ok(AlertEvent {
        source: Some(event.repository.read(forge)),
        project: None,
        action: AlertAction::named(&event.action),
        told: Told {
            said: event.action,
            actor: event.sender.map(Account::from),
        },
        alert: event.alert.hooked(tool)?,
    })
}
