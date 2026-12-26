//! A GitHub check run, made on a commit and changed, with the annotations
//! that put what it found on the lines of the change under review.
//!
//! A check run is an app's: GitHub takes one only from a GitHub App's
//! installation token that has the `checks: write` permission, and answers
//! any other token, a person's or a workflow's without it, with `403`.

use std::fmt;

use lunarlight_http::{Flow, HttpError, Method, Request, Response, Step};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Reporting, page, reported, told, within};
use crate::answer::{filled, json, number};
use crate::api::{Forge, github_alone};
use crate::check::{CheckState, run_state};
use crate::error::{Error, Kind};
use crate::file::checked_path;
use crate::repository::{MOST_NAME, Repository, numbered, segment};

/// The most annotations one request carries: GitHub's Checks API takes no
/// more, and appends those of each later request to the run's.
pub const MOST_ANNOTATIONS: usize = 50;

/// The most bytes of a check run's summary. GitHub documents 65535
/// characters, and a text of no more bytes than that has no more
/// characters, however GitHub counts them.
pub const MOST_CHECK_SUMMARY: usize = 65_535;

/// The most bytes of a check run's text, its details, which GitHub
/// documents as it does the summary's.
pub const MOST_CHECK_TEXT: usize = 65_535;

/// The most bytes of an annotation's message. GitHub documents 64 KB,
/// which is at least this many bytes whichever thousand it counts by.
pub const MOST_ANNOTATION_MESSAGE: usize = 64_000;

/// The most bytes of an annotation's raw details, which GitHub documents
/// as it does the message's.
pub const MOST_ANNOTATION_DETAILS: usize = 64_000;

/// The most bytes of an annotation's title. GitHub documents 255
/// characters.
pub const MOST_ANNOTATION_TITLE: usize = 255;

/// What a check run that is done came to, as GitHub names each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Conclusion {
    /// It passed.
    Success,
    /// It failed.
    Failure,
    /// It neither passed nor failed, and does not stand in the way.
    Neutral,
    /// It was stopped before its end.
    Cancelled,
    /// It was not run, and does not stand in the way.
    Skipped,
    /// It ran out of time.
    TimedOut,
    /// It waits for a person to act, on the page its details are at.
    ActionRequired,
}

impl Conclusion {
    /// Every conclusion, in this order.
    pub const ALL: [Self; 7] = [
        Self::Success,
        Self::Failure,
        Self::Neutral,
        Self::Cancelled,
        Self::Skipped,
        Self::TimedOut,
        Self::ActionRequired,
    ];

    /// Its name, GitHub's own, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Neutral => "neutral",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
            Self::TimedOut => "timed_out",
            Self::ActionRequired => "action_required",
        }
    }
}

/// How far a check run is: waiting, running, or done with what it came to.
/// A run that is done always says what it came to, as GitHub refuses one
/// that does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Progress {
    /// It waits to be run: GitHub's `queued`, which a run made without a
    /// word of how far it is stands at.
    Queued,
    /// It is running: GitHub's `in_progress`.
    InProgress,
    /// It is done, GitHub's `completed`, and came to this.
    Completed(Conclusion),
}

impl Progress {
    /// GitHub's word for how far it is: its `status`.
    #[must_use]
    pub const fn status(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::InProgress => "in_progress",
            Self::Completed(_) => "completed",
        }
    }

    /// What it came to, where it is done.
    #[must_use]
    pub const fn conclusion(self) -> Option<Conclusion> {
        match self {
            Self::Completed(conclusion) => Some(conclusion),
            Self::Queued | Self::InProgress => None,
        }
    }
}

/// How loud an annotation is, as GitHub names each level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AnnotationLevel {
    /// Something to know.
    Notice,
    /// Something to look at.
    Warning,
    /// Something that is wrong.
    Failure,
}

impl AnnotationLevel {
    /// Every level, in this order.
    pub const ALL: [Self; 3] = [Self::Notice, Self::Warning, Self::Failure];

    /// Its name, GitHub's own, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Notice => "notice",
            Self::Warning => "warning",
            Self::Failure => "failure",
        }
    }
}

/// What a check run found on some lines of a file, which GitHub shows on
/// those lines of the change under review.
///
/// It is made of a path, a line, a level and a message, so that a caller
/// turns a finding of its own into one in a line or two:
///
/// ```
/// use lunarlight_forge::{Annotation, AnnotationLevel};
///
/// let found = Annotation::new("src/lib.rs", 12, AnnotationLevel::Warning, "unused import")
///     .columns(5, 18)
///     .title("lint");
/// assert_eq!(found.path(), "src/lib.rs");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    path: String,
    start: u32,
    end: u32,
    columns: Option<(u32, u32)>,
    level: AnnotationLevel,
    message: String,
    title: Option<String>,
    details: Option<String>,
}

