//! A comment written, edited or deleted, on whatever it is on.

use serde::Deserialize;
use serde::de::IgnoredAny;

use super::told::{Told, sourced, told};
use super::wrote;
use crate::account::{Account, HubUser, LabUser};
use crate::answer::{Counted, hook_at, hook_at_any, json, number};
use crate::api::Forge;
use crate::comment::{Comment, HubComment};
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};

/// The event GitLab names a note that not everyone may read by.
pub(super) const CONFIDENTIAL: &str = "Confidential Note Hook";

/// What the body of such a note's event names it.
const CONFIDENTIAL_TYPE: &str = "confidential_note";

/// What a comment event did, as each forge's actions are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommentAction {
    /// Wrote it: `created`, and GitLab's `create`, which an older GitLab sends
    /// with no action.
    Created,
    /// Edited it: `edited`, and GitLab's `update`.
    Edited,
    /// Deleted it, on GitHub and Forgejo: `deleted`.
    Deleted,
    /// Anything else, which the event's [`said`](CommentEvent::said) names.
    Other,
}

impl CommentAction {
    /// Every one, in this order.
    pub const ALL: [Self; 4] = [Self::Created, Self::Edited, Self::Deleted, Self::Other];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Edited => "edited",
            Self::Deleted => "deleted",
            Self::Other => "other",
        }
    }

    /// The action `forge` names `said`.
    fn named(forge: Forge, said: &str) -> Self {
        match (forge, said) {
            (Forge::GitLab, "create" | "") | (Forge::GitHub | Forge::Forgejo, "created") => {
                Self::Created
            }
            (Forge::GitLab, "update") | (Forge::GitHub | Forge::Forgejo, "edited") => Self::Edited,
            (Forge::GitHub | Forge::Forgejo, "deleted") => Self::Deleted,
            _ => Self::Other,
        }
    }
}

/// What a comment is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CommentOn {
    /// An issue.
    Issue,
    /// A pull request, or GitLab's merge request, or a line of one.
    Pull,
    /// A commit.
    Commit,
    /// One of GitLab's snippets.
    Snippet,
    /// Anything else, such as a design of a GitLab issue.
    Other,
}

impl CommentOn {
    /// Every one, in this order.
    pub const ALL: [Self; 5] = [
        Self::Issue,
        Self::Pull,
        Self::Commit,
        Self::Snippet,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Issue => "issue",
            Self::Pull => "pull",
            Self::Commit => "commit",
            Self::Snippet => "snippet",
            Self::Other => "other",
        }
    }
}

/// What a comment is on, as the delivery names it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    on: CommentOn,
    number: Option<u64>,
    title: Option<String>,
    url: Option<String>,
    sha: Option<String>,
}

/// A comment's event: GitHub's, Forgejo's and Gitea's `issue_comment`,
/// GitHub's `pull_request_review_comment` and `commit_comment`, and GitLab's
/// `Note Hook` and `Confidential Note Hook`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentEvent {
    source: RepositoryInfo,
    told: Told,
    action: CommentAction,
    comment: Comment,
    confidential: bool,
    target: Target,
}

told!(CommentEvent);
sourced!(CommentEvent);

impl CommentEvent {
    /// What it did to the comment.
    #[must_use]
    pub const fn action(&self) -> CommentAction {
        self.action
    }

    /// The comment, as it is after the event, or as it was where the event
    /// deleted it. GitLab's hook names its author by an id, so its author is
    /// named only where they acted, as who wrote it did.
    #[must_use]
    pub const fn comment(&self) -> &Comment {
        &self.comment
    }

    /// Whether GitLab says that not everyone who may see the project may read
    /// it: an internal note, or a note on a confidential issue. A caller that
    /// tells others of comments leaves it out.
    #[must_use]
    pub const fn confidential(&self) -> bool {
        self.confidential
    }

    /// What it is on.
    #[must_use]
    pub const fn on(&self) -> CommentOn {
        self.target.on
    }

    /// The number of the issue or the pull request it is on, or the id of the
    /// snippet.
    #[must_use]
    pub const fn number(&self) -> Option<u64> {
        self.target.number
    }

    /// The title of what it is on, where that has one.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.target.title.as_deref()
    }

    /// The web page of what it is on, where the forge names it.
    #[must_use]
    pub fn target_url(&self) -> Option<&str> {
        self.target.url.as_deref()
    }

    /// The commit it is on, or that the lines it is on are of.
    #[must_use]
    pub fn sha(&self) -> Option<&str> {
        self.target.sha.as_deref()
    }
}

/// The issue or the pull request a comment names.
#[derive(Deserialize)]
struct HubNamed {
    #[serde(deserialize_with = "number")]
    number: u64,
    title: String,
    html_url: Option<String>,
    /// There where the issue is a pull request.
    pull_request: Option<IgnoredAny>,
}

impl HubNamed {
    /// It as what a comment is `on`, of the commit `sha` where it names one.
    fn target(self, on: CommentOn, sha: Option<String>) -> Target {
        Target {
            on,
            number: Some(self.number),
            title: Some(self.title),
            url: self.html_url,
            sha,
        }
    }
}

/// The commit a comment names, where it is on one.
#[derive(Deserialize)]
struct HubAt {
    commit_id: Option<String>,
}

