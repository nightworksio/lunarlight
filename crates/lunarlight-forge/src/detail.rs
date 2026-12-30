//! What a pull request's read says beside its title, its state and its
//! branches: its id in GitHub's GraphQL API, the repositories its branches
//! are in, who is asked to review it, whether and how it can merge, and
//! the pipeline of its head, each where its forge says it. A merge queue
//! weighs these before it hands a pull request on, and a forge that says
//! nothing of one leaves it none.

use serde::Deserialize;

use crate::account::Account;
use crate::answer::number;
use crate::api::Forge;
use crate::error::Error;
use crate::owned::Visibility;
use crate::pull::{PullRequest, one};
use crate::repository::{Repository, numbered};
use crate::single::Get;

/// The pipeline GitLab ran on a merge request's head, as its read names
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadPipeline {
    id: u64,
    sha: String,
    status: String,
}

impl HeadPipeline {
    /// GitLab's number of the pipeline.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The commit it ran on: the head it proves, which may be older than
    /// the merge request's head where a push came after it.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// Where it stands, in GitLab's own word, such as `running` or
    /// `success`.
    #[must_use]
    pub fn status(&self) -> &str {
        &self.status
    }
}

/// A pipeline, as GitLab names a merge request's head pipeline.
#[derive(Deserialize)]
pub(crate) struct LabPipeline {
    #[serde(deserialize_with = "number")]
    id: u64,
    sha: String,
    status: String,
}

impl From<LabPipeline> for HeadPipeline {
    fn from(pipeline: LabPipeline) -> Self {
        Self {
            id: pipeline.id,
            sha: pipeline.sha,
            status: pipeline.status,
        }
    }
}

/// A milestone, as a pull request names the one it is in.
#[derive(Deserialize)]
pub(crate) struct Titled {
    pub(crate) title: String,
}

/// What a pull request's read says beside its title, its state and its
/// branches, each none where its forge does not say it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Detail {
    pub(crate) node_id: Option<String>,
    pub(crate) head_repository: Option<String>,
    pub(crate) source_project: Option<u64>,
    pub(crate) target_project: Option<u64>,
    pub(crate) fork: Option<bool>,
    pub(crate) reviewers: Option<Vec<Account>>,
    pub(crate) requested_teams: Option<Vec<String>>,
    pub(crate) milestone: Option<String>,
    pub(crate) association: Option<String>,
    pub(crate) mergeable: Option<bool>,
    pub(crate) merge_state: Option<String>,
    pub(crate) conflicts: Option<bool>,
    pub(crate) auto_merge: Option<bool>,
    pub(crate) head_pipeline: Option<HeadPipeline>,
    pub(crate) diverged: Option<u64>,
    pub(crate) merge_base: Option<String>,
    pub(crate) repository_id: Option<u64>,
    pub(crate) base_visibility: Option<Visibility>,
    pub(crate) locked: bool,
}

#[cfg(feature = "events")]
impl Detail {
    /// What a webhook's GitLab merge request whose `state` is `said` says:
    /// that it is locked, where it is, its `reviewers` and where its merge
    /// stands.
    pub(crate) fn lab(
        said: &str,
        reviewers: Option<Vec<Account>>,
        merge_state: Option<String>,
    ) -> Box<Self> {
        Box::new(Self {
            locked: said == LOCKED,
            reviewers,
            merge_state,
            ..Self::default()
        })
    }
}

/// GitLab's state of a merge request that is being merged.
pub(crate) const LOCKED: &str = "locked";

impl PullRequest {
    /// Its id in GitHub's GraphQL API, which a mutation names it by, such
    /// as the one that hands it to the merge queue; GitLab and Forgejo name
    /// none.
    #[must_use]
    pub fn node_id(&self) -> Option<&str> {
        self.detail.node_id.as_deref()
    }

    /// The full path of the repository its head branch is in, on GitHub and
    /// Forgejo: another owner's fork where it is one, and none where that
    /// repository is gone.
    #[must_use]
    pub fn head_repository(&self) -> Option<&str> {
        self.detail.head_repository.as_deref()
    }

    /// GitLab's number of the project its source branch is in.
    #[must_use]
    pub const fn source_project(&self) -> Option<u64> {
        self.detail.source_project
    }

    /// GitLab's number of the project it is to be merged into.
    #[must_use]
    pub const fn target_project(&self) -> Option<u64> {
        self.detail.target_project
    }

    /// Whether its head is in a repository other than its base, a fork:
    /// told by their paths on GitHub and Forgejo, in any ASCII case, and by
    /// the projects' numbers on GitLab; none where the forge names either
    /// not.
    #[must_use]
    pub const fn fork(&self) -> Option<bool> {
        self.detail.fork
    }

