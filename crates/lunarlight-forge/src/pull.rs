//! A repository's pull requests, GitLab's merge requests: listed, those
//! into one base too, read one at a time, and opened.

use jiff::Timestamp;
use lunarlight_http::Method;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};

use crate::account::{Account, HubLabel, HubUser, LabUser};
use crate::answer::{Counted, at, at_any, json, number};
use crate::api::Forge;
use crate::detail::{Detail, LOCKED, LabPipeline, Titled};
use crate::error::{Error, Kind};
use crate::issue::{blank, changed};
use crate::list::{List, Weighed};
use crate::owned::Visibility;
use crate::repository::{Repository, numbered, queried};
use crate::single::{Create, Get};
use crate::state::{State, Which};

/// What Forgejo's and Gitea's title of a work in progress starts with, in
/// any case, which is how they mark a draft.
const FORGEJO_DRAFTS: [&str; 2] = ["WIP:", "[WIP]"];

/// What a GitLab merge request's title of a draft starts with, which is how
/// one is opened as a draft.
const GITLAB_DRAFT: &str = "Draft: ";

/// A pull request, or a GitLab merge request, as any of the forges
/// describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) body: Option<String>,
    pub(crate) state: State,
    pub(crate) draft: bool,
    pub(crate) author: Option<Account>,
    pub(crate) base: Option<String>,
    pub(crate) head: Option<String>,
    pub(crate) head_sha: Option<String>,
    pub(crate) merged_by: Option<Account>,
    pub(crate) labels: Vec<String>,
    pub(crate) url: String,
    pub(crate) created: Timestamp,
    pub(crate) updated: Option<Timestamp>,
    pub(crate) merged: Option<Timestamp>,
    pub(crate) closed: Option<Timestamp>,
    /// Boxed, as most of it is said only where a pull request is read
    /// alone, and a webhook's event holds one beside its other kinds.
    pub(crate) detail: Box<Detail>,
}

impl PullRequest {
    /// Its number in the repository: GitHub's and Forgejo's `number`,
    /// GitLab's `iid`.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Its text, where it has one.
    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// Whether it is open, closed, or merged.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// Whether it is a draft: as GitHub and GitLab say, and on Forgejo also
    /// where its title marks it a work in progress.
    #[must_use]
    pub const fn draft(&self) -> bool {
        self.draft
    }

    /// Who opened it, where the forge names them.
    #[must_use]
    pub const fn author(&self) -> Option<&Account> {
        self.author.as_ref()
    }

    /// The branch it is to be merged into.
    #[must_use]
    pub fn base(&self) -> Option<&str> {
        self.base.as_deref()
    }

    /// The branch it brings.
    #[must_use]
    pub fn head(&self) -> Option<&str> {
        self.head.as_deref()
    }

    /// The commit at the tip of the branch it brings.
    #[must_use]
    pub fn head_sha(&self) -> Option<&str> {
        self.head_sha.as_deref()
    }

    /// Who merged it, where the forge names them.
    #[must_use]
    pub const fn merged_by(&self) -> Option<&Account> {
        self.merged_by.as_ref()
    }

    /// The names of its labels.
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// When it was opened.
    #[must_use]
    pub const fn created(&self) -> Timestamp {
        self.created
    }

    /// When it last changed, where the forge says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// When it was merged, where it was.
    #[must_use]
    pub const fn merged(&self) -> Option<Timestamp> {
        self.merged
    }

    /// When it was closed, where it was; a merged one too, on the forges
    /// that say.
    #[must_use]
    pub const fn closed(&self) -> Option<Timestamp> {
        self.closed
    }
}

/// What a new pull request is opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPull {
    pub(crate) title: String,
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) body: Option<String>,
    draft: bool,
}

impl NewPull {
    /// A pull request titled `title`, to merge the branch `head` into
    /// `base`. On GitHub, `head` may name another owner's fork as
    /// `owner:branch`.
    #[must_use]
    pub fn new(title: &str, head: &str, base: &str) -> Self {
        Self {
            title: title.to_owned(),
            head: head.to_owned(),
            base: base.to_owned(),
            body: None,
            draft: false,
        }
    }