impl Annotation {
    /// An annotation on the line `line` of the file at `path`, counted
    /// from one, of `level`, saying `message`. The path is written from
    /// the repository's root, as GitHub places an annotation by no other.
    #[must_use]
    pub fn new(path: &str, line: u32, level: AnnotationLevel, message: &str) -> Self {
        Self {
            path: path.to_owned(),
            start: line,
            end: line,
            columns: None,
            level,
            message: message.to_owned(),
            title: None,
            details: None,
        }
    }

    /// The same annotation, on its line and every line after it through
    /// `line`.
    #[must_use]
    pub const fn through(mut self, line: u32) -> Self {
        self.end = line;
        self
    }

    /// The same annotation, on the columns `start` through `end` of its
    /// line, each counted from one. GitHub takes columns of an annotation
    /// on one line alone.
    #[must_use]
    pub const fn columns(mut self, start: u32, end: u32) -> Self {
        self.columns = Some((start, end));
        self
    }

    /// The same annotation, titled `title`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    /// The same annotation, with `details` beside it, shown as they are
    /// written: a tool's own output.
    #[must_use]
    pub fn raw_details(mut self, details: &str) -> Self {
        self.details = Some(details.to_owned());
        self
    }

    /// The file it is on.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// As GitHub's API takes it.
    ///
    /// # Errors
    ///
    /// As [`Repository::update_check_run`] says of an annotation.
    fn written(&self) -> Result<Value, Error> {
        let path = checked_path(&self.path)?;
        if self.start == 0 || self.end < self.start {
            return Err(Error::new(Kind::BadName));
        }
        let mut body = Map::new();
        body.insert("path".to_owned(), Value::from(path));
        body.insert("start_line".to_owned(), Value::from(self.start));
        body.insert("end_line".to_owned(), Value::from(self.end));
        if let Some((from, to)) = self.columns {
            if self.start != self.end {
                return Err(Error::new(Kind::Unsupported));
            }
            if from == 0 || to < from {
                return Err(Error::new(Kind::BadName));
            }
            body.insert("start_column".to_owned(), Value::from(from));
            body.insert("end_column".to_owned(), Value::from(to));
        }
        body.insert(
            "annotation_level".to_owned(),
            Value::from(self.level.name()),
        );
        let message = told(&self.message, MOST_ANNOTATION_MESSAGE)?;
        body.insert("message".to_owned(), Value::from(message));
        if let Some(title) = &self.title {
            let title = within(title, MOST_ANNOTATION_TITLE)?;
            body.insert("title".to_owned(), Value::from(title));
        }
        if let Some(details) = &self.details {
            let details = within(details, MOST_ANNOTATION_DETAILS)?;
            body.insert("raw_details".to_owned(), Value::from(details));
        }
        Ok(Value::Object(body))
    }
}

/// What a check run shows on its page: a title, a summary in Markdown, and
/// any longer text below it, in Markdown too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckOutput {
    title: String,
    summary: String,
    text: Option<String>,
}

impl CheckOutput {
    /// An output titled `title`, whose summary is `summary`, Markdown.
    #[must_use]
    pub fn new(title: &str, summary: &str) -> Self {
        Self {
            title: title.to_owned(),
            summary: summary.to_owned(),
            text: None,
        }
    }

    /// The same output, with `text` below its summary, Markdown.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.text = Some(text.to_owned());
        self
    }

    /// As GitHub's API takes it, with no annotation.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where the title or the summary is blank, and
    /// [`Kind::TooLong`] where the title is longer than [`MOST_NAME`], the
    /// summary than [`MOST_CHECK_SUMMARY`] or the text than
    /// [`MOST_CHECK_TEXT`].
    fn written(&self) -> Result<Map<String, Value>, Error> {
        let mut body = Map::new();
        let title = told(&self.title, MOST_NAME)?;
        body.insert("title".to_owned(), Value::from(title));
        let summary = told(&self.summary, MOST_CHECK_SUMMARY)?;
        body.insert("summary".to_owned(), Value::from(summary));
        if let Some(text) = &self.text {
            let text = within(text, MOST_CHECK_TEXT)?;
            body.insert("text".to_owned(), Value::from(text));
        }
        Ok(body)
    }
}

/// What a check run is made with or changed to, but for its commit and its
/// annotations: each part where the caller names it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Parts {
    name: Option<String>,
    progress: Option<Progress>,
    output: Option<CheckOutput>,
    details_url: Option<String>,
    external_id: Option<String>,
}