    /// Who is asked to review it: GitHub's and Forgejo's requested
    /// reviewers, who have not yet, and GitLab's reviewers, who may have.
    /// None of them where nobody is asked, and nothing where the forge did
    /// not say: a caller that acts where nobody is asked is not to take the
    /// one for the other.
    #[must_use]
    pub fn reviewers(&self) -> Option<&[Account]> {
        self.detail.reviewers.as_deref()
    }

    /// The teams asked to review it, each by its slug, on GitHub: none of
    /// them where no team is asked, and nothing where the forge did not say.
    /// GitLab asks no group so, and Forgejo's teams have no slug.
    #[must_use]
    pub fn requested_teams(&self) -> Option<&[String]> {
        self.detail.requested_teams.as_deref()
    }

    /// The title of the milestone it is in, where it is in one.
    #[must_use]
    pub fn milestone(&self) -> Option<&str> {
        self.detail.milestone.as_deref()
    }

    /// How its author is tied to the repository, in GitHub's own word, such
    /// as `MEMBER` or `FIRST_TIME_CONTRIBUTOR`.
    #[must_use]
    pub fn association(&self) -> Option<&str> {
        self.detail.association.as_deref()
    }

    /// Whether GitHub or Forgejo can merge it as it stands: none while
    /// GitHub works it out, which a listing never waits for, so a read of
    /// it alone says.
    #[must_use]
    pub const fn mergeable(&self) -> Option<bool> {
        self.detail.mergeable
    }

    /// Where its merge stands, in the forge's own word: GitHub's
    /// `mergeable_state`, such as `clean`, `blocked` or `dirty`, and
    /// GitLab's `detailed_merge_status`, such as `mergeable` or
    /// `ci_must_pass`.
    #[must_use]
    pub fn merge_state(&self) -> Option<&str> {
        self.detail.merge_state.as_deref()
    }

    /// Whether it conflicts with its base, as GitLab says it; GitHub says
    /// so by the merge state `dirty`.
    #[must_use]
    pub const fn conflicts(&self) -> Option<bool> {
        self.detail.conflicts
    }

    /// Whether it is set to merge once its checks pass: GitHub's auto-merge,
    /// and GitLab's merge when the pipeline succeeds.
    #[must_use]
    pub const fn auto_merge(&self) -> Option<bool> {
        self.detail.auto_merge
    }

    /// The pipeline GitLab ran on its head, where it ran one.
    #[must_use]
    pub const fn head_pipeline(&self) -> Option<&HeadPipeline> {
        self.detail.head_pipeline.as_ref()
    }

    /// How many commits its base holds that its head lacks, as GitLab
    /// counts them where it is read in detail by
    /// [`Repository::pull_detailed`].
    #[must_use]
    pub const fn diverged(&self) -> Option<u64> {
        self.detail.diverged
    }

    /// The commit Forgejo merges its head from: its base is up to date
    /// where that is the base branch's head.
    #[must_use]
    pub fn merge_base(&self) -> Option<&str> {
        self.detail.merge_base.as_deref()
    }

    /// The forge's number of the repository it is to be merged into:
    /// GitHub's and Forgejo's base repository's, GitLab's project's.
    #[must_use]
    pub const fn repository_id(&self) -> Option<u64> {
        self.detail.repository_id
    }

    /// Who may see the repository it is to be merged into, on GitHub and
    /// Forgejo.
    #[must_use]
    pub const fn base_visibility(&self) -> Option<Visibility> {
        self.detail.base_visibility
    }

    /// Whether GitLab is merging it: GitLab's state `locked`, which reads
    /// as [`State::Open`](crate::State::Open) all the same, as it is open
    /// until it is merged.
    #[must_use]
    pub const fn locked(&self) -> bool {
        self.detail.locked
    }
}

impl Repository {
    /// The flow that reads the pull request `number` in detail: as
    /// [`pull`](Self::pull) does, and on GitLab with how many commits its
    /// base holds that its head lacks, which GitLab counts only where it
    /// is asked, as [`PullRequest::diverged`] says. Nothing where there is
    /// none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `number` is larger
    /// than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn pull_detailed(&self, number: u64) -> Result<Get<PullRequest>, Error> {
        let number = numbered(number)?;
        let tail = match self.forge() {
            Forge::GitLab => {
                format!("/merge_requests/{number}?include_diverged_commits_count=true")
            }
            Forge::GitHub | Forge::Forgejo => format!("/pulls/{number}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }
}

#[cfg(test)]
mod tests;
