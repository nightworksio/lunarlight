//! What was done to an issue or a pull request besides what it says: each
//! label added to it or taken off, and each push to a pull request's head.

use jiff::Timestamp;
use serde::Deserialize;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{at, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::keep::On;
use crate::list::List;
use crate::pull::PullRequest;
use crate::repository::{Repository, numbered, queried};

/// A label added to an issue or a pull request, or taken off it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelEvent {
    id: u64,
    actor: Option<Account>,
    at: Timestamp,
    label: String,
    added: bool,
}

impl LabelEvent {
    /// The forge's id of the event.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Who added or took off the label, where the forge names them.
    #[must_use]
    pub const fn actor(&self) -> Option<&Account> {
        self.actor.as_ref()
    }

    /// When it was done.
    #[must_use]
    pub const fn at(&self) -> Timestamp {
        self.at
    }

    /// The label's name.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Whether the label was added: taken off where it was not.
    #[must_use]
    pub const fn added(&self) -> bool {
        self.added
    }
}

/// GitHub's events of a label added and taken off.
const LABELED: [&str; 2] = ["labeled", "unlabeled"];

/// GitLab's action of a label added.
const ADD: &str = "add";

/// GitLab's action of a label taken off.
const REMOVE: &str = "remove";

/// Forgejo's timeline entry of a label added or taken off.
const LABEL: &str = "label";

/// What the body of Forgejo's label entry says where the label was added.
const LABEL_ADDED: &str = "1";

/// An event of an issue, as GitHub lists them.
#[derive(Deserialize)]
struct HubEvent {
    #[serde(deserialize_with = "number")]
    id: u64,
    event: String,
    actor: Option<HubUser>,
    created_at: String,
    label: Option<Named>,
}

/// A label event, as GitLab lists them.
#[derive(Deserialize)]
struct LabEvent {
    #[serde(deserialize_with = "number")]
    id: u64,
    user: Option<LabUser>,
    created_at: String,
    label: Option<Named>,
    action: String,
}

/// A label, as GitHub's events, GitLab's label events and Forgejo's
/// timeline name it.
#[derive(Deserialize)]
struct Named {
    name: String,
}

/// An entry of an issue's timeline, as Forgejo lists them.
#[derive(Deserialize)]
struct Entry {
    #[serde(deserialize_with = "number")]
    id: u64,
    #[serde(rename = "type")]
    kind: String,
    user: Option<HubUser>,
    created_at: String,
    body: Option<String>,
    label: Option<Named>,
}

/// The label events one page of `forge`'s lists, and how many items it
/// lists in all: GitHub's events and Forgejo's timeline list other things
/// too, which are passed over, as is an event of a label since deleted,
/// which GitLab names no label of.
fn labels(forge: Forge, body: &[u8]) -> Result<(Vec<LabelEvent>, usize), Error> {
    let event = |id, actor, created: &str, label: String, added| -> Result<_, Error> {
        Ok(LabelEvent {
            id,
            actor,
            at: at(created)?,
            label,
            added,
        })
    };
    match forge {
        Forge::GitHub => {
            let events: Vec<HubEvent> = json(body)?;
            let listed = events.len();
            let read = events
                .into_iter()
                .filter(|listed| LABELED.contains(&listed.event.as_str()))
                .filter_map(|listed| {
                    let added = listed.event == LABELED[0];
                    let label = listed.label?.name;
                    let actor = listed.actor.map(Account::from);
                    Some(event(listed.id, actor, &listed.created_at, label, added))
                })
                .collect::<Result<_, _>>()?;
            Ok((read, listed))
        }
        Forge::GitLab => {
            let events: Vec<LabEvent> = json(body)?;
            let listed = events.len();
            let read = events
                .into_iter()
                .filter_map(|listed| {
                    let added = match listed.action.as_str() {
                        ADD => true,
                        REMOVE => false,
                        _ => return None,
                    };
                    let label = listed.label?.name;
                    let actor = listed.user.map(Account::from);
                    Some(event(listed.id, actor, &listed.created_at, label, added))
                })
                .collect::<Result<_, _>>()?;
            Ok((read, listed))
        }
        Forge::Forgejo => {
            let entries: Vec<Entry> = json(body)?;
            let listed = entries.len();
            let read = entries
                .into_iter()
                .filter(|entry| entry.kind == LABEL)
                .filter_map(|entry| {
                    let added = entry.body.as_deref() == Some(LABEL_ADDED);
                    let label = entry.label?.name;
                    let actor = entry.user.map(Account::from);
                    Some(event(entry.id, actor, &entry.created_at, label, added))
                })
                .collect::<Result<_, _>>()?;
            Ok((read, listed))
        }
    }
}