    /// The same pull request, with `text`.
    #[must_use]
    pub fn body(mut self, text: &str) -> Self {
        self.body = Some(text.to_owned());
        self
    }

    /// The same pull request, opened as a draft: as GitHub takes one, and
    /// on GitLab and Forgejo with its title marked `Draft: ` and `WIP: `,
    /// which is how they take one.
    #[must_use]
    pub const fn draft(mut self) -> Self {
        self.draft = true;
        self
    }
}

/// What a pull request is changed to: its title, its text and the branch
/// it is into, each left as it is where the edit names none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullEdit {
    title: Option<String>,
    body: Option<String>,
    base: Option<String>,
}

impl PullEdit {
    /// An edit that changes nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same edit, which titles the pull request `text`.
    #[must_use]
    pub fn title(mut self, text: &str) -> Self {
        self.title = Some(text.to_owned());
        self
    }

    /// The same edit, which gives the pull request `text`, empty for none.
    #[must_use]
    pub fn body(mut self, text: &str) -> Self {
        self.body = Some(text.to_owned());
        self
    }

    /// The same edit, which has the pull request merge into the branch
    /// `name`.
    #[must_use]
    pub fn base(mut self, name: &str) -> Self {
        self.base = Some(name.to_owned());
        self
    }
}

/// A branch a pull request names.
#[derive(Deserialize)]
struct Branch {
    #[serde(rename = "ref")]
    name: String,
    sha: Option<String>,
    repo: Option<HubRepository>,
}

/// The repository a pull request's branch is in, as GitHub and Forgejo
/// name it.
#[derive(Deserialize)]
struct HubRepository {
    full_name: Option<String>,
    id: Option<Counted>,
    visibility: Option<String>,
    private: Option<bool>,
    internal: Option<bool>,
}

impl HubRepository {
    /// Who may see it: as GitHub names it, or else as GitHub's older
    /// servers and Forgejo flag it.
    fn visibility(&self) -> Option<Visibility> {
        match (&self.visibility, self.private) {
            (Some(said), _) => Some(Visibility::named(said)),
            (None, Some(private)) => Some(Visibility::flagged(
                Some(private),
                self.internal.unwrap_or_default(),
            )),
            (None, None) => None,
        }
    }
}

/// A team asked to review a pull request, as GitHub names one.
#[derive(Deserialize)]
struct HubTeam {
    slug: String,
}

/// The accounts a list names, where it is there.
fn accounts<T: Into<Account>>(listed: Option<Vec<T>>) -> Option<Vec<Account>> {
    listed.map(|accounts| accounts.into_iter().map(Into::into).collect())
}

/// Whether a field the answer may leave out is there, `null` or not: so
/// that a forge that names it and says `null` is told from one that does
/// not name it.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<bool>, D::Error> {
    Option::<IgnoredAny>::deserialize(deserializer).map(|value| Some(value.is_some()))
}

/// A pull request, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
pub(crate) struct HubPull {
    #[serde(deserialize_with = "number")]
    number: u64,
    title: String,
    body: Option<String>,
    html_url: String,
    state: String,
    user: Option<HubUser>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    merged: bool,
    merged_at: Option<String>,
    merged_by: Option<HubUser>,
    closed_at: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    base: Option<Branch>,
    head: Option<Branch>,
    #[serde(default)]
    labels: Vec<HubLabel>,
    node_id: Option<String>,
    requested_reviewers: Option<Vec<HubUser>>,
    requested_teams: Option<Vec<HubTeam>>,
    milestone: Option<Titled>,
    author_association: Option<String>,
    mergeable: Option<bool>,
    mergeable_state: Option<String>,
    #[serde(default, deserialize_with = "present")]
    auto_merge: Option<bool>,
    merge_base: Option<String>,
}

