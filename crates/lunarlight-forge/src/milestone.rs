//! A repository's milestones: listed, and read by their number.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::Offset;
use serde::Deserialize;

use crate::answer::{Counted, at, at_any, json, number};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::repository::{Repository, numbered};
use crate::single::Get;
use crate::state::{State, Which};

/// A milestone, as any of the forges describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Milestone {
    number: u64,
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
struct HubMilestone {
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
    fn read(self, forge: Forge) -> Result<Milestone, Error> {
        let number = match forge {
            Forge::GitHub => self.number,
            Forge::GitLab | Forge::Forgejo => self.id,
        };
        let due = match self.due_on.as_deref() {
            Some(due) => Some(Offset::UTC.to_datetime(at(due)?).date()),
            None => None,
        };
        Ok(Milestone {
            number: number
                .map(|Counted(number)| number)
                .ok_or_else(|| Error::new(Kind::Malformed))?,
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
struct LabMilestone {
    #[serde(deserialize_with = "number")]
    iid: u64,
    title: String,
    description: Option<String>,
    state: String,
    due_date: Option<String>,
    web_url: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl LabMilestone {
    fn read(self) -> Result<Milestone, Error> {
        Ok(Milestone {
            number: self.iid,
            title: self.title,
            description: self.description,
            state: opened(&self.state, "active")?,
            due: self.due_date.as_deref().map(day).transpose()?,
            open_issues: None,
            closed_issues: None,
            url: self.web_url,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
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
fn day(text: &str) -> Result<Date, Error> {
    let written = text.len() == 10
        && text.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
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
}

#[cfg(test)]
mod tests;
