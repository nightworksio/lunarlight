//! A pull request's reviews, each read into one review state, and an
//! approval given at the head the caller saw.

use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;
use serde_json::json;

use crate::account::{Account, HubUser, LabUser};
use crate::answer::{at_any, json, number};
use crate::api::Forge;
use crate::branch::full_sha;
use crate::error::{Error, Kind};
use crate::list::{End, List, Page};
use crate::repository::{Repository, numbered};
use crate::single::Create;

/// Where a review stands, read into one whichever forge said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReviewState {
    /// It approves the pull request: `APPROVED`, and each of GitLab's
    /// approvals.
    Approved,
    /// It asks for changes: GitHub's `CHANGES_REQUESTED`, Forgejo's
    /// `REQUEST_CHANGES`.
    ChangesRequested,
    /// It says something and neither approves nor asks for changes:
    /// GitHub's `COMMENTED`, Forgejo's `COMMENT`.
    Commented,
    /// It was dismissed: GitHub's `DISMISSED`.
    Dismissed,
    /// Its reviewer has not sent it yet: `PENDING`.
    Pending,
    /// A state this does not read, kept as the forge said it, such as
    /// Forgejo's `REQUEST_REVIEW`.
    Other,
}

impl ReviewState {
    /// Every state, in this order.
    pub const ALL: [Self; 6] = [
        Self::Approved,
        Self::ChangesRequested,
        Self::Commented,
        Self::Dismissed,
        Self::Pending,
        Self::Other,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::ChangesRequested => "changes_requested",
            Self::Commented => "commented",
            Self::Dismissed => "dismissed",
            Self::Pending => "pending",
            Self::Other => "other",
        }
    }

    /// The state GitHub or Forgejo names `said`, in any ASCII case, as
    /// GitHub's hook writes in lower case what its API writes in upper.
    fn said(said: &str) -> Self {
        match said.to_ascii_uppercase().as_str() {
            APPROVED => Self::Approved,
            "CHANGES_REQUESTED" | "REQUEST_CHANGES" => Self::ChangesRequested,
            "COMMENTED" | "COMMENT" => Self::Commented,
            "DISMISSED" => Self::Dismissed,
            "PENDING" => Self::Pending,
            _ => Self::Other,
        }
    }
}

/// The state of a review that approves, as GitHub and Forgejo write it.
const APPROVED: &str = "APPROVED";

/// A review of a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    id: Option<u64>,
    author: Option<Account>,
    state: ReviewState,
    said: String,
    commit: Option<String>,
    association: Option<String>,
    official: Option<bool>,
    dismissed: bool,
    submitted: Option<Timestamp>,
}

impl Review {
    /// The forge's id of it: GitHub's and Forgejo's; GitLab's approvals
    /// have none.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Who reviewed, where the forge names them.
    #[must_use]
    pub const fn author(&self) -> Option<&Account> {
        self.author.as_ref()
    }

    /// Where it stands.
    #[must_use]
    pub const fn state(&self) -> ReviewState {
        self.state
    }

