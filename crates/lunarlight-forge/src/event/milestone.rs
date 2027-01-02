//! A milestone opened, edited, closed, reopened or deleted.

use serde::Deserialize;

use super::either;
use super::issue::IssueAction;
use super::told::{Told, told};
use crate::account::{Account, HubUser};
use crate::api::Forge;
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};
use crate::milestone::{HubMilestone, LabMilestone, Milestone};

/// What an event `forge` names `said` did to a milestone: GitHub says
/// `created` of one opened and `opened` of one that was closed.
fn action(forge: Forge, said: &str) -> IssueAction {
    match (forge, said) {
        (Forge::GitLab, "create") | (Forge::GitHub | Forge::Forgejo, "created") => {
            IssueAction::Opened
        }
        (Forge::GitHub | Forge::Forgejo, "edited") => IssueAction::Edited,
        (Forge::GitLab, "close") | (Forge::GitHub | Forge::Forgejo, "closed") => {
            IssueAction::Closed
        }
        (Forge::GitLab, "reopen") | (Forge::GitHub | Forge::Forgejo, "opened") => {
            IssueAction::Reopened
        }
        (Forge::GitLab, "delete") | (Forge::GitHub | Forge::Forgejo, "deleted") => {
            IssueAction::Deleted
        }
        _ => IssueAction::Other,
    }
}

/// A milestone event, as GitHub or GitLab describes it. Forgejo sends none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneEvent {
    source: Option<RepositoryInfo>,
    told: Told,
    action: IssueAction,
    milestone: Milestone,
}

told!(MilestoneEvent);

impl MilestoneEvent {
    /// The repository the milestone is of, as the delivery describes it:
    /// none where it is a GitLab group's, whose id the milestone's
    /// [`group`](Milestone::group) is.
    #[must_use]
    pub const fn source(&self) -> Option<&RepositoryInfo> {
        self.source.as_ref()
    }

    /// What it did to the milestone.
    #[must_use]
    pub const fn action(&self) -> IssueAction {
        self.action
    }

    /// The milestone, as it is after the event. GitLab's hook names no page
    /// of it.
    #[must_use]
    pub const fn milestone(&self) -> &Milestone {
        &self.milestone
    }
}

/// A milestone event, as GitHub sends it.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    milestone: HubMilestone,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// A milestone event, as GitLab's `Milestone Hook` sends it: it names
/// nobody.
#[derive(Deserialize)]
struct LabEvent {
    action: Option<String>,
    object_attributes: LabMilestone,
    project: Option<LabInfo>,
}

/// The milestone event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<MilestoneEvent, Error> {
    either(
        forge,
        body,
        |event: HubEvent| {
            Ok(MilestoneEvent {
                source: Some(event.repository.read(forge)),
                action: action(forge, &event.action),
                told: Told {
                    said: event.action,
                    actor: event.sender.map(Account::from),
                },
                milestone: event.milestone.read(forge)?,
            })
        },
        |event: LabEvent| {
            let said = event.action.unwrap_or_default();
            Ok(MilestoneEvent {
                source: event.project.map(LabInfo::read),
                action: action(forge, &said),
                told: Told { said, actor: None },
                milestone: event.object_attributes.hooked()?,
            })
        },
    )
}
