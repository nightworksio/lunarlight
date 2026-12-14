//! What happened in an owner's repositories, as its forge lists it: an
//! organization's or a user's events on GitHub, an owner's activity feed
//! on Forgejo, and a user's contribution events on GitLab.

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{Counted, at_any, filled, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::list::{List, Weighed};
use crate::owner::{Owner, OwnerKind};
use crate::repository::MOST_NUMBER;

/// One thing that happened, as an owner's listing names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    id: u64,
    said: String,
    action: Option<String>,
    actor: Option<Account>,
    repository: Option<String>,
    repository_id: Option<u64>,
    reference: Option<String>,
    reference_kind: Option<String>,
    created: Option<Timestamp>,
}

impl Activity {
    /// Its id, which grows with each that happens: a listing reads back to
    /// one it read before.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The forge's own word for what happened: GitHub's event type, such
    /// as `PushEvent` or `ReleaseEvent`; Forgejo's `op_type`, such as
    /// `commit_repo` or `publish_release`; GitLab's `action_name`, such as
    /// `pushed to` or `opened`.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// What the event did, where GitHub's payload says, such as a release
    /// `published`, or GitLab's push says, such as `pushed`.
    #[must_use]
    pub fn action(&self) -> Option<&str> {
        self.action.as_deref()
    }

    /// Who did it, where the forge names them.
    #[must_use]
    pub const fn actor(&self) -> Option<&Account> {
        self.actor.as_ref()
    }

    /// The full path of the repository it happened in, where the forge
    /// names it: GitHub and Forgejo do, and GitLab names a project by its
    /// number alone.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.repository.as_deref()
    }

    /// The forge's id of the repository it happened in, or GitLab's
    /// project's number, which [`Api::project`](crate::Api::project) asks
    /// it by.
    #[must_use]
    pub const fn repository_id(&self) -> Option<u64> {
        self.repository_id
    }

    /// The branch or the tag it was of, as the forge writes it, where it
    /// names one.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// Whether [`reference`](Self::reference) is a `branch` or a `tag`,
    /// where GitHub's payload or GitLab's push says.
    #[must_use]
    pub fn reference_kind(&self) -> Option<&str> {
        self.reference_kind.as_deref()
    }

    /// When it happened.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }
}

/// A repository, as GitHub's event names it: `name` is its full path.
#[derive(Deserialize)]
struct HubRepo {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
}

/// What GitHub's event says of what it did.
#[derive(Deserialize)]
struct HubPayload {
    action: Option<String>,
    #[serde(rename = "ref")]
    reference: Option<String>,
    ref_type: Option<String>,
}

/// An event, as GitHub lists it: its id is written as a text of digits.
#[derive(Deserialize)]
struct HubEvent {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    actor: Option<HubUser>,
    repo: Option<HubRepo>,
    payload: Option<HubPayload>,
    created_at: Option<String>,
}

impl HubEvent {
    fn read(self) -> Result<Activity, Error> {
        let digits = !self.id.is_empty() && self.id.bytes().all(|byte| byte.is_ascii_digit());
        let id = self
            .id
            .parse::<u64>()
            .ok()
            .filter(|id| digits && *id <= MOST_NUMBER)
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        let payload = self.payload;
        let (action, reference, reference_kind) = match payload {
            Some(payload) => (payload.action, payload.reference, payload.ref_type),
            None => (None, None, None),
        };
        let (repository, repository_id) = match self.repo {
            Some(repo) => (Some(repo.name), Some(repo.id)),
            None => (None, None),
        };
        Ok(Activity {
            id,
            said: self.kind,
            action,
            actor: self.actor.map(Account::from),
            repository,
            repository_id,
            reference,
            reference_kind,
            created: at_any(self.created_at.as_deref())?,
        })
    }
}

/// A repository, as Forgejo's activity names it.
#[derive(Deserialize)]
struct JoRepo {
    full_name: String,
}

