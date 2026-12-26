//! What a check came to, written on a commit: a status on every forge, and
//! on GitHub a check run with its annotations.

use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde_json::{Map, Value};

use crate::answer::{checked, said};
use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::issue::blank;
use crate::repository::{MOST_NAME, Repository, segment};
use crate::runs::{CommitStatus, status_set};

mod run;

pub use run::{
    AnnotateError, Annotating, Annotation, AnnotationLevel, CheckOutput, CheckRun, CheckRunEdit,
    Conclusion, MOST_ANNOTATION_DETAILS, MOST_ANNOTATION_MESSAGE, MOST_ANNOTATION_TITLE,
    MOST_ANNOTATIONS, MOST_CHECK_SUMMARY, MOST_CHECK_TEXT, NewCheckRun, Progress,
};

/// The most bytes of a status's description, and of the address of its
/// page, that GitLab takes: it documents 255 characters of each, and a
/// text of no more bytes than that has no more characters.
pub const GITLAB_MOST_STATUS_TEXT: usize = 255;

/// The most bytes of a status's description, and of the address of its
/// page, that are sent to `forge`: [`GITLAB_MOST_STATUS_TEXT`] on GitLab,
/// which documents its limit, and [`MOST_NAME`] on GitHub and Forgejo,
/// which document none.
#[must_use]
pub const fn most_status_text(forge: Forge) -> usize {
    match forge {
        Forge::GitLab => GITLAB_MOST_STATUS_TEXT,
        Forge::GitHub | Forge::Forgejo => MOST_NAME,
    }
}

/// `text`, where it is no longer than `most` bytes.
///
/// # Errors
///
/// [`Kind::TooLong`] where it is longer.
pub(crate) fn within(text: &str, most: usize) -> Result<&str, Error> {
    if text.len() > most {
        return Err(Error::new(Kind::TooLong));
    }
    Ok(text)
}

/// `text`, where it says something in no more than `most` bytes.
///
/// # Errors
///
/// [`Kind::Empty`] where it is blank, and [`Kind::TooLong`] where it is
/// longer than `most` bytes.
pub(crate) fn told(text: &str, most: usize) -> Result<&str, Error> {
    if blank(text) {
        return Err(Error::new(Kind::Empty));
    }
    within(text, most)
}

/// The schemes of a page a forge links a check to.
const WEB: [&str; 2] = ["https://", "http://"];

/// `url`, the address of a page, where a forge links to it: an `https` or
/// an `http` URL of no more than `most` bytes. No forge links a check to
/// another scheme's, and one that is handed it refuses the whole write.
///
/// # Errors
///
/// [`Kind::BadUrl`] where it is of another scheme or names nothing after
/// it, and [`Kind::TooLong`] where it is longer than `most` bytes.
pub(crate) fn page(url: &str, most: usize) -> Result<&str, Error> {
    let web = WEB.iter().any(|scheme| {
        url.strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty())
    });
    if !web {
        return Err(Error::new(Kind::BadUrl));
    }
    within(url, most)
}

/// The body of `response` to a write that reports on a commit, where the
/// forge took it; else the refusal it is. A `404` is what the write names
/// not there, the repository, the commit or the check run, or not shown to
/// the token, as each forge answers both alike.
///
/// # Errors
///
/// [`Kind::Missing`] as above, with what the forge said of it, and as
/// [`checked`] says otherwise.
pub(crate) fn reported(forge: Forge, response: &Response) -> Result<&[u8], Error> {
    if response.status == status::NOT_FOUND {
        return Err(Error::answered(
            Kind::Missing,
            response.status,
            said(response),
        ));
    }
    checked(forge, response)
}

/// Where a check stands, as a caller reports it: one set of states for
/// every forge, each written as the forge names it.
///
/// A forge that has no word for a state is not sent another in its place:
/// [`Repository::set_status`] refuses it as [`Kind::Unsupported`], so a
/// check that was cancelled never reads as one that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StatusState {
    /// Not started yet: every forge's `pending`.
    Pending,
    /// Started and not done: GitLab's `running`. GitHub and Forgejo have
    /// no such status, and say `pending` until a check is done.
    Running,
    /// Done, and it passed: every forge's `success`.
    Passed,
    /// Done, and it failed: GitHub's and Forgejo's `failure`, GitLab's
    /// `failed`.
    Failed,
    /// It could not be run to its end: GitHub's and Forgejo's `error`.
    /// GitLab has no such status.
    Errored,
    /// It was stopped before its end: GitLab's `canceled`. GitHub and
    /// Forgejo have no such status.
    Cancelled,
}

impl StatusState {
    /// Every state, in this order.
    pub const ALL: [Self; 6] = [
        Self::Pending,
        Self::Running,
        Self::Passed,
        Self::Failed,
        Self::Errored,
        Self::Cancelled,
    ];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Errored => "errored",
            Self::Cancelled => "cancelled",
        }
    }

    /// The word `forge` has for it, where it has one.
    #[must_use]
    pub const fn said_on(self, forge: Forge) -> Option<&'static str> {
        match (forge, self) {
            (_, Self::Pending) => Some("pending"),
            (_, Self::Passed) => Some("success"),
            (Forge::GitLab, Self::Running) => Some("running"),
            (Forge::GitLab, Self::Failed) => Some("failed"),
            (Forge::GitLab, Self::Cancelled) => Some("canceled"),
            (Forge::GitHub | Forge::Forgejo, Self::Failed) => Some("failure"),
            (Forge::GitHub | Forge::Forgejo, Self::Errored) => Some("error"),
            (Forge::GitLab, Self::Errored)
            | (Forge::GitHub | Forge::Forgejo, Self::Running | Self::Cancelled) => None,
        }
    }
}

