//! A repository's issues, and a GitLab group's: listed, read one at a time,
//! and opened.

use jiff::Timestamp;
use lunarlight_http::{Method, Stamped};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Map, Value};

use crate::account::{Account, HubLabel, HubUser, LabUser};
use crate::answer::{at, at_any, json, number};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::list::{List, Weighed};
use crate::milestone::Milestone;
use crate::owner::Owner;
use crate::repository::{Repository, numbered};
use crate::single::{Create, Get};
use crate::state::{State, Which};

/// An issue, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) body: Option<String>,
    pub(crate) state: State,
    pub(crate) author: Option<Account>,
    pub(crate) labels: Vec<String>,
    pub(crate) url: String,
    pub(crate) created: Timestamp,
    pub(crate) updated: Option<Timestamp>,
    pub(crate) closed: Option<Timestamp>,
    pub(crate) confidential: bool,
    pub(crate) reason: Option<String>,
    pub(crate) project: Option<String>,
}

impl Issue {
    /// Its number in the repository: GitHub's and Forgejo's `number`,
    /// GitLab's `iid`, and never GitLab's `id`, which is the instance's.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Its text, as its author wrote it, where it has one.
    #[must_use]
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// Whether it is open or closed.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// Who opened it, where the forge names them.
    #[must_use]
    pub const fn author(&self) -> Option<&Account> {
        self.author.as_ref()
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

    /// When it was closed, where it was.
    #[must_use]
    pub const fn closed(&self) -> Option<Timestamp> {
        self.closed
    }

    /// Whether GitLab keeps it confidential, to those who may see it. Never
    /// on GitHub and Forgejo, which have no such issue.
    #[must_use]
    pub const fn confidential(&self) -> bool {
        self.confidential
    }

    /// Why GitHub says it is in its state, as GitHub writes it, such as
    /// `completed` or `not_planned`, where it says.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// The full path of the repository it is in, where the forge names it:
    /// GitLab's from its full reference, `group/project#12`, and GitHub's
    /// and Forgejo's from the repository an answer names beside it, as a
    /// listing of more than one repository's issues does. A caller that
    /// lists a GitLab group's issues tells by it which project each is in.
    #[must_use]
    pub fn project(&self) -> Option<&str> {
        self.project.as_deref()
    }
}

/// What a new issue is opened with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIssue {
    title: String,
    body: Option<String>,
    labels: Vec<String>,
    label_ids: Vec<u64>,
}

impl NewIssue {
    /// An issue titled `title`.
    #[must_use]
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            body: None,
            labels: Vec::new(),
            label_ids: Vec::new(),
        }
    }

    /// The same issue, with `text`.
    #[must_use]
    pub fn body(mut self, text: &str) -> Self {
        self.body = Some(text.to_owned());
        self
    }

    /// The same issue, labelled with each of `names`.
    #[must_use]
    pub fn labels<S: AsRef<str>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.labels = names
            .into_iter()
            .map(|name| name.as_ref().to_owned())
            .collect();
        self
    }

    /// The same issue, labelled with each of the labels `ids` names, as
    /// Forgejo's API takes them: a label is named there by its id, which
    /// its labels' listing gives, and not by its name.
    #[must_use]
    pub fn label_ids(mut self, ids: impl IntoIterator<Item = u64>) -> Self {
        self.label_ids = ids.into_iter().collect();
        self
    }
}

/// An issue, as GitHub and Forgejo describe it.
#[derive(Deserialize)]
pub(crate) struct HubIssue {
    #[serde(deserialize_with = "number")]
    number: u64,
    title: String,
    body: Option<String>,
    html_url: String,
    state: String,
    user: Option<HubUser>,
    state_reason: Option<String>,
    closed_at: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    #[serde(default)]
    labels: Vec<HubLabel>,
    pull_request: Option<IgnoredAny>,
    repository: Option<HubRepository>,
}

/// The repository an issue is in, as GitHub and Forgejo name it beside an
/// issue.
#[derive(Deserialize)]
struct HubRepository {
    full_name: Option<String>,
}

