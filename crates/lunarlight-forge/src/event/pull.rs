//! A pull request, or a GitLab merge request, opened, pushed to, closed or
//! merged.

use serde::Deserialize;

use super::review::{self, LAB_APPROVED};
use super::{Event, either, wrote};
use crate::account::{Account, HubUser, LabUser};
use crate::answer::{Counted, hook_at, hook_at_any, number};
use crate::api::Forge;
use crate::detail::Detail;
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};
use crate::pull::{HubPull, PullRequest, lab_state};
use crate::state::State;

/// What a pull request event did, as every forge's actions are read into
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PullAction {
    /// Opened it: `opened`, and GitLab's `open`.
    Opened,
    /// Reopened it: `reopened`, and GitLab's `reopen`.
    Reopened,
    /// Pushed commits to the branch it brings: GitHub's `synchronize`,
    /// Forgejo's and Gitea's `synchronized`, and GitLab's `update` that
    /// names the head it had before.
    Pushed,
    /// Closed it without merging it: `closed` of one not merged, and
    /// GitLab's `close`.
    Closed,
    /// Merged it: `closed` of one merged, and GitLab's `merge`.
    Merged,
    /// Said a draft is ready to review: GitHub's `ready_for_review`, and
    /// GitLab's `update` whose changes make it no draft. Forgejo and Gitea
    /// tell a draft by its title, and send an edit of it.
    Ready,
    /// Made it a draft again: GitHub's `converted_to_draft`, and GitLab's
    /// `update` whose changes make it one.
    Drafted,
    /// Anything else, such as an edit, a label or a review asked for,
    /// which the event's [`said`](PullEvent::said) names.
    Other,
}

impl PullAction {
    /// Every action, in this order.
    pub const ALL: [Self; 8] = [
        Self::Opened,
        Self::Reopened,
        Self::Pushed,
        Self::Closed,
        Self::Merged,
        Self::Ready,
        Self::Drafted,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Reopened => "reopened",
            Self::Pushed => "pushed",
            Self::Closed => "closed",
            Self::Merged => "merged",
            Self::Ready => "ready",
            Self::Drafted => "drafted",
            Self::Other => "other",
        }
    }

    /// The action GitHub, Forgejo or Gitea name `said`, of `pull` as it is
    /// after it.
    fn hub(forge: Forge, said: &str, pull: &PullRequest) -> Self {
        match (forge, said) {
            (_, "opened") => Self::Opened,
            (_, "reopened") => Self::Reopened,
            (Forge::GitHub, "synchronize") | (Forge::Forgejo, "synchronized") => Self::Pushed,
            (_, "closed") if pull.state == State::Merged => Self::Merged,
            (_, "closed") => Self::Closed,
            (Forge::GitHub, "ready_for_review") => Self::Ready,
            (Forge::GitHub, "converted_to_draft") => Self::Drafted,
            _ => Self::Other,
        }
    }

    /// The action GitLab names `said`, an update naming the head it had
    /// before where `pushed`, and what it became where it changed whether it
    /// is a `draft`.
    fn lab(said: &str, pushed: bool, draft: Option<bool>) -> Self {
        match said {
            "open" => Self::Opened,
            "reopen" => Self::Reopened,
            "update" if pushed => Self::Pushed,
            "update" if draft == Some(false) => Self::Ready,
            "update" if draft == Some(true) => Self::Drafted,
            "close" => Self::Closed,
            "merge" => Self::Merged,
            _ => Self::Other,
        }
    }
}

/// A pull request event, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullEvent {
    source: RepositoryInfo,
    action: PullAction,
    said: String,
    actor: Option<Account>,
    reason: Option<String>,
    before: Option<String>,
    pull: PullRequest,
}

impl PullEvent {
    /// The full path of the repository it is to be merged into.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository it is to be merged into, as the delivery describes
    /// it: its id, its page, who may see it and the rest a caller routes or
    /// filters by, each where the forge says.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// What it did to the pull request.
    #[must_use]
    pub const fn action(&self) -> PullAction {
        self.action
    }

    /// The forge's own word for what it did, which
    /// [`action`](Self::action) reads; empty where GitLab names none.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// Who did it, where the forge names them: GitHub's and Forgejo's
    /// `sender`, and GitLab's `user`. An approval GitLab tells by its
    /// `approval` is that account's, and so is one taken back by its
    /// `unapproval`, but for one GitLab took back itself, as it may where
    /// commits are pushed: that is no act of whoever it names.
    #[must_use]
    pub const fn actor(&self) -> Option<&Account> {
        self.actor.as_ref()
    }