/// A push to a pull request's head branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRecord {
    at: Timestamp,
    before: Option<String>,
    after: Option<String>,
    forced: Option<bool>,
    actor: Option<Account>,
}

impl PushRecord {
    /// When it was pushed.
    #[must_use]
    pub const fn at(&self) -> Timestamp {
        self.at
    }

    /// The head it moved the branch from, where the forge says: GitHub's,
    /// none where the push made the branch, and Forgejo's of a push that
    /// was forced. GitLab says none, as each of its records names the head
    /// a push left alone, the [`after`](Self::after) of the record listed
    /// next.
    #[must_use]
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// The head it left the branch at, where the forge says.
    #[must_use]
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }

    /// Whether it was forced, rewriting what the branch held: as GitHub and
    /// Forgejo say; GitLab does not.
    #[must_use]
    pub const fn forced(&self) -> Option<bool> {
        self.forced
    }

    /// Who pushed, where the forge names them: GitHub and Forgejo do.
    #[must_use]
    pub const fn actor(&self) -> Option<&Account> {
        self.actor.as_ref()
    }
}

/// The commit GitHub names before a branch was made.
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

/// GitHub's activity of a branch deleted, which moves no head.
const DELETION: &str = "branch_deletion";

/// GitHub's activity of a push that was forced.
const FORCE_PUSH: &str = "force_push";

/// Forgejo's timeline entry of a push to a pull request's head.
const PULL_PUSH: &str = "pull_push";

/// An activity of a repository's branch, as GitHub lists them.
#[derive(Deserialize)]
struct Activity {
    before: Option<String>,
    after: Option<String>,
    timestamp: String,
    #[serde(rename = "activity_type")]
    kind: String,
    actor: Option<HubUser>,
}

/// A diff version of a merge request, as GitLab lists them.
#[derive(Deserialize)]
struct Version {
    head_commit_sha: Option<String>,
    created_at: String,
}

/// What the body of Forgejo's timeline entry of a push says, as JSON.
#[derive(Deserialize)]
struct Pushed {
    #[serde(default)]
    is_force_push: bool,
    #[serde(default)]
    commit_ids: Vec<String>,
}

/// The pushes one page of `forge`'s lists, newest first on GitHub and
/// GitLab and oldest first on Forgejo, and how many items it lists in
/// all: GitHub's activity of a branch deleted and Forgejo's timeline's
/// other entries are passed over.
fn pushes(forge: Forge, body: &[u8]) -> Result<(Vec<PushRecord>, usize), Error> {
    match forge {
        Forge::GitHub => {
            let activities: Vec<Activity> = json(body)?;
            let listed = activities.len();
            let read = activities
                .into_iter()
                .filter(|activity| activity.kind != DELETION)
                .map(|activity| {
                    Ok(PushRecord {
                        at: at(&activity.timestamp)?,
                        before: activity.before.filter(|before| before != NO_COMMIT),
                        after: activity.after,
                        forced: Some(activity.kind == FORCE_PUSH),
                        actor: activity.actor.map(Account::from),
                    })
                })
                .collect::<Result<_, Error>>()?;
            Ok((read, listed))
        }
        Forge::GitLab => {
            let versions: Vec<Version> = json(body)?;
            let listed = versions.len();
            let read = versions
                .into_iter()
                .map(|version| {
                    Ok(PushRecord {
                        at: at(&version.created_at)?,
                        before: None,
                        after: version.head_commit_sha,
                        forced: None,
                        actor: None,
                    })
                })
                .collect::<Result<_, Error>>()?;
            Ok((read, listed))
        }
        Forge::Forgejo => {
            let entries: Vec<Entry> = json(body)?;
            let listed = entries.len();
            let read = entries
                .into_iter()
                .filter(|entry| entry.kind == PULL_PUSH)
                .map(|entry| {
                    let pushed: Pushed =
                        json(entry.body.as_deref().unwrap_or_default().as_bytes())?;
                    // A forced push names the head it moved from and the
                    // one it left; any other the commits it brought, oldest
                    // first: the last of each is the head it left.
                    let commits = pushed.commit_ids;
                    let before = commits.first().filter(|_| pushed.is_force_push).cloned();
                    Ok(PushRecord {
                        at: at(&entry.created_at)?,
                        after: commits.last().cloned(),
                        before,
                        forced: Some(pushed.is_force_push),
                        actor: entry.user.map(Account::from),
                    })
                })
                .collect::<Result<_, Error>>()?;
            Ok((read, listed))
        }
    }
}