    /// The forge's own word for where it stands, such as `APPROVED`; GitLab
    /// lists approvals alone, each `approved` here.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// The commit it reviewed: the head the pull request had then. GitLab
    /// names none, so an approval it lists proves nothing of the head.
    #[must_use]
    pub fn commit(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    /// How its author is tied to the repository, in GitHub's own word, such
    /// as `MEMBER`.
    #[must_use]
    pub fn association(&self) -> Option<&str> {
        self.association.as_deref()
    }

    /// Whether Forgejo counts it toward the approvals its branch protection
    /// requires.
    #[must_use]
    pub const fn official(&self) -> Option<bool> {
        self.official
    }

    /// Whether it was dismissed: GitHub's state `DISMISSED`, and Forgejo's
    /// flag beside the state it had.
    #[must_use]
    pub const fn dismissed(&self) -> bool {
        self.dismissed
    }

    /// When it was sent, where the forge says: a pending one is not yet.
    #[must_use]
    pub const fn submitted(&self) -> Option<Timestamp> {
        self.submitted
    }
}

#[cfg(feature = "events")]
impl Review {
    /// The review `author` sent that stands as `state`, which the forge names
    /// `said`: what Forgejo's hook tells of one.
    pub(crate) fn sent(author: Option<Account>, state: ReviewState, said: &str) -> Self {
        Self {
            id: None,
            author,
            state,
            said: said.to_owned(),
            commit: None,
            association: None,
            official: None,
            dismissed: false,
            submitted: None,
        }
    }
}

/// A review, as GitHub and Forgejo list them.
#[derive(Deserialize)]
pub(crate) struct HubReview {
    #[serde(deserialize_with = "number")]
    id: u64,
    user: Option<HubUser>,
    state: String,
    commit_id: Option<String>,
    author_association: Option<String>,
    official: Option<bool>,
    #[serde(default)]
    dismissed: bool,
    submitted_at: Option<String>,
}

impl HubReview {
    pub(crate) fn read(self) -> Result<Review, Error> {
        let state = ReviewState::said(&self.state);
        Ok(Review {
            id: Some(self.id),
            author: self.user.map(Account::from),
            dismissed: self.dismissed || state == ReviewState::Dismissed,
            state,
            said: self.state,
            commit: self.commit_id.filter(|commit| !commit.is_empty()),
            association: self.author_association,
            official: self.official,
            submitted: at_any(self.submitted_at.as_deref())?,
        })
    }
}

/// A merge request's approvals, as GitLab answers them.
#[derive(Deserialize)]
struct LabApprovals {
    #[serde(default)]
    approved_by: Vec<LabApprover>,
}

/// One who approved a merge request, as GitLab names them.
#[derive(Deserialize)]
struct LabApprover {
    user: Option<LabUser>,
}

/// What GitLab names the state of an approval.
const LAB_APPROVED: &str = "approved";

/// The reviews one page of `forge`'s lists, or on GitLab each approval of
/// the merge request, which GitLab answers whole.
fn page(forge: Forge, _below: &str, body: &[u8]) -> Result<Page<Review>, Error> {
    match forge {
        Forge::GitLab => {
            let approvals: LabApprovals = json(body)?;
            let items: Vec<Review> = approvals
                .approved_by
                .into_iter()
                .map(|approver| Review {
                    id: None,
                    author: approver.user.map(Account::from),
                    state: ReviewState::Approved,
                    said: LAB_APPROVED.to_owned(),
                    commit: None,
                    association: None,
                    official: None,
                    dismissed: false,
                    submitted: None,
                })
                .collect();
            Ok(Page {
                listed: items.len(),
                items,
                end: End::Last,
            })
        }
        Forge::GitHub | Forge::Forgejo => {
            let reviews: Vec<HubReview> = json(body)?;
            let listed = reviews.len();
            let items = reviews
                .into_iter()
                .map(HubReview::read)
                .collect::<Result<_, _>>()?;
            Ok(Page {
                items,
                listed,
                end: End::Paged,
            })
        }
    }
}

/// An approval given: who the forge says approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    approved_by: Vec<Account>,
}

impl Approval {
    /// Who approved: on GitHub and Forgejo the account of the token the
    /// review was sent with, and on GitLab everyone who has approved the
    /// merge request, this approval among them.
    #[must_use]
    pub fn approved_by(&self) -> &[Account] {
        &self.approved_by
    }
}

/// The approval `forge` answered with: GitHub's and Forgejo's review, or
/// GitLab's approvals of the merge request.
fn approval(forge: Forge, body: &[u8]) -> Result<Option<Approval>, Error> {
    let approved_by = match forge {
        Forge::GitLab => json::<LabApprovals>(body)?
            .approved_by
            .into_iter()
            .filter_map(|approver| approver.user.map(Account::from))
            .collect(),
        Forge::GitHub | Forge::Forgejo => {
            let review: HubReview = json(body)?;
            review.user.map(Account::from).into_iter().collect()
        }
    };
    Ok(Some(Approval { approved_by }))
}

impl Repository {
    /// The flow that lists the reviews of the pull request `number`, oldest
    /// first: GitHub's and Forgejo's reviews, and GitLab's approvals, each
    /// [`ReviewState::Approved`] with no commit, as GitLab says no more of
    /// them. Nothing where there is no such pull request.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn reviews(&self, number: u64) -> Result<List<Review>, Error> {
        let number = numbered(number)?;
        let size = self.api().read_within().page_on(self.forge());
        let tail = match self.forge() {
            Forge::GitHub => format!("/pulls/{number}/reviews?per_page={size}"),
            Forge::GitLab => format!("/merge_requests/{number}/approvals"),
            Forge::Forgejo => format!("/pulls/{number}/reviews?limit={size}"),
        };
        Ok(List::below(self, &tail, page, ""))
    }

    /// The flow that approves the pull request `number` at `head`, the sha
    /// of the head the caller saw, as the account of the API's token:
    /// GitHub's and Forgejo's review that approves at that commit, and
    /// GitLab's approval, which GitLab refuses where the head has moved
    /// on.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER), or `head` is not a full sha in
    /// lower case.
    pub fn approve(&self, number: u64, head: &str) -> Result<Create<Approval>, Error> {
        let number = numbered(number)?;
        if !full_sha(head) {
            return Err(Error::new(Kind::BadName));
        }
        let request = match self.forge() {
            Forge::GitLab => self.send(
                Method::Post,
                &format!("/merge_requests/{number}/approve"),
                &json!({ "sha": head }),
            ),
            Forge::GitHub | Forge::Forgejo => self.send(
                Method::Post,
                &format!("/pulls/{number}/reviews"),
                &json!({ "event": APPROVED_EVENT, "commit_id": head }),
            ),
        };
        Ok(Create::new(self.forge(), request, approval))
    }
}

/// The event of a review that approves, as GitHub and Forgejo take it.
const APPROVED_EVENT: &str = "APPROVE";

#[cfg(test)]
mod tests;