impl HubPull {
    pub(crate) fn read(self, forge: Forge) -> Result<PullRequest, Error> {
        // GitHub's listing says no `merged`, only when it was merged.
        let merged = self.merged || self.merged_at.is_some();
        let state = match (self.state.as_str(), merged) {
            ("open", _) => State::Open,
            ("closed", true) => State::Merged,
            ("closed", false) => State::Closed,
            _ => return Err(Error::new(Kind::Malformed)),
        };
        let marked = forge == Forge::Forgejo && {
            let title = self.title.to_ascii_uppercase();
            FORGEJO_DRAFTS.iter().any(|mark| title.starts_with(mark))
        };
        let base_repository = self.base.as_ref().and_then(|branch| branch.repo.as_ref());
        let head_repository = self
            .head
            .as_ref()
            .and_then(|branch| branch.repo.as_ref())
            .and_then(|repository| repository.full_name.clone());
        let base_path = base_repository.and_then(|repository| repository.full_name.as_deref());
        let detail = Detail {
            node_id: self.node_id,
            fork: head_repository
                .as_deref()
                .zip(base_path)
                .map(|(head, base)| !head.eq_ignore_ascii_case(base)),
            head_repository,
            reviewers: accounts(self.requested_reviewers),
            requested_teams: self
                .requested_teams
                .map(|teams| teams.into_iter().map(|team| team.slug).collect()),
            milestone: self.milestone.map(|milestone| milestone.title),
            association: self.author_association,
            mergeable: self.mergeable,
            merge_state: self.mergeable_state,
            auto_merge: self.auto_merge,
            merge_base: self.merge_base,
            repository_id: base_repository
                .and_then(|repository| repository.id.as_ref())
                .map(|id| id.0),
            base_visibility: base_repository.and_then(HubRepository::visibility),
            ..Detail::default()
        };
        Ok(PullRequest {
            number: self.number,
            title: self.title,
            body: self.body,
            state,
            draft: self.draft || marked,
            author: self.user.map(Account::from),
            base: self.base.map(|branch| branch.name),
            head_sha: self.head.as_ref().and_then(|branch| branch.sha.clone()),
            head: self.head.map(|branch| branch.name),
            merged_by: self.merged_by.map(Account::from),
            labels: self.labels.into_iter().map(|label| label.name).collect(),
            url: self.html_url,
            created: at(&self.created_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            merged: at_any(self.merged_at.as_deref())?,
            closed: at_any(self.closed_at.as_deref())?,
            detail: Box::new(detail),
        })
    }
}

/// A merge request, as GitLab's API describes it.
#[derive(Deserialize)]
pub(crate) struct LabPull {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    description: Option<String>,
    web_url: String,
    state: String,
    author: Option<LabUser>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    work_in_progress: bool,
    merge_user: Option<LabUser>,
    merged_by: Option<LabUser>,
    merged_at: Option<String>,
    closed_at: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    source_branch: Option<String>,
    target_branch: Option<String>,
    sha: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    reviewers: Option<Vec<LabUser>>,
    milestone: Option<Titled>,
    detailed_merge_status: Option<String>,
    has_conflicts: Option<bool>,
    merge_when_pipeline_succeeds: Option<bool>,
    head_pipeline: Option<LabPipeline>,
    diverged_commits_count: Option<Counted>,
    project_id: Option<Counted>,
    source_project_id: Option<Counted>,
    target_project_id: Option<Counted>,
}

impl LabPull {
    pub(crate) fn read(self) -> Result<PullRequest, Error> {
        let source = self.source_project_id.map(|id| id.0);
        let target = self.target_project_id.map(|id| id.0);
        let detail = Detail {
            source_project: source,
            target_project: target,
            fork: source.zip(target).map(|(source, target)| source != target),
            reviewers: accounts(self.reviewers),
            milestone: self.milestone.map(|milestone| milestone.title),
            merge_state: self.detailed_merge_status,
            conflicts: self.has_conflicts,
            auto_merge: self.merge_when_pipeline_succeeds,
            head_pipeline: self.head_pipeline.map(Into::into),
            diverged: self.diverged_commits_count.map(|count| count.0),
            repository_id: self.project_id.map(|id| id.0).or(target),
            locked: self.state == LOCKED,
            ..Detail::default()
        };
        Ok(PullRequest {
            number: self.iid,
            title: self.title,
            body: self.description,
            state: lab_state(&self.state)?,
            // `work_in_progress` is the name GitLab gave it before `draft`.
            draft: self.draft || self.work_in_progress,
            author: self.author.map(Account::from),
            base: self.target_branch,
            head: self.source_branch,
            head_sha: self.sha,
            // `merge_user` is the name GitLab gives who merged, `merged_by`
            // the one it gave before and still sends.
            merged_by: self.merge_user.or(self.merged_by).map(Account::from),
            labels: self.labels,
            url: self.web_url,
            created: at(&self.created_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            merged: at_any(self.merged_at.as_deref())?,
            closed: at_any(self.closed_at.as_deref())?,
            detail: Box::new(detail),
        })
    }
}

/// Where a GitLab merge request whose `state` is `said` stands.
///
/// # Errors
///
/// [`Kind::Malformed`] where GitLab names no such state.
pub(crate) fn lab_state(said: &str) -> Result<State, Error> {
    match said {
        // Locked is the moment it is merged: it is open until it is.
        "opened" | "locked" => Ok(State::Open),
        "merged" => Ok(State::Merged),
        "closed" => Ok(State::Closed),
        _ => Err(Error::new(Kind::Malformed)),
    }
}

/// The pull requests one page of `forge`'s lists, each weighed as a poll
/// does.
pub(crate) fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<PullRequest>>, Error> {
    match forge {
        Forge::GitLab => json::<Vec<LabPull>>(body)?
            .into_iter()
            .map(|pull| {
                let stamp = changed(pull.iid, &pull.created_at, pull.updated_at.as_deref());
                Ok((stamp, Some(pull.read()?)))
            })
            .collect(),
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubPull>>(body)?
            .into_iter()
            .map(|pull| {
                let stamp = changed(pull.number, &pull.created_at, pull.updated_at.as_deref());
                Ok((stamp, Some(pull.read(forge)?)))
            })
            .collect(),
    }
}

/// Every pull request one page of `forge`'s lists, each weighed as a poll
/// does, with the pull request where it is into the branch `base`:
/// Forgejo names no base to ask for, so its pages list them all, and those
/// into another base are weighed and passed over here.
fn into_base(forge: Forge, base: &str, body: &[u8]) -> Result<Vec<Weighed<PullRequest>>, Error> {
    Ok(page(forge, body)?
        .into_iter()
        .map(|(stamp, pull)| (stamp, pull.filter(|pull| pull.base() == Some(base))))
        .collect())
}

/// Every pull request one page of `forge`'s lists, each weighed as a poll
/// does, with the pull request where it is from the branch `head` of the
/// repository itself: GitHub's `head` and GitLab's `source_branch` narrow
/// what is listed, and Forgejo names no head to ask for. A fork's pull
/// request from a branch of the same name is weighed and passed over here
/// on every forge.
fn from_head(forge: Forge, head: &str, body: &[u8]) -> Result<Vec<Weighed<PullRequest>>, Error> {
    Ok(page(forge, body)?
        .into_iter()
        .map(|(stamp, pull)| {
            let ours =
                |pull: &PullRequest| pull.head() == Some(head) && pull.detail.fork != Some(true);
            (stamp, pull.filter(ours))
        })
        .collect())
}

/// The pull request `forge` answered with.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<PullRequest>, Error> {
    written(forge, body).map(Some)
}

/// The pull request `forge` answered it wrote, or read.
pub(crate) fn written(forge: Forge, body: &[u8]) -> Result<PullRequest, Error> {
    match forge {
        Forge::GitLab => json::<LabPull>(body)?.read(),
        Forge::GitHub | Forge::Forgejo => json::<HubPull>(body)?.read(forge),
    }
}

impl Repository {
    /// The flow that lists the pull requests `which` names, the most
    /// recently changed first.
    #[must_use]
    pub fn pulls(&self, which: Which) -> List<PullRequest> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let state = which.state(forge == Forge::GitLab);
        let tail = match forge {
            Forge::GitHub => {
                format!("/pulls?state={state}&sort=updated&direction=desc&per_page={size}")
            }
            Forge::GitLab => format!(
                "/merge_requests?state={state}&order_by=updated_at&sort=desc&per_page={size}"
            ),
            Forge::Forgejo => format!("/pulls?state={state}&sort=recentupdate&limit={size}"),
        };
        List::stamped(self, &tail, page)
    }