/// The members of a body, and the output apart, which each request of an
/// update carries with its own annotations.
type Written = (Map<String, Value>, Option<Map<String, Value>>);

impl Parts {
    /// As GitHub's API takes them: every member but the output, and the
    /// output.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] where the name is blank, [`Kind::BadUrl`] where the
    /// page is no `https` or `http` URL, [`Kind::TooLong`] where the name,
    /// the page's address or the id is longer than [`MOST_NAME`], and as
    /// [`CheckOutput::written`] says of the output.
    fn written(&self) -> Result<Written, Error> {
        let mut body = Map::new();
        if let Some(name) = &self.name {
            body.insert("name".to_owned(), Value::from(told(name, MOST_NAME)?));
        }
        if let Some(progress) = self.progress {
            body.insert("status".to_owned(), Value::from(progress.status()));
            if let Some(conclusion) = progress.conclusion() {
                body.insert("conclusion".to_owned(), Value::from(conclusion.name()));
            }
        }
        if let Some(url) = &self.details_url {
            body.insert("details_url".to_owned(), Value::from(page(url, MOST_NAME)?));
        }
        if let Some(id) = &self.external_id {
            body.insert(
                "external_id".to_owned(),
                Value::from(within(id, MOST_NAME)?),
            );
        }
        let output = self.output.as_ref().map(CheckOutput::written).transpose()?;
        Ok((body, output))
    }
}

/// A check run to make on a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCheckRun {
    head_sha: String,
    parts: Parts,
}

impl NewCheckRun {
    /// A check run named `name` on the commit `head_sha`, queued until
    /// [`progress`](Self::progress) says how far it is. A branch requires
    /// a check by this name.
    #[must_use]
    pub fn new(name: &str, head_sha: &str) -> Self {
        Self {
            head_sha: head_sha.to_owned(),
            parts: Parts {
                name: Some(name.to_owned()),
                ..Parts::default()
            },
        }
    }

    /// The same run, as far as `progress` says.
    #[must_use]
    pub const fn progress(mut self, progress: Progress) -> Self {
        self.parts.progress = Some(progress);
        self
    }

    /// The same run, showing `output` on its page.
    #[must_use]
    pub fn output(mut self, output: CheckOutput) -> Self {
        self.parts.output = Some(output);
        self
    }

    /// The same run, its details at the page `url` in place of the app's
    /// own page.
    #[must_use]
    pub fn details_url(mut self, url: &str) -> Self {
        self.parts.details_url = Some(url.to_owned());
        self
    }

    /// The same run, known to the system that reports it as `id`.
    #[must_use]
    pub fn external_id(mut self, id: &str) -> Self {
        self.parts.external_id = Some(id.to_owned());
        self
    }
}

/// What a check run is changed to: each part the caller names, every other
/// left as it is, and the annotations added to those it has.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckRunEdit {
    parts: Parts,
    annotations: Vec<Annotation>,
}

impl CheckRunEdit {
    /// A change of nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same change, naming the run `name`.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.parts.name = Some(name.to_owned());
        self
    }

    /// The same change, the run as far as `progress` says.
    #[must_use]
    pub const fn progress(mut self, progress: Progress) -> Self {
        self.parts.progress = Some(progress);
        self
    }

    /// The same change, the run showing `output` on its page. Annotations
    /// are part of an output, so a change that adds any names one.
    #[must_use]
    pub fn output(mut self, output: CheckOutput) -> Self {
        self.parts.output = Some(output);
        self
    }

    /// The same change, the run's details at the page `url`.
    #[must_use]
    pub fn details_url(mut self, url: &str) -> Self {
        self.parts.details_url = Some(url.to_owned());
        self
    }

    /// The same change, the run known to the system that reports it as
    /// `id`.
    #[must_use]
    pub fn external_id(mut self, id: &str) -> Self {
        self.parts.external_id = Some(id.to_owned());
        self
    }

    /// The same change, adding `annotations` after those it adds already,
    /// in their order.
    #[must_use]
    pub fn annotations(mut self, annotations: impl IntoIterator<Item = Annotation>) -> Self {
        self.annotations.extend(annotations);
        self
    }
}

/// A check run, as GitHub answers one made or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRun {
    id: u64,
    name: String,
    head_sha: String,
    state: CheckState,
    said: String,
    url: Option<String>,
    details_url: Option<String>,
    external_id: Option<String>,
}

impl CheckRun {
    /// Its id, which a change of it names.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The commit it is on.
    #[must_use]
    pub fn head_sha(&self) -> &str {
        &self.head_sha
    }

    /// Where it stands, as a check run listed is read.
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