/// A comment's event, as GitHub, Forgejo and Gitea send it, the comment read
/// as `T`.
#[derive(Deserialize)]
struct HubEvent<T> {
    action: String,
    comment: T,
    issue: Option<HubNamed>,
    pull_request: Option<HubNamed>,
    /// Whether the issue is a pull request, as Forgejo says it.
    #[serde(default)]
    is_pull: bool,
    repository: HubInfo,
    sender: Option<HubUser>,
}

/// A note, as GitLab's hook describes it.
#[derive(Deserialize)]
struct LabNote {
    #[serde(deserialize_with = "number")]
    id: u64,
    note: Option<String>,
    author_id: Option<Counted>,
    created_at: String,
    updated_at: Option<String>,
    url: Option<String>,
    action: Option<String>,
    #[serde(default)]
    system: bool,
    #[serde(default)]
    internal: bool,
}

/// The issue or the merge request GitLab's note is on.
#[derive(Deserialize)]
struct LabNamed {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    url: Option<String>,
}

/// The commit GitLab's note is on.
#[derive(Deserialize)]
struct LabCommit {
    id: String,
    title: Option<String>,
    url: Option<String>,
}

/// The snippet GitLab's note is on.
#[derive(Deserialize)]
struct LabSnippet {
    #[serde(deserialize_with = "number")]
    id: u64,
    title: Option<String>,
    url: Option<String>,
}

/// A note's event, as GitLab's `Note Hook` sends it.
#[derive(Deserialize)]
struct LabEvent {
    event_type: Option<String>,
    user: Option<LabUser>,
    project: LabInfo,
    object_attributes: LabNote,
    issue: Option<LabNamed>,
    merge_request: Option<LabNamed>,
    commit: Option<LabCommit>,
    snippet: Option<LabSnippet>,
}

impl LabEvent {
    /// The event it is, named `name`. Any one word that a note is not for
    /// everyone is enough, so none of them left out tells others of it.
    fn read(self, name: &str) -> Result<CommentEvent, Error> {
        let confidential = name == CONFIDENTIAL
            || self.event_type.as_deref() == Some(CONFIDENTIAL_TYPE)
            || self.object_attributes.internal;
        let note = self.object_attributes;
        let said = note.action.unwrap_or_default();
        let action = CommentAction::named(Forge::GitLab, &said);
        let actor = self.user.map(Account::from);
        let author = actor
            .clone()
            .filter(|acted| action == CommentAction::Created || wrote(acted, note.author_id));
        let named = |on: CommentOn, named: LabNamed| Target {
            on,
            number: Some(named.iid),
            title: Some(named.title),
            url: named.url,
            sha: None,
        };
        let target = match (self.merge_request, self.issue, self.commit, self.snippet) {
            (Some(pull), ..) => named(CommentOn::Pull, pull),
            (None, Some(issue), ..) => named(CommentOn::Issue, issue),
            (None, None, Some(commit), _) => Target {
                on: CommentOn::Commit,
                number: None,
                title: commit.title,
                url: commit.url,
                sha: Some(commit.id),
            },
            (None, None, None, Some(snippet)) => Target {
                on: CommentOn::Snippet,
                number: Some(snippet.id),
                title: snippet.title,
                url: snippet.url,
                sha: None,
            },
            (None, None, None, None) => Target::other(),
        };
        Ok(CommentEvent {
            source: self.project.read(),
            told: Told { said, actor },
            action,
            confidential,
            comment: Comment {
                id: note.id,
                body: note.note.unwrap_or_default(),
                author,
                url: note.url,
                created: hook_at(&note.created_at)?,
                updated: hook_at_any(note.updated_at.as_deref())?,
                system: note.system,
            },
            target,
        })
    }
}

impl Target {
    /// What none of the things read here is.
    const fn other() -> Self {
        Self {
            on: CommentOn::Other,
            number: None,
            title: None,
            url: None,
            sha: None,
        }
    }
}

/// The comment event `forge` sent as `body`, named `name`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, name: &str, body: &[u8]) -> Result<CommentEvent, Error> {
    if forge == Forge::GitLab {
        return json::<LabEvent>(body)?.read(name);
    }
    let at: HubEvent<HubAt> = json(body)?;
    let event: HubEvent<HubComment> = json(body)?;
    let sha = at.comment.commit_id.filter(|sha| !sha.is_empty());
    let target = match (event.issue, event.pull_request) {
        (Some(issue), _) if event.is_pull || issue.pull_request.is_some() => {
            issue.target(CommentOn::Pull, sha)
        }
        (Some(issue), _) => issue.target(CommentOn::Issue, sha),
        (None, Some(pull)) => pull.target(CommentOn::Pull, sha),
        (None, None) if sha.is_some() => Target {
            on: CommentOn::Commit,
            sha,
            ..Target::other()
        },
        (None, None) => Target::other(),
    };
    Ok(CommentEvent {
        source: event.repository.read(forge),
        action: CommentAction::named(forge, &event.action),
        told: Told {
            said: event.action,
            actor: event.sender.map(Account::from),
        },
        comment: event.comment.read()?,
        confidential: false,
        target,
    })
}