    /// The flow that lists the pull requests `which` names into the branch
    /// `base`, the most recently changed first: asked of GitHub by its
    /// `base` and of GitLab by its `target_branch`. Forgejo names no base
    /// to ask for, so every page of its pull requests is read, and those
    /// into another base are passed over: the most pages its limits read
    /// count every page, not those that hold a pull request into the base
    /// alone, and a poll weighs the pull requests passed over all the
    /// same, as it weighs GitHub's pull requests among its issues.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `base` is empty or longer than
    /// [`MOST_NAME`](crate::MOST_NAME).
    pub fn pulls_into(&self, which: Which, base: &str) -> Result<List<PullRequest>, Error> {
        let named = queried(base)?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let state = which.state(forge == Forge::GitLab);
        Ok(match forge {
            Forge::GitHub => List::stamped(
                self,
                &format!(
                    "/pulls?state={state}&base={named}&sort=updated&direction=desc&per_page={size}"
                ),
                page,
            ),
            Forge::GitLab => List::stamped(
                self,
                &format!(
                    "/merge_requests?state={state}&target_branch={named}&order_by=updated_at&sort=desc&per_page={size}"
                ),
                page,
            ),
            Forge::Forgejo => List::of_stamped_below(
                self.api(),
                self.below(&format!(
                    "/pulls?state={state}&sort=recentupdate&limit={size}"
                )),
                into_base,
                base,
            ),
        })
    }