/// A status to set on a commit: where the check stands, and what it is
/// of, what it says and where its page is, each where the caller says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStatus {
    state: StatusState,
    context: Option<String>,
    description: Option<String>,
    target_url: Option<String>,
}

impl NewStatus {
    /// A status that says a check stands at `state`, of the forge's own
    /// context, `default`, until [`context`](Self::context) names another.
    #[must_use]
    pub const fn new(state: StatusState) -> Self {
        Self {
            state,
            context: None,
            description: None,
            target_url: None,
        }
    }

    /// The same status, of the check `name`: GitHub's and Forgejo's
    /// context, GitLab's name. A status set again with the same name
    /// replaces the one before it as the latest of that name, and a branch
    /// requires a check by it.
    #[must_use]
    pub fn context(mut self, name: &str) -> Self {
        self.context = Some(name.to_owned());
        self
    }

    /// The same status, saying `text` of itself, a line a person reads
    /// beside its name.
    #[must_use]
    pub fn description(mut self, text: &str) -> Self {
        self.description = Some(text.to_owned());
        self
    }

    /// The same status, linking to the page at `url`, where its details
    /// are.
    #[must_use]
    pub fn target_url(mut self, url: &str) -> Self {
        self.target_url = Some(url.to_owned());
        self
    }

    /// The body that sets it on `forge`.
    ///
    /// # Errors
    ///
    /// As [`Repository::set_status`] says of the status.
    fn written(&self, forge: Forge) -> Result<Map<String, Value>, Error> {
        let Some(state) = self.state.said_on(forge) else {
            return Err(Error::new(Kind::Unsupported));
        };
        let most = most_status_text(forge);
        let named = match forge {
            Forge::GitLab => "name",
            Forge::GitHub | Forge::Forgejo => "context",
        };
        let mut body = Map::new();
        body.insert("state".to_owned(), Value::from(state));
        if let Some(context) = &self.context {
            body.insert(named.to_owned(), Value::from(told(context, MOST_NAME)?));
        }
        if let Some(description) = &self.description {
            let text = within(description, most)?;
            body.insert("description".to_owned(), Value::from(text));
        }
        if let Some(url) = &self.target_url {
            body.insert("target_url".to_owned(), Value::from(page(url, most)?));
        }
        Ok(body)
    }
}

/// The flow that writes what a check came to, a status or a check run, and
/// reads what the forge made of it.
///
/// Its request is not said to be repeatable: sent twice, it sets two
/// statuses or makes two check runs.
#[derive(Debug)]
pub struct Reporting<T> {
    forge: Forge,
    request: Request,
    read: fn(Forge, &[u8]) -> Result<T, Error>,
}

impl<T> Reporting<T> {
    pub(crate) const fn new(
        forge: Forge,
        request: Request,
        read: fn(Forge, &[u8]) -> Result<T, Error>,
    ) -> Self {
        Self {
            forge,
            request,
            read,
        }
    }
}

impl<T> Flow for Reporting<T> {
    type Output = T;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Missing`] where the forge answers `404`: the repository or
    /// the commit is not there, or the token may not see it.
    /// [`Kind::Forbidden`] where the token may not write it, as a token
    /// without the `checks: write` permission may not make a check run.
    /// [`Kind::RateLimited`] where the forge's rate limit was reached.
    /// [`Kind::Answered`] for any other refusal, such as the `422` of a
    /// commit that is not in the repository, each with what the forge
    /// said; and where the answer is too long or not what was made, as
    /// every answer is refused.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        (self.read)(self.forge, reported(self.forge, &response)?).map(Step::Done)
    }
}

impl Repository {
    /// The flow that sets `status` on the commit `sha` and reads the
    /// status the forge made of it: GitHub's and Forgejo's commit status,
    /// and on GitLab the status of an external job of the commit's
    /// pipeline, which GitLab makes a pipeline for where the commit has
    /// none.
    ///
    /// Any token that may write to the repository sets one: on GitHub one
    /// with the `statuses: write` permission or the `repo:status` scope,
    /// which a token that may not make a check run can still have; on
    /// GitLab one of the `api` scope and the Developer role; on Forgejo
    /// one of the `write:repository` scope. GitHub keeps at most a
    /// thousand statuses of one context on a commit, and refuses the next.
    ///
    /// GitLab moves a status from one state to the next as its jobs move:
    /// it refuses one set back from done to `pending`, and answers `409`
    /// where another write to the same commit is under way, which a caller
    /// tries again.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `sha` is empty, `.` or `..`, or longer than
    /// is read; [`Kind::Unsupported`] where the forge has no word for the
    /// state, as [`StatusState::said_on`] says; [`Kind::Empty`] where the
    /// context is blank; [`Kind::BadUrl`] where the page is no `https` or
    /// `http` URL; and [`Kind::TooLong`] where the context is longer than
    /// [`MOST_NAME`], or the description or the page's address longer than
    /// [`most_status_text`] says of the forge.
    pub fn set_status(
        &self,
        sha: &str,
        status: &NewStatus,
    ) -> Result<Reporting<CommitStatus>, Error> {
        let sha = segment(sha)?;
        let body = status.written(self.forge())?;
        let tail = format!("/statuses/{sha}");
        let request = self.send(Method::Post, &tail, &Value::Object(body));
        Ok(Reporting::new(self.forge(), request, status_set))
    }
}

#[cfg(test)]
mod tests;