    /// Its page on GitHub, where the answer names it.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The page its details are at, where it names one.
    #[must_use]
    pub fn details_url(&self) -> Option<&str> {
        self.details_url.as_deref()
    }

    /// What the system that reports it knows it as, where it says.
    #[must_use]
    pub fn external_id(&self) -> Option<&str> {
        self.external_id.as_deref()
    }
}

/// A check run, as GitHub describes one it made or changed.
#[derive(Deserialize)]
struct HubRun {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    head_sha: String,
    status: String,
    conclusion: Option<String>,
    html_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    details_url: Option<String>,
    #[serde(default, deserialize_with = "filled")]
    external_id: Option<String>,
}

/// The check run GitHub answered with.
fn read(_forge: Forge, body: &[u8]) -> Result<CheckRun, Error> {
    let run: HubRun = json(body)?;
    Ok(CheckRun {
        id: run.id,
        name: run.name,
        head_sha: run.head_sha,
        state: run_state(&run.status, run.conclusion.as_deref()),
        said: run.conclusion.unwrap_or(run.status),
        url: run.html_url,
        details_url: run.details_url,
        external_id: run.external_id,
    })
}

/// Why a check run was not changed, or not all of it, and how many of its
/// annotations GitHub had taken by then.
#[derive(Debug)]
pub struct AnnotateError {
    error: Box<Error>,
    sent: usize,
}

impl AnnotateError {
    /// Why, as every flow of the crate says.
    #[must_use]
    pub fn error(&self) -> &Error {
        &self.error
    }

    /// The error's kind, in `snake_case`, as [`Error::kind`] names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.error.kind()
    }

    /// How many annotations the requests answered before it carried, the
    /// first of the change's: GitHub has those, and a caller that tries
    /// again sends the ones after them.
    #[must_use]
    pub const fn sent(&self) -> usize {
        self.sent
    }
}

impl fmt::Display for AnnotateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}, after {} annotations were sent",
            self.error, self.sent
        )
    }
}

impl std::error::Error for AnnotateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&*self.error)
    }
}

/// Nothing answered, and nothing says how far the flow was: it counts no
/// annotation. [`run`](crate::run) asks the flow instead, which does.
impl From<HttpError> for AnnotateError {
    fn from(http: HttpError) -> Self {
        Self {
            error: Box::new(Error::unanswered(http)),
            sent: 0,
        }
    }
}

/// The flow that changes a check run and adds its annotations,
/// [`MOST_ANNOTATIONS`] to a request, in their order, and finds the run as
/// GitHub answers it last.
///
/// Every request carries the output, as GitHub takes annotations as part
/// of one. The last carries every other part of the change as well, so a
/// run is named, moved on or concluded only once every annotation before
/// the last request's is there: a change that fails part way leaves the
/// run as far as it was, with the annotations sent so far, which the
/// [`AnnotateError`] counts.
///
/// No request is said to be repeatable: GitHub appends the annotations of
/// each, so one sent twice adds its annotations twice.
#[derive(Debug)]
pub struct Annotating {
    repository: Repository,
    tail: String,
    members: Map<String, Value>,
    output: Option<Map<String, Value>>,
    batches: Vec<Vec<Value>>,
    at: usize,
}

impl Annotating {
    /// How many annotations the requests answered so far carried.
    #[must_use]
    pub fn sent(&self) -> usize {
        self.batches.iter().take(self.at).map(Vec::len).sum()
    }

    /// The request that carries the batch the flow is at.
    fn request(&self) -> Request {
        let last = self.at.saturating_add(1) >= self.batches.len();
        let mut body = if last {
            self.members.clone()
        } else {
            Map::new()
        };
        if let Some(output) = &self.output {
            let mut output = output.clone();
            if let Some(batch) = self.batches.get(self.at) {
                output.insert("annotations".to_owned(), Value::Array(batch.clone()));
            }
            body.insert("output".to_owned(), Value::Object(output));
        }
        self.repository
            .send(Method::Patch, &self.tail, &Value::Object(body))
    }

    /// `error`, with how many annotations were sent before it.
    fn failed(&self, error: Error) -> AnnotateError {
        AnnotateError {
            error: Box::new(error),
            sent: self.sent(),
        }
    }
}

impl Flow for Annotating {
    type Output = CheckRun;
    type Error = AnnotateError;

    fn start(&mut self) -> Request {
        self.at = 0;
        self.request()
    }

