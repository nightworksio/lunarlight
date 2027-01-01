//! A push: the reference it moved, from what to what, and the commits it
//! brought, with every path they changed.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::{EventLimits, either};
use crate::account::Account;
use crate::answer::{Counted, at_any, hook_at};
use crate::api::Forge;
use crate::commit::{Commit, Person};
use crate::error::Error;
use crate::info::{HubInfo, LabInfo, RepositoryInfo};

/// What a reference to a branch starts with.
const BRANCHES: &str = "refs/heads/";
/// What a reference to a tag starts with.
const TAGS: &str = "refs/tags/";

/// A push, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    source: RepositoryInfo,
    reference: String,
    before: String,
    after: String,
    commits: Vec<PushedCommit>,
    paths: Vec<String>,
    total: Option<u64>,
    cut_short: bool,
}

impl Push {
    /// The full path of the repository it was pushed to: `owner/name`, or
    /// a GitLab project's path through its groups.
    #[must_use]
    pub fn repository(&self) -> &str {
        self.source.path()
    }

    /// The repository it was pushed to, as the delivery describes it: its
    /// id, its page, who may see it and the rest a caller routes or filters
    /// by, each where the forge says.
    #[must_use]
    pub const fn source(&self) -> &RepositoryInfo {
        &self.source
    }

    /// The reference it moved, in full: `refs/heads/main`,
    /// `refs/tags/v1.2.0`.
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// The branch it moved, where its reference is a branch's.
    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.reference.strip_prefix(BRANCHES)
    }

    /// The tag it moved, where its reference is a tag's: GitLab's `Tag
    /// Push Hook`, and a tag pushed to the others.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        self.reference.strip_prefix(TAGS)
    }

    /// The commit the reference was at before, all zeros where it made the
    /// reference.
    #[must_use]
    pub fn before(&self) -> &str {
        &self.before
    }

    /// The commit the reference is at after, all zeros where it removed
    /// the reference.
    #[must_use]
    pub fn after(&self) -> &str {
        &self.after
    }

    /// Whether it made the reference: it was at no commit before, which
    /// every forge writes as all zeros.
    #[must_use]
    pub fn created(&self) -> bool {
        zeros(&self.before)
    }

    /// Whether it removed the reference: it is at no commit after.
    #[must_use]
    pub fn deleted(&self) -> bool {
        zeros(&self.after)
    }

    /// The commits it lists, oldest first, as the forge lists them, and no
    /// more than [`EventLimits::most_commits`].
    #[must_use]
    pub fn commits(&self) -> &[PushedCommit] {
        &self.commits
    }

    /// Every path those commits added, modified or removed, each once, in
    /// the order they first name it: each commit's added paths, then its
    /// modified ones, then its removed ones. Where [`cut_short`] holds, the
    /// commits left out may have changed others.
    ///
    /// [`cut_short`]: Self::cut_short
    #[must_use]
    pub fn paths(&self) -> &[String] {
        &self.paths
    }

    /// How many commits were pushed, where the forge says: GitLab's
    /// `total_commits_count`, and Forgejo's and Gitea's `total_commits`.
    /// GitHub says nothing.
    #[must_use]
    pub const fn total(&self) -> Option<u64> {
        self.total
    }

    /// Whether its commits may be fewer than were pushed, so that what
    /// they changed is not all the push changed, and a caller who needs it
    /// all compares `before` with `after` through the forge's API. It
    /// holds where the forge says more were pushed than it lists, where
    /// GitHub, which does not say, lists as many as it lists at most, and
    /// where more are listed than are read.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }
}

/// A commit a push lists, with the paths it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushedCommit {
    commit: Commit,
    added: Vec<String>,
    modified: Vec<String>,
    removed: Vec<String>,
}

impl PushedCommit {
    /// The commit: its sha, message, author and web page, the time the
    /// forge gives it as its author's, the committer where the forge names
    /// one, and the login GitHub, Forgejo and Gitea matched its author to.
    /// A push names no parents.
    #[must_use]
    pub const fn commit(&self) -> &Commit {
        &self.commit
    }

    /// The paths it added.
    #[must_use]
    pub fn added(&self) -> &[String] {
        &self.added
    }

    /// The paths it modified.
    #[must_use]
    pub fn modified(&self) -> &[String] {
        &self.modified
    }

    /// The paths it removed.
    #[must_use]
    pub fn removed(&self) -> &[String] {
        &self.removed
    }
}

/// Whether `sha` names no commit, as every forge writes that: all zeros.
fn zeros(sha: &str) -> bool {
    !sha.is_empty() && sha.bytes().all(|byte| byte == b'0')
}

/// Someone a pushed commit names.
#[derive(Deserialize)]
struct Who {
    name: String,
    email: String,
    username: Option<String>,
}