    /// The flow that lists the pull requests `which` names from the branch
    /// `head` of the repository itself, the most recently changed first:
    /// asked of GitHub by its `head`, the repository's owner and the
    /// branch, and of GitLab by its `source_branch`. Forgejo names no head
    /// to ask for, so every page of its pull requests is read, as
    /// [`pulls_into`](Self::pulls_into) reads them. A fork's pull request
    /// from a branch of the same name is passed over on every forge, where
    /// the forge says it is a fork's.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `head` is empty or longer than
    /// [`MOST_NAME`](crate::MOST_NAME).
    pub fn pulls_from(&self, which: Which, head: &str) -> Result<List<PullRequest>, Error> {
        let named = queried(head)?;
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let state = which.state(forge == Forge::GitLab);
        let tail = match forge {
            Forge::GitHub => {
                let owner = self.path().split('/').next().unwrap_or_default();
                let owner = lunarlight_encoding::percent::form(owner.as_bytes());
                format!(
                    "/pulls?state={state}&head={owner}:{named}&sort=updated&direction=desc&per_page={size}"
                )
            }
            Forge::GitLab => format!(
                "/merge_requests?state={state}&source_branch={named}&order_by=updated_at&sort=desc&per_page={size}"
            ),
            Forge::Forgejo => format!("/pulls?state={state}&sort=recentupdate&limit={size}"),
        };
        Ok(List::of_stamped_below(
            self.api(),
            self.below(&tail),
            from_head,
            head,
        ))
    }

