//! A repository's milestones, and a GitLab group's: listed, and read by
//! their number or by their id.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::Offset;
use lunarlight_http::Method;
use serde::Deserialize;

#[cfg(feature = "events")]
use crate::answer::hook_at_any;
use crate::answer::{Counted, at, at_any, json, number};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::owner::{Owner, OwnerKind};
use crate::repository::{Repository, numbered};
use crate::single::Get;
use crate::state::{State, Which};

/// A milestone, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Milestone {
    id: u64,
    number: u64,
    group: Option<u64>,
    title: String,
    description: Option<String>,
    state: State,
    due: Option<Date>,
    open_issues: Option<u64>,
    closed_issues: Option<u64>,
    url: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
    closed: Option<Timestamp>,
}

impl Milestone {
    /// Its id, which [`Repository::milestone_by_id`] reads it by: GitLab's
    /// `id`, which the instance numbers every milestone by, and elsewhere
    /// its [`number`](Self::number), which is the one GitHub's and
    /// Forgejo's APIs read a milestone by.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The GitLab group it is of, by the group's id, where it is a group's
    /// and not a project's: a group's milestone is shared by every project
    /// in the group. None elsewhere.
    #[must_use]
    pub const fn group(&self) -> Option<u64> {
        self.group
    }

    /// The number it is read by: GitHub's `number`, GitLab's `iid` and
    /// Forgejo's `id`, which is the one each shows on its page.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.number
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it says of itself, where it says anything.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Whether it is open or closed: GitLab's `active` is open.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// The day it is due, where it has one: GitLab's `due_date`, and the
    /// day in UTC of GitHub's and Forgejo's `due_on`, which GitHub writes
    /// as a moment on that day.
    #[must_use]
    pub const fn due(&self) -> Option<Date> {
        self.due
    }

    /// How many of its issues are open, on GitHub and Forgejo, which count
    /// them; GitLab says nothing.
    #[must_use]
    pub const fn open_issues(&self) -> Option<u64> {
        self.open_issues
    }

    /// How many of its issues are closed, on GitHub and Forgejo.
    #[must_use]
    pub const fn closed_issues(&self) -> Option<u64> {
        self.closed_issues
    }

    /// Its web page, on GitHub and GitLab; Forgejo names none.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// When it was made, where the forge says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, where the forge says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// When it was closed, on GitHub and Forgejo, where it was.
    #[must_use]
    pub const fn closed(&self) -> Option<Timestamp> {
        self.closed
    }
}

/// A milestone, as GitHub describes it, and Forgejo, which numbers it by
/// its `id`.
#[derive(Deserialize)]
pub(crate) struct HubMilestone {
    number: Option<Counted>,
    id: Option<Counted>,
    title: String,
    description: Option<String>,
    state: String,
    open_issues: Option<Counted>,
    closed_issues: Option<Counted>,
    html_url: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    closed_at: Option<String>,
    due_on: Option<String>,
}

impl HubMilestone {
    pub(crate) fn read(self, forge: Forge) -> Result<Milestone, Error> {
        let number = match forge {
            Forge::GitHub => self.number,
            Forge::GitLab | Forge::Forgejo => self.id,
        };
        let due = match self.due_on.as_deref() {
            Some(due) => Some(Offset::UTC.to_datetime(at(due)?).date()),
            None => None,
        };
        let number = number
            .map(|Counted(number)| number)
            .ok_or_else(|| Error::new(Kind::Malformed))?;
        Ok(Milestone {
            id: number,
            number,
            group: None,
            title: self.title,
            description: self.description,
            state: opened(&self.state, "open")?,
            due,
            open_issues: self.open_issues.map(|Counted(count)| count),
            closed_issues: self.closed_issues.map(|Counted(count)| count),
            url: self.html_url,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
            closed: at_any(self.closed_at.as_deref())?,
        })
    }
}

/// A milestone, as GitLab describes it.
#[derive(Deserialize)]
pub(crate) struct LabMilestone {
    #[serde(deserialize_with = "number")]
    id: u64,
    #[serde(deserialize_with = "number")]
    iid: u64,
    project_id: Option<Counted>,
    group_id: Option<Counted>,
    title: String,
    description: Option<String>,
    state: String,
    due_date: Option<String>,
    web_url: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl LabMilestone {
    /// The milestone it describes, as the API writes one.
    pub(crate) fn read(self) -> Result<Milestone, Error> {
        self.timed(at_any)
    }

    /// The milestone it describes, as a webhook writes one: its times as
    /// those of any of GitLab's hooks.
    #[cfg(feature = "events")]
    pub(crate) fn hooked(self) -> Result<Milestone, Error> {
        self.timed(hook_at_any)
    }

    /// The milestone it describes, each time read by `when`.
    fn timed(
        self,
        when: fn(Option<&str>) -> Result<Option<Timestamp>, Error>,
    ) -> Result<Milestone, Error> {
        // GitLab names the group of a group's milestone, and the project of
        // a project's.
        let group = match (self.project_id, self.group_id) {
            (None, Some(Counted(group))) => Some(group),
            _ => None,
        };
        Ok(Milestone {
            id: self.id,
            number: self.iid,
            group,
            title: self.title,
            description: self.description,
            state: opened(&self.state, "active")?,
            due: self.due_date.as_deref().map(day).transpose()?,
            open_issues: None,
            closed_issues: None,
            url: self.web_url,
            created: when(self.created_at.as_deref())?,
            updated: when(self.updated_at.as_deref())?,
            closed: None,
        })
    }
}

/// The state `said` is, `open` being what the forge says of an open
/// milestone.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is neither that nor `closed`.
fn opened(said: &str, open: &str) -> Result<State, Error> {
    match said {
        "closed" => Ok(State::Closed),
        said if said == open => Ok(State::Open),
        _ => Err(Error::new(Kind::Malformed)),
    }
}

/// The day `text` writes, as `YYYY-MM-DD` alone.
///
/// # Errors
///
/// [`Kind::Malformed`] where it writes no day that way.
pub(crate) fn day(text: &str) -> Result<Date, Error> {
    let written = match *text.as_bytes() {
        [y0, y1, y2, y3, b'-', m0, m1, b'-', d0, d1] => {
            let digits = [y0, y1, y2, y3, m0, m1, d0, d1];
            digits.iter().all(u8::is_ascii_digit)
        }
        _ => false,
    };
    if !written {
        return Err(Error::new(Kind::Malformed));
    }
    text.parse().map_err(|_| Error::new(Kind::Malformed))
}

/// The milestones one page of `forge`'s lists, and how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Milestone>, usize), Error> {
    let read: Vec<Milestone> = match forge {
        Forge::GitLab => json::<Vec<LabMilestone>>(body)?
            .into_iter()
            .map(LabMilestone::read)
            .collect::<Result<_, _>>()?,
        Forge::GitHub | Forge::Forgejo => json::<Vec<HubMilestone>>(body)?
            .into_iter()
            .map(|milestone| milestone.read(forge))
            .collect::<Result<_, _>>()?,
    };
    let listed = read.len();
    Ok((read, listed))
}

