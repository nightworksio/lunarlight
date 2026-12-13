//! A repository's pull requests, GitLab's merge requests: listed, read one
//! at a time, and opened.

use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::account::{Account, HubLabel, HubUser, LabUser};
use crate::answer::{at, at_any, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::issue::{blank, changed};
use crate::list::{List, Weighed};
use crate::repository::{Repository, numbered};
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
    title: String,
    head: String,
    base: String,
    body: Option<String>,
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

/// A branch a pull request names.
#[derive(Deserialize)]
struct Branch {
    #[serde(rename = "ref")]
    name: String,
    sha: Option<String>,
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
        })
    }
}

/// A merge request, as GitLab's API describes it.
#[derive(Deserialize)]
struct LabPull {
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
}

impl LabPull {
    fn read(self) -> Result<PullRequest, Error> {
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

/// The pull request `forge` answered with.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<PullRequest>, Error> {
    match forge {
        Forge::GitLab => json::<LabPull>(body)?.read().map(Some),
        Forge::GitHub | Forge::Forgejo => json::<HubPull>(body)?.read(forge).map(Some),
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

    /// The flow that reads the pull request `number`: it, or nothing where
    /// there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn pull(&self, number: u64) -> Result<Get<PullRequest>, Error> {
        let number = numbered(number)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/merge_requests/{number}"),
            Forge::GitHub | Forge::Forgejo => format!("/pulls/{number}"),
        };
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
}

#[cfg(test)]
mod tests;
