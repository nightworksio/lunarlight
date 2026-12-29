//! An issue opened, edited, closed, reopened or deleted.

use serde::Deserialize;

use super::{either, wrote};
use crate::account::{Account, LabUser};
use crate::answer::{Counted, hook_at, hook_at_any, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::info::{HubInfo, LabInfo, RepositoryInfo};
use crate::issue::{HubIssue, Issue};
use crate::state::State;

/// What an issue event did, or a milestone's, as every forge's actions are
/// read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IssueAction {
    /// Opened it: `opened`, and GitLab's `open`; of a milestone GitHub's
    /// `created`, and GitLab's `create`.
    Opened,
    /// Edited it: `edited`, and GitLab's `update`, which GitLab sends for
    /// any change but its state, its labels and its assignees among them.
    Edited,
    /// Closed it: `closed`, and GitLab's `close`.
    Closed,
    /// Reopened it: `reopened`, and GitLab's `reopen`; of a milestone
    /// GitHub's `opened`.
    Reopened,
    /// Deleted it, on GitHub and Forgejo: `deleted`; and of a milestone
    /// GitLab's `delete`.
    Deleted,
    /// Anything else, such as GitHub's `labeled` or `assigned` and
    /// Forgejo's `label_updated`, which the event's
    /// [`said`](IssueEvent::said) names.
    Other,
}

impl IssueAction {
    /// Every action, in this order.
    pub const ALL: [Self; 6] = [
        Self::Opened,
        Self::Edited,
        Self::Closed,
        Self::Reopened,
        Self::Deleted,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Edited => "edited",
            Self::Closed => "closed",
            Self::Reopened => "reopened",
            Self::Deleted => "deleted",
            Self::Other => "other",
        }
    }

    /// The action `forge` names `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitLab, "open") | (Forge::GitHub | Forge::Forgejo, "opened") => Self::Opened,
            (Forge::GitLab, "update") | (Forge::GitHub | Forge::Forgejo, "edited") => Self::Edited,
            (Forge::GitLab, "close") | (Forge::GitHub | Forge::Forgejo, "closed") => Self::Closed,
            (Forge::GitLab, "reopen") | (Forge::GitHub | Forge::Forgejo, "reopened") => {
                Self::Reopened
            }
            (Forge::GitHub | Forge::Forgejo, "deleted") => Self::Deleted,
            _ => Self::Other,
        }
    }
}

/// An issue event, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueEvent {
    source: RepositoryInfo,
    action: IssueAction,
    said: String,
    issue: Issue,
}

impl IssueEvent {
    /// The full path of the repository the issue is in.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository the issue is in, as the delivery describes it: its
    /// id, its page, who may see it and the rest a caller routes or filters
    /// by, each where the forge says.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// What it did to the issue.
    #[must_use]
    pub const fn action(&self) -> IssueAction {
        self.action
    }

    /// The forge's own word for what it did, which
    /// [`action`](Self::action) reads; GitLab's, where its hook names
    /// none, as it does not for an issue's labels changed alone, is empty.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The issue, as it is after the event. GitLab's hook names the account
    /// that acted, and the author by an id, so its author is named only where
    /// they acted. Who opened it is its author, but where GitLab says
    /// otherwise, as it does of an issue another moved to the project.
    #[must_use]
    pub const fn issue(&self) -> &Issue {
        &self.issue
    }
}

/// An issue event, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    issue: HubIssue,
    repository: HubInfo,
}

/// A label, as GitLab's hook names it.
#[derive(Deserialize)]
struct LabLabel {
    title: String,
}

/// The issue GitLab's hook is of, with what it did to it.
#[derive(Deserialize)]
struct LabIssue {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    description: Option<String>,
    state: String,
    url: String,
    created_at: String,
    updated_at: Option<String>,
    closed_at: Option<String>,
    author_id: Option<Counted>,
    #[serde(default)]
    confidential: bool,
    action: Option<String>,
}

/// An issue event, as GitLab's `Issue Hook` and `Confidential Issue Hook`
/// send it.
#[derive(Deserialize)]
struct LabEvent {
    user: Option<LabUser>,
    object_attributes: LabIssue,
    #[serde(default)]
    labels: Vec<LabLabel>,
    project: LabInfo,
}

/// The issue event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not one, or where GitHub's names a pull
/// request.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<IssueEvent, Error> {
    either(
        forge,
        body,
        |event: HubEvent| {
            Ok(IssueEvent {
                source: event.repository.read(forge),
                action: IssueAction::named(forge, &event.action),
                said: event.action,
                issue: event
                    .issue
                    .read()?
                    .ok_or_else(|| Error::new(Kind::Malformed))?,
            })
        },
        |event: LabEvent| {
            let attributes = event.object_attributes;
            let state = match attributes.state.as_str() {
                "opened" => State::Open,
                "closed" => State::Closed,
                _ => return Err(Error::new(Kind::Malformed)),
            };
            let said = attributes.action.unwrap_or_default();
            let source = event.project.read();
            let action = IssueAction::named(forge, &said);
            let author = event
                .user
                .map(Account::from)
                .filter(|acted| match attributes.author_id {
                    Some(author) => wrote(acted, Some(author)),
                    None => action == IssueAction::Opened,
                });
            Ok(IssueEvent {
                action,
                said,
                issue: Issue {
                    number: attributes.iid,
                    title: attributes.title,
                    body: attributes.description,
                    state,
                    author,
                    labels: event.labels.into_iter().map(|label| label.title).collect(),
                    url: attributes.url,
                    created: hook_at(&attributes.created_at)?,
                    updated: hook_at_any(attributes.updated_at.as_deref())?,
                    closed: hook_at_any(attributes.closed_at.as_deref())?,
                    confidential: attributes.confidential,
                    reason: None,
                    project: Some(source.path().to_owned()),
                },
                source,
            })
        },
    )
}

#[cfg(test)]
mod tests;