/// The milestone `forge` answered with by itself, as each forge answers
/// one asked for by its id.
fn by_id(forge: Forge, body: &[u8]) -> Result<Option<Milestone>, Error> {
    match forge {
        Forge::GitLab => json::<LabMilestone>(body)?.read().map(Some),
        Forge::GitHub | Forge::Forgejo => json::<HubMilestone>(body)?.read(forge).map(Some),
    }
}

/// The milestone `forge` answered with: on GitLab, the first its listing
/// holds, where it holds any.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Milestone>, Error> {
    match forge {
        Forge::GitLab => page(forge, body).map(|(read, _)| read.into_iter().next()),
        Forge::GitHub | Forge::Forgejo => json::<HubMilestone>(body)?.read(forge).map(Some),
    }
}

impl Repository {
    /// The flow that lists the milestones `which` names, as each forge
    /// orders them: GitHub by when each is due, the soonest first, GitLab
    /// and Forgejo the first made first.
    #[must_use]
    pub fn milestones(&self, which: Which) -> List<Milestone> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = match (forge, which) {
            (Forge::GitLab, Which::Open) => format!("/milestones?state=active&per_page={size}"),
            (Forge::GitLab, Which::All) => format!("/milestones?per_page={size}"),
            (Forge::GitHub | Forge::Forgejo, _) => {
                let state = which.state(false);
                format!("/milestones?state={state}&{}={size}", sized(forge))
            }
        };
        List::new(self, &tail, page)
    }

    /// The flow that reads the milestone `number`: it, or nothing where
    /// there is none. GitLab reads a milestone by an id of its instance, so
    /// there its listing is asked for the one with the number.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn milestone(&self, number: u64) -> Result<Get<Milestone>, Error> {
        let number = numbered(number)?;
        let tail = match self.forge() {
            Forge::GitLab => format!("/milestones?iids%5B%5D={number}"),
            Forge::GitHub | Forge::Forgejo => format!("/milestones/{number}"),
        };
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that reads the milestone whose [`id`](Milestone::id) is
    /// `id`: on GitLab the instance's id of it, and elsewhere its number,
    /// as [`milestone`](Self::milestone) reads it. It, or nothing where
    /// there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn milestone_by_id(&self, id: u64) -> Result<Get<Milestone>, Error> {
        let id = numbered(id)?;
        Ok(Get::new(
            self.forge(),
            self.get(&format!("/milestones/{id}")),
            by_id,
        ))
    }
}

impl Owner {
    /// The URL of what a GitLab group holds, below it, where it is one: a
    /// GitLab user, GitHub and Forgejo hold no milestones nor issues of an
    /// owner's own.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab group.
    pub(crate) fn group_url(&self, tail: &str) -> Result<String, Error> {
        match (self.forge(), self.kind()) {
            (Forge::GitLab, OwnerKind::Organization) => Ok(format!("{}{tail}", self.url())),
            _ => Err(Error::new(Kind::Unsupported)),
        }
    }

    /// The flow that lists the milestones `which` names of a GitLab
    /// group, its own and not its projects', the first made first, as
    /// GitLab lists them.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab group: GitHub and
    /// Forgejo keep milestones in repositories alone.
    pub fn milestones(&self, which: Which) -> Result<List<Milestone>, Error> {
        let size = self.page_size();
        let tail = match which {
            Which::Open => format!("/milestones?state=active&per_page={size}"),
            Which::All => format!("/milestones?per_page={size}"),
        };
        Ok(List::of(self.api(), self.group_url(&tail)?, page))
    }

    /// The flow that reads a GitLab group's milestone whose
    /// [`id`](Milestone::id) is `id`: it, or nothing where there is none.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where it is no GitLab group, and
    /// [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn milestone(&self, id: u64) -> Result<Get<Milestone>, Error> {
        let id = numbered(id)?;
        let url = self.group_url(&format!("/milestones/{id}"))?;
        let request = self.api().request(Method::Get, url);
        Ok(Get::new(Forge::GitLab, request, by_id))
    }
}

#[cfg(test)]
mod tests;