    /// Why GitHub took it out of its merge queue, in GitHub's own word, where
    /// the event is that: its `reason` of `dequeued`. Its documentation lists
    /// none of the words.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// The commit the branch it brings was at before commits were pushed
    /// to it, where the forge says: GitHub's `before` and GitLab's
    /// `oldrev`. Where it is at after is the pull request's
    /// [`head_sha`](PullRequest::head_sha).
    #[must_use]
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// The pull request, as it is after the event. GitLab's hook names the
    /// account that acted alone, and its author by an id, so its author is
    /// named only where they acted, as who opened it did, and who merged it
    /// only where the event merged it.
    #[must_use]
    pub const fn pull(&self) -> &PullRequest {
        &self.pull
    }
}

/// A pull request event, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubEvent {
    action: String,
    pull_request: HubPull,
    before: Option<String>,
    reason: Option<String>,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// A merge request's newest commit, as GitLab's hook names it.
#[derive(Deserialize)]
struct LastCommit {
    id: String,
}

/// A label, as GitLab's hook names it.
#[derive(Deserialize)]
struct LabLabel {
    title: String,
}

/// A merge request, as GitLab's hook describes it.
#[derive(Deserialize)]
struct LabAttributes {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    description: Option<String>,
    url: String,
    state: String,
    action: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    work_in_progress: bool,
    source_branch: Option<String>,
    target_branch: Option<String>,
    last_commit: Option<LastCommit>,
    oldrev: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    author_id: Option<Counted>,
    detailed_merge_status: Option<String>,
    reviewer_ids: Option<Vec<Counted>>,
}

/// What a merge request's member became, as GitLab's hook tells a change.
#[derive(Deserialize)]
struct LabChanged<T> {
    current: Option<T>,
}

/// What an event changed of a merge request, of what is read here.
#[derive(Deserialize)]
struct LabChanges {
    draft: Option<LabChanged<bool>>,
}

/// A merge request event, as GitLab's `Merge Request Hook` sends it.
#[derive(Deserialize)]
struct LabEvent {
    user: Option<LabUser>,
    project: LabInfo,
    object_attributes: LabAttributes,
    labels: Option<Vec<LabLabel>>,
    reviewers: Option<Vec<LabUser>>,
    changes: Option<LabChanges>,
}

impl LabEvent {
    /// The merge request's event, or the review GitLab tells as one of its
    /// actions: `approved`, a review sent that approves it, by who acted.
    fn read(self) -> Result<Event, Error> {
        let attributes = self.object_attributes;
        let said = attributes.action.unwrap_or_default();
        let draft = self.changes.and_then(|changes| changes.draft?.current);
        let action = PullAction::lab(&said, attributes.oldrev.is_some(), draft);
        let acted = self.user.map(Account::from);
        let author = acted
            .clone()
            .filter(|acted| action == PullAction::Opened || wrote(acted, attributes.author_id));
        // GitLab leaves `reviewers` out where there are none, and says so by
        // `reviewer_ids`, which an older one does not send.
        let none = attributes.reviewer_ids.is_some_and(|ids| ids.is_empty());
        let reviewers = match self.reviewers {
            Some(listed) => Some(listed.into_iter().map(Account::from).collect()),
            None => none.then(Vec::new),
        };
        let pull = PullRequest {
            number: attributes.iid,
            title: attributes.title,
            body: attributes.description,
            state: lab_state(&attributes.state)?,
            // `work_in_progress` is the name GitLab gave it before `draft`.
            draft: attributes.draft || attributes.work_in_progress,
            author,
            base: attributes.target_branch,
            head: attributes.source_branch,
            head_sha: attributes.last_commit.map(|commit| commit.id),
            merged_by: acted.clone().filter(|_| action == PullAction::Merged),
            labels: self
                .labels
                .unwrap_or_default()
                .into_iter()
                .map(|label| label.title)
                .collect(),
            url: attributes.url,
            created: hook_at(&attributes.created_at)?,
            updated: hook_at_any(attributes.updated_at.as_deref())?,
            merged: None,
            closed: None,
            detail: Detail::lab(
                &attributes.state,
                reviewers,
                attributes.detailed_merge_status,
            ),
        };
        let source = self.project.read();
        if said == LAB_APPROVED {
            return Ok(Event::Review(review::lab_approved(source, acted, pull)));
        }
        Ok(Event::PullRequest(PullEvent {
            source,
            action,
            said,
            actor: acted,
            reason: None,
            before: attributes.oldrev,
            pull,
        }))
    }
}

/// The pull request event `forge` sent as `body`, or the review a GitLab
/// merge request's `approved` is.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8]) -> Result<Event, Error> {
    either(
        forge,
        body,
        |event: HubEvent| {
            let pull = event.pull_request.read(forge)?;
            Ok(Event::PullRequest(PullEvent {
                source: event.repository.read(forge),
                action: PullAction::hub(forge, &event.action, &pull),
                said: event.action,
                actor: event.sender.map(Account::from),
                reason: event.reason,
                before: event.before,
                pull,
            }))
        },
        LabEvent::read,
    )
}
