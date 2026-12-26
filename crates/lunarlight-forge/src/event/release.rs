//! A release published, edited or deleted.

use serde::Deserialize;

use super::either;
use crate::answer::hook_at_any;
use crate::api::Forge;
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};
use crate::release::{HubRelease, Release};

/// What a release event did, as every forge's actions are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReleaseAction {
    /// Published it: `published` on GitHub, Forgejo and Gitea, and
    /// GitLab's `create`, which has no drafts.
    Published,
    /// Edited it: GitHub's `edited`, Forgejo's and Gitea's `updated`, and
    /// GitLab's `update`.
    Edited,
    /// Deleted it: `deleted`, and GitLab's `delete`.
    Deleted,
    /// Anything else, such as GitHub's `created` of a draft, `released` and
    /// `unpublished`, which the event's [`said`](ReleaseEvent::said) names.
    Other,
}

impl ReleaseAction {
    /// Every action, in this order.
    pub const ALL: [Self; 4] = [Self::Published, Self::Edited, Self::Deleted, Self::Other];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::Edited => "edited",
            Self::Deleted => "deleted",
            Self::Other => "other",
        }
    }

    /// The action `forge` names `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitLab, "create") | (Forge::GitHub | Forge::Forgejo, "published") => {
                Self::Published
            }
            (Forge::GitLab, "update") | (Forge::GitHub, "edited") | (Forge::Forgejo, "updated") => {
                Self::Edited
            }
            (Forge::GitLab, "delete") | (Forge::GitHub | Forge::Forgejo, "deleted") => {
                Self::Deleted
            }
            _ => Self::Other,
        }
    }
}

/// A release event, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseEvent {
    source: RepositoryInfo,
    action: ReleaseAction,
    said: String,
    release: Release,
}

impl ReleaseEvent {
    /// The full path of the repository the release is of.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository the release is of, as the delivery describes it: its
    /// id, its page, who may see it and the rest a caller routes or filters
    /// by, each where the forge says.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// What it did to the release.
    #[must_use]
    pub const fn action(&self) -> ReleaseAction {
        self.action
    }

    /// The forge's own word for what it did, which
    /// [`action`](Self::action) reads.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The release, as it is after the event. A GitLab release says
    /// nothing of whether it is upcoming, which its hook does not name.
    #[must_use]
    pub const fn release(&self) -> &Release {
        &self.release
    }
}

/// A release event, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    release: HubRelease,
    repository: HubInfo,
}

/// A release event, as GitLab's `Release Hook` sends it: the release is
/// the hook itself.
#[derive(Deserialize)]
struct LabEvent {
    action: String,
    tag: String,
    name: Option<String>,
    description: Option<String>,
    url: String,
    created_at: Option<String>,
    released_at: Option<String>,
    project: LabInfo,
}

/// The release event `forge` sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<ReleaseEvent, Error> {
    either(
        forge,
        body,
        |event: HubEvent| {
            Ok(ReleaseEvent {
                source: event.repository.read(forge),
                action: ReleaseAction::named(forge, &event.action),
                said: event.action,
                release: event.release.read()?,
            })
        },
        |event: LabEvent| {
            Ok(ReleaseEvent {
                source: event.project.read(),
                action: ReleaseAction::named(forge, &event.action),
                release: Release {
                    tag: event.tag,
                    name: event.name,
                    body: event.description,
                    draft: false,
                    prerelease: None,
                    upcoming: None,
                    url: event.url,
                    created: hook_at_any(event.created_at.as_deref())?,
                    published: hook_at_any(event.released_at.as_deref())?,
                },
                said: event.action,
            })
        },
    )
}
