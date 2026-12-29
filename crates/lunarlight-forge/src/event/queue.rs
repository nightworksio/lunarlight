//! A group of pull requests a merge queue asks the checks of, or is done
//! with.

use serde::Deserialize;

use super::told::{Told, sourced, told};
use crate::account::{Account, HubUser};
use crate::answer::json;
use crate::api::Forge;
use crate::branch::HEADS;
use crate::error::Error;
use crate::info::{HubInfo, RepositoryInfo};

/// A merge group's event, GitHub's `merge_group`: its queue made a commit of
/// the pull requests it would merge and asks for the checks of it,
/// `checks_requested`, or is done with that commit, `destroyed`, for the
/// [`reason`](Self::reason) it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeGroupEvent {
    source: RepositoryInfo,
    told: Told,
    head_sha: String,
    head_ref: String,
    base_sha: String,
    base: String,
    reason: Option<String>,
}

told!(MergeGroupEvent);
sourced!(MergeGroupEvent);

impl MergeGroupEvent {
    /// The commit the checks are asked of.
    #[must_use]
    pub fn head_sha(&self) -> &str {
        &self.head_sha
    }

    /// The reference GitHub keeps that commit at while its queue holds it, in
    /// full.
    #[must_use]
    pub fn head_ref(&self) -> &str {
        &self.head_ref
    }

    /// The commit the group is made on.
    #[must_use]
    pub fn base_sha(&self) -> &str {
        &self.base_sha
    }

    /// The branch it is to be merged into, by its name.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Why the queue is done with it, where it is: `merged`, `invalidated` or
    /// `dequeued`, as GitHub writes it.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

/// A merge group, as GitHub describes it.
#[derive(Deserialize)]
struct HubGroup {
    head_sha: String,
    head_ref: String,
    base_sha: String,
    base_ref: String,
}

/// A merge group's event, as GitHub sends it.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    reason: Option<String>,
    merge_group: HubGroup,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// The merge group event GitHub sent as `body`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<MergeGroupEvent, Error> {
    let event: HubEvent = json(body)?;
    let group = event.merge_group;
    Ok(MergeGroupEvent {
        source: event.repository.read(forge),
        told: Told {
            said: event.action,
            actor: event.sender.map(Account::from),
        },
        head_sha: group.head_sha,
        head_ref: group.head_ref,
        base_sha: group.base_sha,
        base: group
            .base_ref
            .strip_prefix(HEADS)
            .map(str::to_owned)
            .unwrap_or(group.base_ref),
        reason: event.reason,
    })
}