impl HubIssue {
    /// The issue, or nothing where it is a pull request: GitHub and Forgejo
    /// list pull requests among issues, and answer one asked for as an
    /// issue.
    pub(crate) fn read(self) -> Result<Option<Issue>, Error> {
        if self.pull_request.is_some() {
            return Ok(None);
        }
        let state = match self.state.as_str() {
            "open" => State::Open,
            "closed" => State::Closed,
            _ => return Err(Error::new(Kind::Malformed)),
        };
        Ok(Some(Issue {
            number: self.number,
            title: self.title,
            body: self.body,
            state,
            author: self.user.map(Account::from),
            labels: self.labels.into_iter().map(|label| label.name).collect(),
            url: self.html_url,
            created: at(&self.created_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(self.closed_at.as_deref())?,
            confidential: false,
            reason: self.state_reason,
            project: self.repository.and_then(|repository| repository.full_name),
        }))
    }
}

/// An issue, as GitLab's API describes it.
#[derive(Deserialize)]
struct LabIssue {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    description: Option<String>,
    web_url: String,
    state: String,
    author: Option<LabUser>,
    closed_at: Option<String>,
    created_at: String,
    updated_at: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    confidential: bool,
    references: Option<LabReferences>,
}

/// How GitLab names an issue from elsewhere.
#[derive(Deserialize)]
struct LabReferences {
    /// Its name from anywhere: its project's full path, `#` and its number.
    full: Option<String>,
}

impl LabIssue {
    fn read(self) -> Result<Option<Issue>, Error> {
        let state = match self.state.as_str() {
            "opened" => State::Open,
            "closed" => State::Closed,
            _ => return Err(Error::new(Kind::Malformed)),
        };
        Ok(Some(Issue {
            number: self.iid,
            title: self.title,
            body: self.description,
            state,
            author: self.author.map(Account::from),
            labels: self.labels,
            url: self.web_url,
            created: at(&self.created_at)?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(self.closed_at.as_deref())?,
            confidential: self.confidential,
            reason: None,
            project: self
                .references
                .and_then(|references| references.full)
                .and_then(|full| full.rsplit_once('#').map(|(path, _)| path.to_owned())),
        }))
    }
}

/// Every item one page of `forge`'s issues lists, pull requests among
/// them, each weighed as a poll does, with the issue where it is one.
pub(crate) fn page(forge: Forge, body: &[u8]) -> Result<Vec<Weighed<Issue>>, Error> {
    match forge {
        Forge::GitLab => json::<Vec<LabIssue>>(body)?
            .into_iter()
            .map(|issue| {
                let stamp = changed(issue.iid, &issue.created_at, issue.updated_at.as_deref());
                Ok((stamp, issue.read()?))
            })
            .collect(),
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubIssue>>(body)?
            .into_iter()
            .map(|issue| {
                let stamp = changed(issue.number, &issue.created_at, issue.updated_at.as_deref());
                Ok((stamp, issue.read()?))
            })
            .collect(),
    }
}

/// The item numbered `number` as a poll weighs it, made at `created` and
/// last changed at `updated`, where the forge says: by when it last
/// changed, which the forge lists issues and pull requests by, or else by
/// when it was made. A time that cannot be read leaves it weighed by its
/// number, and the item is refused as it is read where it is asked for.
pub(crate) fn changed(number: u64, created: &str, updated: Option<&str>) -> Stamped {
    Stamped::written(number.to_string(), updated.unwrap_or(created))
}

/// The issue `forge` answered with, or nothing where it is a pull request.
pub(crate) fn one(forge: Forge, body: &[u8]) -> Result<Option<Issue>, Error> {
    match forge {
        Forge::GitLab => json::<LabIssue>(body)?.read(),
        Forge::GitHub | Forge::Forgejo => json::<HubIssue>(body)?.read(),
    }
}

/// Whether `text` holds nothing but whitespace.
pub(crate) fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

impl List<Issue> {
    /// The same listing, of the issues changed at `moment` or since alone:
    /// GitHub's and Forgejo's `since`, GitLab's `updated_after`, each of
    /// which lists an issue changed at the moment itself.
    #[must_use]
    pub fn since(self, moment: Timestamp) -> Self {
        let name = match self.forge() {
            Forge::GitLab => "updated_after",
            Forge::GitHub | Forge::Forgejo => "since",
        };
        self.asking(name, &moment.to_string())
    }

    /// The same listing, without the issues GitLab keeps confidential: its
    /// `confidential=false`, so the forge leaves them out and they never
    /// reach the caller, rather than the caller dropping them by
    /// [`Issue::confidential`] once they have. On GitHub and Forgejo the
    /// listing is the same listing: neither keeps an issue confidential, so
    /// it holds none, and a caller that polls several forges asks the same
    /// of each.
    #[must_use]
    pub fn without_confidential(self) -> Self {
        match self.forge() {
            Forge::GitLab => self.asking("confidential", "false"),
            Forge::GitHub | Forge::Forgejo => self,
        }
    }