/// An activity, as Forgejo's feed lists it.
#[derive(Deserialize)]
struct JoActivity {
    #[serde(deserialize_with = "number")]
    id: u64,
    op_type: String,
    act_user: Option<HubUser>,
    repo: Option<JoRepo>,
    repo_id: Option<Counted>,
    #[serde(default, deserialize_with = "filled")]
    ref_name: Option<String>,
    created: Option<String>,
}

/// What GitLab's push says it did.
#[derive(Deserialize)]
struct LabPush {
    action: Option<String>,
    #[serde(rename = "ref")]
    reference: Option<String>,
    ref_type: Option<String>,
}

/// An event, as GitLab lists a user's.
#[derive(Deserialize)]
struct LabEvent {
    #[serde(deserialize_with = "number")]
    id: u64,
    action_name: String,
    author: Option<LabUser>,
    project_id: Option<Counted>,
    push_data: Option<LabPush>,
    created_at: Option<String>,
}

/// What one page of `forge`'s lists, each weighed as a poll does: by its id
/// alone, as a thing that happened never changes, and GitHub lists one up
/// to hours after it happened, with a time before what a poll read since.
fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Activity>>, Error> {
    let read: Vec<Activity> = match forge {
        Forge::GitHub => json::<Vec<HubEvent>>(body)?
            .into_iter()
            .map(HubEvent::read)
            .collect::<Result<_, _>>()?,
        Forge::Forgejo => json::<Vec<JoActivity>>(body)?
            .into_iter()
            .map(|activity| {
                Ok(Activity {
                    id: activity.id,
                    said: activity.op_type,
                    action: None,
                    actor: activity.act_user.map(Account::from),
                    repository: activity.repo.map(|repo| repo.full_name),
                    repository_id: activity.repo_id.map(|Counted(id)| id),
                    reference: activity.ref_name,
                    reference_kind: None,
                    created: at_any(activity.created.as_deref())?,
                })
            })
            .collect::<Result<_, Error>>()?,
        Forge::GitLab => json::<Vec<LabEvent>>(body)?
            .into_iter()
            .map(|event| {
                let (action, reference, reference_kind) = match event.push_data {
                    Some(push) => (push.action, push.reference, push.ref_type),
                    None => (None, None, None),
                };
                Ok(Activity {
                    id: event.id,
                    said: event.action_name,
                    action,
                    actor: event.author.map(Account::from),
                    repository: None,
                    repository_id: event.project_id.map(|Counted(id)| id),
                    reference,
                    reference_kind,
                    created: at_any(event.created_at.as_deref())?,
                })
            })
            .collect::<Result<_, Error>>()?,
    };
    let weighed = |activity: Activity| {
        let stamp = Stamped::new(activity.id.to_string(), None);
        (stamp, Some(activity))
    };
    Ok(read.into_iter().map(weighed).collect())
}

impl Owner {
    /// The flow that lists what happened in its repositories, the newest
    /// first: an organization's public events on GitHub, or a user's, the
    /// private ones too where the token is the user's own, each listed up
    /// to hours after it happened, as GitHub's documentation warns; an
    /// owner's activity feed on Forgejo; and a user's contribution events
    /// on GitLab. Each lists only what the token may see. A poll reads it
    /// back by each activity's id, so one GitHub lists late is found where
    /// it is listed on a page the read reaches.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a GitLab group, whose events GitLab's REST
    /// API does not list.
    pub fn activity(&self) -> Result<List<Activity>, Error> {
        let size = self.page_size();
        let first = match (self.forge(), self.kind()) {
            (Forge::GitHub, _) => format!("{}/events?per_page={size}", self.url()),
            (Forge::Forgejo, _) => format!("{}/activities/feeds?limit={size}", self.url()),
            (Forge::GitLab, OwnerKind::User) => {
                format!("{}/events?per_page={size}", self.url())
            }
            (Forge::GitLab, _) => return Err(Error::new(Kind::Unsupported)),
        };
        Ok(List::of_stamped(self.api(), first, page))
    }
}

#[cfg(test)]
mod tests;
