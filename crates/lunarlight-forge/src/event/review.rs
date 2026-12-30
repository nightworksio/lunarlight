//! A pull request reviewed, or a review of it edited or dismissed.

use serde::Deserialize;

use super::told::{Told, sourced, told};
use crate::account::{Account, HubUser};
use crate::answer::{filled, json};
use crate::api::Forge;
use crate::error::Error;
use crate::info::{HubInfo, RepositoryInfo};
use crate::pull::{HubPull, PullRequest};
use crate::review::{HubReview, Review, ReviewState};

/// The event GitHub names a review's by.
pub(super) const REVIEW: &str = "pull_request_review";

/// The event Forgejo and Gitea name a review that approves by.
pub(super) const APPROVED: &str = "pull_request_approved";

/// The event Forgejo and Gitea name a review that asks for changes by.
pub(super) const REJECTED: &str = "pull_request_rejected";

/// The event Forgejo and Gitea name a review that does neither by.
pub(super) const COMMENTED: &str = "pull_request_comment";

/// The action of GitLab's `Merge Request Hook` that tells a merge request
/// approved, which is read as a review sent that approves it.
pub(super) const LAB_APPROVED: &str = "approved";

/// What a review event did, as each forge's actions are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReviewAction {
    /// Sent it: GitHub's `submitted`, each of Forgejo's and Gitea's, and
    /// GitLab's merge request `approved`.
    Submitted,
    /// Edited what it says: GitHub's `edited`.
    Edited,
    /// Dismissed it: GitHub's `dismissed`.
    Dismissed,
    /// Anything else, which the event's [`said`](ReviewEvent::said) names.
    Other,
}

impl ReviewAction {
    /// Every one, in this order.
    pub const ALL: [Self; 4] = [Self::Submitted, Self::Edited, Self::Dismissed, Self::Other];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Submitted => "submitted",
            Self::Edited => "edited",
            Self::Dismissed => "dismissed",
            Self::Other => "other",
        }
    }

    /// The action GitHub, Forgejo or Gitea name `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitHub, "submitted") | (Forge::Forgejo, "reviewed") => Self::Submitted,
            (Forge::GitHub, "edited") => Self::Edited,
            (Forge::GitHub, "dismissed") => Self::Dismissed,
            _ => Self::Other,
        }
    }
}

/// A review's event: GitHub's `pull_request_review`, Forgejo's and
/// Gitea's `pull_request_approved`, `pull_request_rejected` and
/// `pull_request_comment`, and GitLab's `Merge Request Hook` whose action
/// is `approved`, which GitLab tells as an event of the merge request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEvent {
    source: RepositoryInfo,
    told: Told,
    action: ReviewAction,
    review: Review,
    body: Option<String>,
    url: Option<String>,
    pull: PullRequest,
}

told!(ReviewEvent);
sourced!(ReviewEvent);

impl ReviewEvent {
    /// What it did to the review.
    #[must_use]
    pub const fn action(&self) -> ReviewAction {
        self.action
    }

    /// The review, as it is after the event. Forgejo's, Gitea's and
    /// GitLab's hooks name no id of it, nor the commit it reviewed, and its
    /// author is who sent it.
    #[must_use]
    pub const fn review(&self) -> &Review {
        &self.review
    }

    /// What it says, where it says anything: GitLab's approval says
    /// nothing.
    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// Its web page, on GitHub.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The pull request it reviews.
    #[must_use]
    pub const fn pull(&self) -> &PullRequest {
        &self.pull
    }
}

/// What GitHub's event names of a review beside what its API lists of it.
#[derive(Deserialize)]
struct HubSaid {
    #[serde(default, deserialize_with = "filled")]
    body: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    html_url: Option<String>,
}

/// What Forgejo's and Gitea's event names of a review.
#[derive(Deserialize)]
struct JoReview {
    #[serde(default, deserialize_with = "filled")]
    content: Option<String>,
}

/// A review's event, as GitHub, Forgejo and Gitea send it, the review read as
/// `T`.
#[derive(Deserialize)]
struct Reviewed<T> {
    action: String,
    review: T,
    pull_request: HubPull,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// The review event `forge` sent as `body`, named `name`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, name: &str, body: &[u8]) -> Result<ReviewEvent, Error> {
    if name == REVIEW {
        let said: Reviewed<HubSaid> = json(body)?;
        let event: Reviewed<HubReview> = json(body)?;
        return Ok(ReviewEvent {
            source: event.repository.read(forge),
            action: ReviewAction::named(forge, &event.action),
            told: Told {
                said: event.action,
                actor: event.sender.map(Account::from),
            },
            review: event.review.read()?,
            body: said.review.body,
            url: said.review.html_url,
            pull: event.pull_request.read(forge)?,
        });
    }
    let event: Reviewed<JoReview> = json(body)?;
    let actor = event.sender.map(Account::from);
    let state = match name {
        APPROVED => ReviewState::Approved,
        REJECTED => ReviewState::ChangesRequested,
        _ => ReviewState::Commented,
    };
    Ok(ReviewEvent {
        source: event.repository.read(forge),
        action: ReviewAction::named(forge, &event.action),
        review: Review::sent(actor.clone(), state, name),
        told: Told {
            said: event.action,
            actor,
        },
        body: event.review.content,
        url: None,
        pull: event.pull_request.read(forge)?,
    })
}

/// The review GitLab's merge request `approved` is: one sent by who acted,
/// that approves `pull`, named as GitLab's approvals are listed.
pub(super) fn lab_approved(
    source: RepositoryInfo,
    actor: Option<Account>,
    pull: PullRequest,
) -> ReviewEvent {
    ReviewEvent {
        source,
        action: ReviewAction::Submitted,
        review: Review::sent(actor.clone(), ReviewState::Approved, LAB_APPROVED),
        told: Told {
            said: LAB_APPROVED.to_owned(),
            actor,
        },
        body: None,
        url: None,
        pull,
    }
}