    /// # Errors
    ///
    /// An [`AnnotateError`] that holds why and counts the annotations sent
    /// before it: [`Kind::Missing`] where GitHub answers `404`, the
    /// repository or the run not there, or not shown to the token;
    /// [`Kind::Forbidden`] where the token may not write checks;
    /// [`Kind::RateLimited`] where the rate limit was reached;
    /// [`Kind::Answered`] for any other refusal, such as the `422` of an
    /// annotation GitHub does not take; and [`Kind::TooLong`] or
    /// [`Kind::Malformed`] where an answer is too long, or the last is
    /// not a check run, the annotations of its request counted, as GitHub
    /// took them.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, AnnotateError> {
        let forge = self.repository.forge();
        let body = reported(forge, &response);
        // GitHub took the annotations of a request it answered a success
        // to, whatever became of the answer's body.
        if response.succeeded() {
            self.at = self.at.saturating_add(1);
        }
        if body.is_ok() && self.at < self.batches.len() {
            return Ok(Step::Send(self.request()));
        }
        body.and_then(|body| read(forge, body))
            .map(Step::Done)
            .map_err(|error| self.failed(error))
    }

    /// Nothing answered: the annotations sent before it are counted, as
    /// they are for any refusal.
    fn unanswered(&self, http: HttpError) -> Self::Error {
        self.failed(Error::unanswered(http))
    }
}

impl Repository {
    /// The flow that makes the check run `run` on its commit and reads it
    /// as GitHub made it, with the id a change of it names.
    ///
    /// The token is a GitHub App's installation token with the `checks:
    /// write` permission: GitHub takes a check run from no other, and
    /// answers `403` to one without it. A token that may only set
    /// statuses reports through [`set_status`](Self::set_status).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, which have no check
    /// runs; [`Kind::BadName`] where the commit is empty, `.` or `..`, or
    /// longer than is read; [`Kind::Empty`] where the name, or an output's
    /// title or summary, is blank; [`Kind::BadUrl`] where the page of its
    /// details is no `https` or `http` URL; and [`Kind::TooLong`] where the
    /// name, the page's address, the id or the output's title is longer
    /// than [`MOST_NAME`], its summary than [`MOST_CHECK_SUMMARY`] or its
    /// text than [`MOST_CHECK_TEXT`].
    pub fn create_check_run(&self, run: &NewCheckRun) -> Result<Reporting<CheckRun>, Error> {
        github_alone(self.forge())?;
        segment(&run.head_sha)?;
        let (mut body, output) = run.parts.written()?;
        body.insert("head_sha".to_owned(), Value::from(run.head_sha.as_str()));
        if let Some(output) = output {
            body.insert("output".to_owned(), Value::Object(output));
        }
        let request = self.send(Method::Post, "/check-runs", &Value::Object(body));
        Ok(Reporting::new(self.forge(), request, read))
    }

    /// The flow that changes the check run `id` as `edit` says and adds
    /// its annotations, [`MOST_ANNOTATIONS`] to a request, as
    /// [`Annotating`] sends them.
    ///
    /// The token is the app's that made the run, with the `checks: write`
    /// permission, as [`create_check_run`](Self::create_check_run) says.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on GitLab and Forgejo, and where an
    /// annotation names columns over more than one line, which GitHub does
    /// not take; [`Kind::BadName`] where `id` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER), or an annotation's line or
    /// column is none, or ends before it starts; [`Kind::BadPath`] where
    /// an annotation's path is not a file's; [`Kind::Empty`] where the
    /// change names nothing, adds annotations with no output, or a name, a
    /// title, a summary or a message is blank; [`Kind::BadUrl`] where the
    /// page of its details is no `https` or `http` URL; and
    /// [`Kind::TooLong`] as [`create_check_run`](Self::create_check_run)
    /// says, or where an annotation's message is longer than
    /// [`MOST_ANNOTATION_MESSAGE`], its title than
    /// [`MOST_ANNOTATION_TITLE`] or its details than
    /// [`MOST_ANNOTATION_DETAILS`].
    pub fn update_check_run(&self, id: u64, edit: &CheckRunEdit) -> Result<Annotating, Error> {
        github_alone(self.forge())?;
        let id = numbered(id)?;
        let (members, output) = edit.parts.written()?;
        let annotations = edit
            .annotations
            .iter()
            .map(Annotation::written)
            .collect::<Result<Vec<_>, _>>()?;
        let bare = members.is_empty() || !annotations.is_empty();
        if output.is_none() && bare {
            return Err(Error::new(Kind::Empty));
        }
        Ok(Annotating {
            repository: self.clone(),
            tail: format!("/check-runs/{id}"),
            members,
            output,
            batches: annotations
                .chunks(MOST_ANNOTATIONS)
                .map(<[Value]>::to_vec)
                .collect(),
            at: 0,
        })
    }
}