/// A commit, as a push lists it on every forge: GitLab names no
/// committer and no login.
#[derive(Deserialize)]
struct WireCommit {
    id: String,
    message: String,
    url: Option<String>,
    timestamp: Option<String>,
    author: Option<Who>,
    committer: Option<Who>,
    added: Option<Vec<String>>,
    modified: Option<Vec<String>>,
    removed: Option<Vec<String>>,
}

impl WireCommit {
    /// The commit, its time read as `forge` writes one.
    fn read(self, forge: Forge) -> Result<PushedCommit, Error> {
        let at = match (forge, self.timestamp.as_deref()) {
            (Forge::GitLab, Some(text)) => Some(hook_at(text)?),
            (_, text) => at_any(text)?,
        };
        let account =
            |who: Option<&Who>| who.and_then(|who| who.username.clone()).map(Account::named);
        let author_account = account(self.author.as_ref());
        let committer_account = account(self.committer.as_ref());
        let person = |who: Who, at| Person {
            name: who.name,
            email: who.email,
            at,
        };
        Ok(PushedCommit {
            commit: Commit {
                sha: self.id,
                message: self.message,
                author: self.author.map(|author| person(author, at)),
                committer: self.committer.map(|committer| person(committer, None)),
                author_account,
                committer_account,
                parents: Vec::new(),
                url: self.url,
                verified: None,
            },
            added: self.added.unwrap_or_default(),
            modified: self.modified.unwrap_or_default(),
            removed: self.removed.unwrap_or_default(),
        })
    }
}

/// A push, as GitHub, Forgejo and Gitea send it.
#[derive(Deserialize)]
struct HubPush {
    #[serde(rename = "ref")]
    reference: String,
    before: String,
    after: String,
    commits: Option<Vec<WireCommit>>,
    total_commits: Option<Counted>,
    repository: HubInfo,
}

/// A push, as GitLab's `Push Hook` and `Tag Push Hook` send it.
#[derive(Deserialize)]
struct LabPush {
    #[serde(rename = "ref")]
    reference: String,
    before: String,
    after: String,
    commits: Option<Vec<WireCommit>>,
    total_commits_count: Option<Counted>,
    project: LabInfo,
}

/// What every forge's push says, before it is read.
struct Said {
    source: RepositoryInfo,
    reference: String,
    before: String,
    after: String,
    commits: Vec<WireCommit>,
    total: Option<u64>,
}

impl Said {
    /// What a push of `forge`, GitHub or Forgejo, says.
    fn hub(forge: Forge, push: HubPush) -> Self {
        Self {
            source: push.repository.read(forge),
            reference: push.reference,
            before: push.before,
            after: push.after,
            commits: push.commits.unwrap_or_default(),
            total: push.total_commits.map(|total| total.0),
        }
    }

    /// What a push of GitLab's says.
    fn lab(push: LabPush) -> Self {
        Self {
            source: push.project.read(),
            reference: push.reference,
            before: push.before,
            after: push.after,
            commits: push.commits.unwrap_or_default(),
            total: push.total_commits_count.map(|total| total.0),
        }
    }
}

/// The push `forge` sent as `body`, its commits read within `limits`.
///
/// # Errors
///
/// [`Kind::Malformed`](crate::Kind::Malformed) where it is not one.
pub(super) fn read(forge: Forge, body: &[u8], limits: &EventLimits) -> Result<Push, Error> {
    let said = either(
        forge,
        body,
        |push: HubPush| Ok(Said::hub(forge, push)),
        |push: LabPush| Ok(Said::lab(push)),
    )?;
    let listed = said.commits.len();
    // A total too large for this machine's sizes is more than it lists.
    let fewer = said
        .total
        .is_some_and(|total| !usize::try_from(total).is_ok_and(|total| total <= listed));
    let full = forge == Forge::GitHub && listed >= limits.github_pushed;
    // Every commit listed is read, so that a body is refused alike whatever
    // the limit, and those past it are left out after.
    let mut commits: Vec<PushedCommit> = said
        .commits
        .into_iter()
        .map(|commit| commit.read(forge))
        .collect::<Result<_, _>>()?;
    commits.truncate(limits.commits);
    let paths = changed(&commits);
    Ok(Push {
        source: said.source,
        reference: said.reference,
        before: said.before,
        after: said.after,
        cut_short: fewer || full || listed > limits.commits,
        commits,
        paths,
        total: said.total,
    })
}

/// Every path `commits` added, modified or removed, each once, in the order
/// they first name it.
fn changed(commits: &[PushedCommit]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    commits
        .iter()
        .flat_map(|commit| [&commit.added, &commit.modified, &commit.removed])
        .flatten()
        .filter(|path| seen.insert(path.as_str()))
        .cloned()
        .collect()
}