    /// Where its pull request `number` is, below it: on GitLab its merge
    /// request.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub(crate) fn pull_at(&self, number: u64) -> Result<String, Error> {
        let number = numbered(number)?;
        Ok(match self.forge() {
            Forge::GitLab => format!("/merge_requests/{number}"),
            Forge::GitHub | Forge::Forgejo => format!("/pulls/{number}"),
        })
    }

    /// The flow that reads the pull request `number`: it, or nothing where
    /// there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn pull(&self, number: u64) -> Result<Get<PullRequest>, Error> {
        let tail = self.pull_at(number)?;
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that opens `pull`, and reads it as it was opened.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where its title or either branch is blank.
    pub fn open_pull(&self, pull: &NewPull) -> Result<Create<PullRequest>, Error> {
        if [&pull.title, &pull.head, &pull.base]
            .iter()
            .any(|text| blank(text))
        {
            return Err(Error::new(Kind::Empty));
        }
        let forge = self.forge();
        let title = match (forge, pull.draft) {
            (Forge::GitLab, true) => format!("{GITLAB_DRAFT}{}", pull.title),
            (Forge::Forgejo, true) => format!("WIP: {}", pull.title),
            _ => pull.title.clone(),
        };
        let (head, base, text, tail) = match forge {
            Forge::GitLab => (
                "source_branch",
                "target_branch",
                "description",
                "/merge_requests",
            ),
            Forge::GitHub | Forge::Forgejo => ("head", "base", "body", "/pulls"),
        };
        let mut body = Map::new();
        body.insert("title".to_owned(), Value::from(title));
        body.insert(head.to_owned(), Value::from(pull.head.as_str()));
        body.insert(base.to_owned(), Value::from(pull.base.as_str()));
        if let Some(said) = &pull.body {
            body.insert(text.to_owned(), Value::from(said.as_str()));
        }
        if forge == Forge::GitHub {
            body.insert("draft".to_owned(), Value::from(pull.draft));
        }
        let request = self.send(Method::Post, tail, &Value::Object(body));
        Ok(Create::new(forge, request, one))
    }

    /// The flow that changes the pull request `number` as `edit` says, and
    /// reads it as it was changed.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where `edit` changes nothing, or names a blank title
    /// or base; and [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn edit_pull(&self, number: u64, edit: &PullEdit) -> Result<Create<PullRequest>, Error> {
        let mut named = [&edit.title, &edit.base].into_iter().flatten();
        if edit == &PullEdit::default() || named.any(|text| blank(text)) {
            return Err(Error::new(Kind::Empty));
        }
        let gitlab = self.forge() == Forge::GitLab;
        let mut body = Map::new();
        let parts = [
            ("title", &edit.title),
            (if gitlab { "description" } else { "body" }, &edit.body),
            (if gitlab { "target_branch" } else { "base" }, &edit.base),
        ];
        for (name, part) in parts {
            if let Some(text) = part {
                body.insert(name.to_owned(), Value::from(text.as_str()));
            }
        }
        self.pull_changed(number, &Value::Object(body))
    }

    /// The flow that closes the pull request `number` without merging it,
    /// and reads it as it was closed.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn close_pull(&self, number: u64) -> Result<Create<PullRequest>, Error> {
        let body = match self.forge() {
            Forge::GitLab => json!({ "state_event": "close" }),
            Forge::GitHub | Forge::Forgejo => json!({ "state": "closed" }),
        };
        self.pull_changed(number, &body)
    }

    /// The flow that sends `body` to change the pull request `number`:
    /// GitLab's `PUT` of a merge request, and GitHub's and Forgejo's
    /// `PATCH` of a pull request.
    fn pull_changed(&self, number: u64, body: &Value) -> Result<Create<PullRequest>, Error> {
        let tail = self.pull_at(number)?;
        let forge = self.forge();
        let method = match forge {
            Forge::GitLab => Method::Put,
            Forge::GitHub | Forge::Forgejo => Method::Patch,
        };
        let request = self.send(method, &tail, body);
        Ok(Create::new(forge, request, one))
    }
}

#[cfg(test)]
mod tests;
