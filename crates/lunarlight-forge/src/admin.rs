//! What a repository and an owner allow their workflows: the token's
//! permissions, the actions that may run, and those selected.
//!
//! These are GitHub's Actions settings, read as GitHub's REST API answers
//! them to a token that may administer the repository or the
//! organization. A word GitHub adds is never read as allowing more than
//! the words known: an unknown default permission reads as read-only, and
//! an unknown policy of allowed actions as none known, its word kept.

use lunarlight_http::{Method, Request};
use serde::Deserialize;

use crate::answer::json;
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::owner::{Owner, OwnerKind};
use crate::repository::Repository;
use crate::single::Get;

/// The word GitHub writes for a default token that may write.
const WRITE: &str = "write";

/// The word GitHub writes for an organization whose repositories may run
/// no workflow.
const NO_REPOSITORY: &str = "none";

/// The word GitHub writes for an organization whose selected repositories
/// alone may run workflows.
const SELECTED_REPOSITORIES: &str = "selected";

/// What the token a repository's workflows are handed may do by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkflowPermissions {
    writes: bool,
    approves: bool,
}

impl WorkflowPermissions {
    /// Whether it may write the repository's contents and the rest a
    /// workflow's token may write, where a workflow sets no permissions of
    /// its own; else it may only read them.
    #[must_use]
    pub const fn writes(&self) -> bool {
        self.writes
    }

    /// Whether it may approve a pull request, or ask for its changes.
    #[must_use]
    pub const fn approves(&self) -> bool {
        self.approves
    }
}

/// Which actions a repository's or an organization's workflows may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AllowedActions {
    /// Any action.
    All,
    /// Only those of the same owner, or of its enterprise.
    LocalOnly,
    /// Only those [`SelectedActions`] lists.
    Selected,
}

impl AllowedActions {
    /// Every policy, in this order.
    pub const ALL: [Self; 3] = [Self::All, Self::LocalOnly, Self::Selected];

    /// Its name, as each language writes it, and as GitHub writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::LocalOnly => "local_only",
            Self::Selected => "selected",
        }
    }
}

/// Whether a repository's or an organization's workflows may run, and
/// which actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionsPermissions {
    enabled: bool,
    selected_repositories: bool,
    allowed: Option<AllowedActions>,
    said: Option<String>,
    sha_pinning_required: bool,
}

impl ActionsPermissions {
    /// Whether any workflow may run: a repository's, or one of the
    /// organization's repositories at least.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Whether only the repositories the organization selected may run
    /// workflows; never of a repository.
    #[must_use]
    pub const fn selected_repositories(&self) -> bool {
        self.selected_repositories
    }

    /// Which actions they may run, where GitHub names a policy known: none
    /// where it names none, as where workflows may not run, or one past
    /// these, which [`said`](Self::said) holds.
    #[must_use]
    pub const fn allowed(&self) -> Option<AllowedActions> {
        self.allowed
    }

    /// The policy as GitHub named it, where it named one.
    #[must_use]
    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    /// Whether an action must be named by a full commit sha to run.
    #[must_use]
    pub const fn sha_pinning_required(&self) -> bool {
        self.sha_pinning_required
    }
}

/// The actions a policy of [`AllowedActions::Selected`] lets run, beside
/// those of the same owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedActions {
    github_owned: bool,
    verified: bool,
    patterns: Vec<String>,
}

impl SelectedActions {
    /// Whether GitHub's own actions may run, those of `actions` and
    /// `github`.
    #[must_use]
    pub const fn github_owned(&self) -> bool {
        self.github_owned
    }

    /// Whether the actions of creators GitHub verified may run.
    #[must_use]
    pub const fn verified(&self) -> bool {
        self.verified
    }

    /// The patterns of the others that may run, such as
    /// `octo-org/*@v2`, a `!` before one that may not, in the order GitHub
    /// lists them.
    #[must_use]
    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }
}

/// The default permissions, as GitHub writes them.
#[derive(Deserialize)]
struct HubWorkflow {
    default_workflow_permissions: String,
    #[serde(default)]
    can_approve_pull_request_reviews: bool,
}

/// A repository's or an organization's Actions permissions, as GitHub
/// writes them.
#[derive(Deserialize)]
struct HubActions {
    enabled: Option<bool>,
    enabled_repositories: Option<String>,
    allowed_actions: Option<String>,
    #[serde(default)]
    sha_pinning_required: bool,
}

/// The actions selected, as GitHub writes them.
#[derive(Deserialize)]
struct HubSelected {
    #[serde(default, rename = "github_owned_allowed")]
    github_owned: bool,
    #[serde(default, rename = "verified_allowed")]
    verified: bool,
    #[serde(default, rename = "patterns_allowed")]
    patterns: Vec<String>,
}

