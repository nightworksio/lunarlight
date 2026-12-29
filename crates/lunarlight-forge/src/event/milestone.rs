//! A milestone opened, edited, closed, reopened or deleted.

use serde::Deserialize;

use super::either;
use super::told::{Told, told};
use crate::account::{Account, HubUser};
use crate::api::Forge;
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};
use crate::milestone::{HubMilestone, LabMilestone, Milestone};

/// What a milestone event did, as each forge's actions are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MilestoneAction {
    /// Opened it: GitHub's `created`, and GitLab's `create`.
    Opened,
    /// Edited it: GitHub's `edited`. GitLab sends no such event.
    Edited,
    /// Closed it: `closed`, and GitLab's `close`.
    Closed,
    /// Reopened it: GitHub's `opened` of one that was closed, and GitLab's
    /// `reopen`.
    Reopened,
    /// Deleted it: `deleted`, and GitLab's `delete`.
    Deleted,
    /// Anything else, which the event's [`said`](MilestoneEvent::said) names.
    Other,
}

impl MilestoneAction {
    /// Every one, in this order.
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
            (Forge::GitLab, "create") | (Forge::GitHub | Forge::Forgejo, "created") => Self::Opened,
            (Forge::GitHub | Forge::Forgejo, "edited") => Self::Edited,
            (Forge::GitLab, "close") | (Forge::GitHub | Forge::Forgejo, "closed") => Self::Closed,
            (Forge::GitLab, "reopen") | (Forge::GitHub | Forge::Forgejo, "opened") => {
                Self::Reopened
            }
            (Forge::GitLab, "delete") | (Forge::GitHub | Forge::Forgejo, "deleted") => {
                Self::Deleted
            }
            _ => Self::Other,
        }
    }
}

/// A milestone event, as GitHub or GitLab describes it. Forgejo sends none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneEvent {
    source: Option<RepositoryInfo>,
    told: Told,
    action: MilestoneAction,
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
    pub const fn action(&self) -> MilestoneAction {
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
                action: MilestoneAction::named(forge, &event.action),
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
                action: MilestoneAction::named(forge, &said),
                told: Told { said, actor: None },
                milestone: event.object_attributes.read()?,
            })
        },
    )
}