impl Repository {
    /// The flow that lists the labels added to what `on` names and taken
    /// off it, oldest first: GitHub's events of an issue, of which those
    /// of a label alone are read, GitLab's label events, and Forgejo's
    /// timeline, of which its label entries alone are read. A label since
    /// deleted, which GitLab names no label of, is passed over. Nothing
    /// where there is no such issue or pull request.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where the number is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn label_events(&self, on: On) -> Result<List<LabelEvent>, Error> {
        let (number, kept) = match on {
            On::Issue(number) => (numbered(number)?, "issues"),
            On::Pull(number) => (numbered(number)?, "merge_requests"),
        };
        let size = self.api().read_within().page_on(self.forge());
        let tail = match self.forge() {
            Forge::GitHub => format!("/issues/{number}/events?per_page={size}"),
            Forge::GitLab => {
                format!("/{kept}/{number}/resource_label_events?per_page={size}")
            }
            Forge::Forgejo => format!("/issues/{number}/timeline?limit={size}"),
        };
        Ok(List::new(self, &tail, labels))
    }

    /// The flow that lists the pushes to `pull`'s head branch: GitHub's
    /// activity of the branch in the repository it is in, a fork's where it
    /// is one, newest first; GitLab's diff versions of the merge request,
    /// newest first, each a push; and Forgejo's timeline of the pull
    /// request, of which its push entries alone are read, oldest first.
    /// GitHub keeps a repository's activity for a while alone, so an older
    /// push may be left out. Nothing where there is no such branch,
    /// repository or pull request.
    ///
    /// # Errors
    ///
    /// [`Kind::Missing`] on GitHub where `pull` names no head branch or no
    /// repository it is in, as where that repository is gone;
    /// [`Kind::BadRepository`] and [`Kind::BadName`] where they cannot be
    /// asked for.
    pub fn pushes(&self, pull: &PullRequest) -> Result<List<PushRecord>, Error> {
        let size = self.api().read_within().page_on(self.forge());
        let number = numbered(pull.number())?;
        match self.forge() {
            Forge::GitHub => {
                let (Some(path), Some(branch)) = (pull.head_repository(), pull.head()) else {
                    return Err(Error::new(Kind::Missing));
                };
                let head = self.api().repository(path)?;
                let reference = queried(&format!("refs/heads/{branch}"))?;
                let tail = format!("/activity?ref={reference}&direction=desc&per_page={size}");
                Ok(List::new(&head, &tail, pushes))
            }
            Forge::GitLab => {
                let tail = format!("/merge_requests/{number}/versions?per_page={size}");
                Ok(List::new(self, &tail, pushes))
            }
            Forge::Forgejo => {
                let tail = format!("/issues/{number}/timeline?limit={size}");
                Ok(List::new(self, &tail, pushes))
            }
        }
    }
}

#[cfg(test)]
mod tests;