/// The default permissions `body` holds.
fn workflow(_: Forge, body: &[u8]) -> Result<Option<WorkflowPermissions>, Error> {
    let read: HubWorkflow = json(body)?;
    Ok(Some(WorkflowPermissions {
        writes: read.default_workflow_permissions == WRITE,
        approves: read.can_approve_pull_request_reviews,
    }))
}

/// The Actions permissions `body` holds: a repository's, which says
/// whether it is `enabled`, or an organization's, which says which of its
/// repositories are.
///
/// # Errors
///
/// [`Kind::Malformed`] where it says neither.
fn actions(_: Forge, body: &[u8]) -> Result<Option<ActionsPermissions>, Error> {
    let read: HubActions = json(body)?;
    let (enabled, selected_repositories) = match (read.enabled, read.enabled_repositories) {
        (Some(enabled), None) => (enabled, false),
        (None, Some(repositories)) => (
            repositories != NO_REPOSITORY,
            repositories == SELECTED_REPOSITORIES,
        ),
        _ => return Err(Error::new(Kind::Malformed)),
    };
    let allowed = read.allowed_actions.as_deref().and_then(|said| {
        AllowedActions::ALL
            .into_iter()
            .find(|allowed| allowed.name() == said)
    });
    Ok(Some(ActionsPermissions {
        enabled,
        selected_repositories,
        allowed,
        said: read.allowed_actions,
        sha_pinning_required: read.sha_pinning_required,
    }))
}

/// The actions selected `body` holds.
fn selected(_: Forge, body: &[u8]) -> Result<Option<SelectedActions>, Error> {
    let read: HubSelected = json(body)?;
    Ok(Some(SelectedActions {
        github_owned: read.github_owned,
        verified: read.verified,
        patterns: read.patterns,
    }))
}

/// Where a repository's or an organization's Actions permissions are,
/// below it.
const PERMISSIONS: &str = "/actions/permissions";

/// Where its actions selected are, below it.
const SELECTED: &str = "/actions/permissions/selected-actions";

impl Repository {
    /// Whether it is on GitHub, which alone has these settings.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is not.
    fn actions_settings(&self) -> Result<(), Error> {
        if self.forge() == Forge::GitHub {
            Ok(())
        } else {
            Err(Error::new(Kind::Unsupported))
        }
    }

    /// The flow that reads what the token its workflows are handed may do
    /// by default: it, or nothing where GitHub shows the token none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo.
    pub fn workflow_permissions(&self) -> Result<Get<WorkflowPermissions>, Error> {
        self.actions_settings()?;
        let tail = format!("{PERMISSIONS}/workflow");
        Ok(Get::new(Forge::GitHub, self.get(&tail), workflow))
    }

    /// The flow that reads whether its workflows may run, and which
    /// actions: it, or nothing where GitHub shows the token none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo.
    pub fn actions_permissions(&self) -> Result<Get<ActionsPermissions>, Error> {
        self.actions_settings()?;
        Ok(Get::new(Forge::GitHub, self.get(PERMISSIONS), actions))
    }

    /// The flow that reads the actions its policy of
    /// [`AllowedActions::Selected`] lets run: them, or nothing where GitHub
    /// shows the token none. GitHub refuses where its policy is another.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo.
    pub fn selected_actions(&self) -> Result<Get<SelectedActions>, Error> {
        self.actions_settings()?;
        Ok(Get::new(Forge::GitHub, self.get(SELECTED), selected))
    }
}

impl Owner {
    /// The URL of `tail` below it, an organization on GitHub.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, and for a user, whose
    /// repositories each hold their own.
    fn actions_settings(&self, tail: &str) -> Result<Request, Error> {
        if self.forge() != Forge::GitHub || self.kind() != OwnerKind::Organization {
            return Err(Error::new(Kind::Unsupported));
        }
        let url = format!("{}{tail}", self.url());
        Ok(self.api().request(Method::Get, url))
    }

    /// The flow that reads which of its repositories may run workflows,
    /// and which actions: it, or nothing where GitHub shows the token none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, and for a user.
    pub fn actions_permissions(&self) -> Result<Get<ActionsPermissions>, Error> {
        let request = self.actions_settings(PERMISSIONS)?;
        Ok(Get::new(Forge::GitHub, request, actions))
    }

    /// The flow that reads the actions its policy of
    /// [`AllowedActions::Selected`] lets run: them, or nothing where GitHub
    /// shows the token none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, and for a user.
    pub fn selected_actions(&self) -> Result<Get<SelectedActions>, Error> {
        let request = self.actions_settings(SELECTED)?;
        Ok(Get::new(Forge::GitHub, request, selected))
    }
}

#[cfg(test)]
mod tests;
