//! GitHub's check suites of a commit: each app's checks of it, together.

use jiff::Timestamp;
use lunarlight_http::Stamped;
use serde::Deserialize;

use crate::answer::{at_any, json, number};
use crate::api::Forge;
use crate::check::{CheckState, run_state};
use crate::error::{Error, Kind};
use crate::list::{List, Weighed};
use crate::poll::{Pollable, sealed};
use crate::repository::{Repository, segment};

/// A GitHub check suite: what one app reported of a commit, its check
/// runs together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckSuite {
    id: u64,
    app: Option<String>,
    app_name: Option<String>,
    reference: Option<String>,
    sha: String,
    state: CheckState,
    said: String,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl CheckSuite {
    /// Its id on GitHub.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// The slug of the app that reported it, such as `github-actions`,
    /// whose suites are GitHub Actions' workflow runs.
    #[must_use]
    pub fn app(&self) -> Option<&str> {
        self.app.as_deref()
    }

    /// The name of the app that reported it.
    #[must_use]
    pub fn app_name(&self) -> Option<&str> {
        self.app_name.as_deref()
    }

    /// The branch it ran on, where GitHub names one.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// The commit it checked.
    #[must_use]
    pub fn sha(&self) -> &str {
        &self.sha
    }

    /// Where it stands, as a check run's state is read.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// GitHub's own word for where it stands, which
    /// [`state`](Self::state) reads: its conclusion, or its status before
    /// it has one.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// When it was made, where GitHub says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, where GitHub says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// The app a check suite is of.
#[derive(Deserialize)]
struct HubApp {
    slug: Option<String>,
    name: Option<String>,
}

/// A check suite, as GitHub describes it.
#[derive(Deserialize)]
pub(crate) struct HubSuite {
    #[serde(deserialize_with = "number")]
    id: u64,
    head_branch: Option<String>,
    head_sha: String,
    status: Option<String>,
    conclusion: Option<String>,
    app: Option<HubApp>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubSuite {
    pub(crate) fn read(self) -> Result<CheckSuite, Error> {
        // GitHub may write a suite's status as `null`, which says nothing
        // of it having ended: it reads as queued.
        let status = self.status.unwrap_or_else(|| "queued".to_owned());
        let (app, app_name) = self.app.map_or((None, None), |app| (app.slug, app.name));
        Ok(CheckSuite {
            id: self.id,
            app,
            app_name,
            reference: self.head_branch,
            sha: self.head_sha,
            state: run_state(&status, self.conclusion.as_deref()),
            said: self.conclusion.unwrap_or(status),
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// A page of GitHub's check suites of a commit.
#[derive(Deserialize)]
struct HubSuites {
    check_suites: Vec<HubSuite>,
}

/// The check suites one page of GitHub's lists, each weighed as a poll
/// does: by its id and when it last changed, or else when it was made.
fn page(_forge: Forge, body: &[u8]) -> Result<Vec<Weighed<CheckSuite>>, Error> {
    json::<HubSuites>(body)?
        .check_suites
        .into_iter()
        .map(|suite| {
            let suite = suite.read()?;
            let at = suite.updated.or(suite.created);
            Ok((Stamped::new(suite.id.to_string(), at), Some(suite)))
        })
        .collect()
}

impl sealed::Sealed for CheckSuite {
    /// Always: GitHub lists a commit's suites in no order a poll can stop
    /// in, so they are read whole, as few as a commit has.
    fn by_made(_forge: Forge) -> bool {
        true
    }
}

/// A check suite is weighed by its id and when it last changed, and a
/// commit's suites are read whole at every poll.
impl Pollable for CheckSuite {}

impl Repository {
    /// The flow that lists the check suites of the commit `reference`
    /// names, a sha, a branch or a tag: one for each app that checks it,
    /// GitHub Actions' among them.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no check
    /// suites; and [`Kind::BadName`] where `reference` is empty, `.` or
    /// `..`, or longer than [`MOST_NAME`](crate::MOST_NAME).
    pub fn check_suites(&self, reference: &str) -> Result<List<CheckSuite>, Error> {
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        let reference = segment(reference)?;
        let size = self.api().read_within().page_on(self.forge());
        let tail = format!("/commits/{reference}/check-suites?per_page={size}");
        Ok(List::stamped(self, &tail, page))
    }
}