    /// The same listing, of the issues in `milestone` alone: GitHub's
    /// `milestone` by its number, GitLab's by its title, which GitLab
    /// names a milestone by in a query, and Forgejo's `milestones` by its
    /// id.
    #[must_use]
    pub fn in_milestone(self, milestone: &Milestone) -> Self {
        match self.forge() {
            Forge::GitHub => self.asking("milestone", &milestone.number().to_string()),
            Forge::GitLab => {
                let title: String =
                    url::form_urlencoded::byte_serialize(milestone.title().as_bytes()).collect();
                self.asking("milestone", &title)
            }
            Forge::Forgejo => self.asking("milestones", &milestone.id().to_string()),
        }
    }
}

/// The tail of the query of a listing of the issues `which` names on
/// GitLab, the most recently changed first.
fn gitlab_listing(which: Which, size: usize) -> String {
    let state = which.state(true);
    format!("/issues?state={state}&order_by=updated_at&sort=desc&per_page={size}")
}

impl Owner {
    /// The flow that lists the issues `which` names of every project of a
    /// GitLab group, however deep, the most recently changed first, each
    /// with the [`project`](Issue::project) it is in. A poll reads them
    /// back as it does a repository's.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab group: a GitHub and a
    /// Forgejo organization list no issues of their own.
    pub fn issues(&self, which: Which) -> Result<List<Issue>, Error> {
        let url = self.group_url(&gitlab_listing(which, self.page_size()))?;
        Ok(List::of_stamped(self.api(), url, page))
    }
}

impl Repository {
    /// The flow that lists the issues `which` names, the most recently
    /// changed first where the forge orders them: GitHub and GitLab by when
    /// each last changed, Forgejo as it lists them, the newest made first,
    /// which it has no way to order by when each last changed. A poll
    /// reads them back by [`since`](List::since). GitHub's and Forgejo's
    /// pull requests are left out, and GitLab's confidential issues where
    /// it is asked [`without_confidential`](List::without_confidential).
    #[must_use]
    pub fn issues(&self, which: Which) -> List<Issue> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let state = which.state(forge == Forge::GitLab);
        let tail = match forge {
            Forge::GitHub => {
                format!("/issues?state={state}&sort=updated&direction=desc&per_page={size}")
            }
            Forge::GitLab => gitlab_listing(which, size),
            Forge::Forgejo => format!("/issues?state={state}&type=issues&limit={size}"),
        };
        List::stamped(self, &tail, page)
    }

    /// The flow that reads the issue `number`: it, or nothing where there
    /// is none, or where the number is a pull request's.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn issue(&self, number: u64) -> Result<Get<Issue>, Error> {
        let number = numbered(number)?;
        Ok(Get::new(
            self.forge(),
            self.get(&format!("/issues/{number}")),
            one,
        ))
    }

    /// The flow that opens `issue`, and reads it as it was opened.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where its title is blank, and
    /// [`Kind::Unsupported`] where it is labelled by name on Forgejo, whose
    /// API takes labels by their ids, by id on GitHub or GitLab, whose APIs
    /// take them by name, or on GitLab with a name holding `,`, which
    /// GitLab's list of names is parted by; and [`Kind::BadName`] where a
    /// label's id is larger than [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn open_issue(&self, issue: &NewIssue) -> Result<Create<Issue>, Error> {
        if blank(&issue.title) {
            return Err(Error::new(Kind::Empty));
        }
        let forge = self.forge();
        let mut body = Map::new();
        body.insert("title".to_owned(), Value::from(issue.title.as_str()));
        let text = match forge {
            Forge::GitLab => "description",
            Forge::GitHub | Forge::Forgejo => "body",
        };
        if let Some(said) = &issue.body {
            body.insert(text.to_owned(), Value::from(said.as_str()));
        }
        if !issue.labels.is_empty() {
            let labels = match forge {
                Forge::GitHub => Value::from(issue.labels.clone()),
                Forge::GitLab if issue.labels.iter().all(|label| !label.contains(',')) => {
                    Value::from(issue.labels.join(","))
                }
                Forge::GitLab | Forge::Forgejo => return Err(Error::new(Kind::Unsupported)),
            };
            body.insert("labels".to_owned(), labels);
        }
        if !issue.label_ids.is_empty() {
            if forge != Forge::Forgejo {
                return Err(Error::new(Kind::Unsupported));
            }
            for id in &issue.label_ids {
                numbered(*id)?;
            }
            body.insert("labels".to_owned(), Value::from(issue.label_ids.clone()));
        }
        let request = self.send(Method::Post, "/issues", &Value::Object(body));
        Ok(Create::new(forge, request, one))
    }
}

#[cfg(test)]
mod tests;
