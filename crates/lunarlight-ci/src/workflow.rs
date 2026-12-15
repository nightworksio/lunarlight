//! A GitHub Actions workflow file, read through `lunarlight-yaml`: its
//! triggers, its permissions, and its jobs with each step's `uses:`.
//!
//! A workflow is a stranger's YAML, so it is read within the bounds the
//! caller hands `yaml`, which refuses an alias that multiplies a few lines
//! into millions of values, and resolves each anchor to the value it names.
//! A plain `<<` is the key it is written as, whatever the options say, as
//! the runner's own reader has no merge keys and reads it so.
//! An expression, `${{ … }}`, is kept as the text it is written as and
//! never evaluated: what it comes to is the runner's to say, at run time.
//! Forgejo's and Gitea's workflows are written the same way, and read the
//! same.
//!
//! What it is for is a check over a repository's workflows, such as
//! whether each action is pinned to a full commit: every `uses:` is read
//! by [`Uses::read`], and keeps the line it is on, for a finding to name.
//! A composite action's metadata file, `action.yml`, runs steps as a job
//! does, and [`ActionFile`] reads it the same way.

mod uses;

use std::fmt;

use lunarlight_lines::{Ends, Lines};
use lunarlight_yaml::{Mapping, MergeKeys, Node, Value};

/// The bounds a workflow is read within, which `yaml` holds it to.
pub use lunarlight_yaml::Options;
pub use uses::{Action, Docker, Local, Uses, UsesError, UsesKind};

/// A workflow, as read.
///
/// ```
/// use lunarlight_ci::workflow::{Options, Workflow};
///
/// let text = "on: [push]\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n";
/// let workflow = Workflow::read(text, &Options::new())?;
/// assert_eq!(workflow.triggers()[0].event(), "push");
/// let used = workflow.uses().next().expect("one step uses an action");
/// assert_eq!((used.text(), used.line(), used.pinned()), ("actions/checkout@v4", 5, false));
/// # Ok::<(), lunarlight_ci::workflow::WorkflowError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    name: Option<String>,
    triggers: Vec<Trigger>,
    permissions: Option<Permissions>,
    jobs: Vec<Job>,
}

impl Workflow {
    /// The workflow `text` holds, read within `options`.
    ///
    /// A key the reader has no use for is passed over, so a workflow that
    /// a newer runner reads is read here too. A key it reads is held to
    /// the shape the runner takes it in.
    ///
    /// # Errors
    ///
    /// [`WorkflowKind::Yaml`] where `yaml` refuses the text, as its
    /// [`Kind`](lunarlight_yaml::Kind) says: a key twice or a tag, which
    /// the runner refuses too, among them; and [`WorkflowKind::Shape`]
    /// where the workflow, a job or a step is not a mapping, or a value it
    /// reads is not in the shape a runner takes. Each names the line it is
    /// on.
    pub fn read(text: &str, options: &Options) -> Result<Self, WorkflowError> {
        let document = document(text, options)?;
        let reading = Reading::of(text);
        let top = reading.mapping(document.root())?;
        let jobs = match top.get("jobs") {
            Some(jobs) => reading
                .mapping(jobs)?
                .members()
                .map(|(id, job)| reading.job(id.name(), id.at(), job))
                .collect::<Result<_, _>>()?,
            None => Vec::new(),
        };
        Ok(Self {
            name: reading.text(top.get("name"))?,
            triggers: top
                .get("on")
                .map_or(Ok(Vec::new()), |on| reading.triggers(on))?,
            permissions: reading.permissions(top.get("permissions"))?,
            jobs,
        })
    }

    /// Its `name`, as written.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// What runs it, in the order its `on` names them.
    #[must_use]
    pub fn triggers(&self) -> &[Trigger] {
        &self.triggers
    }

    /// The permissions every job is given unless it names its own.
    #[must_use]
    pub const fn permissions(&self) -> Option<&Permissions> {
        self.permissions.as_ref()
    }

    /// Its jobs, in the order they are written.
    #[must_use]
    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    /// Every `uses:` of it, in the order they are written: each job's that
    /// calls a reusable workflow, and each step's.
    pub fn uses(&self) -> impl Iterator<Item = &Used> {
        self.jobs.iter().flat_map(|job| {
            job.uses
                .iter()
                .chain(job.steps.iter().filter_map(|step| step.uses.as_ref()))
        })
    }
}

/// One event a workflow runs on, with the filters it is narrowed by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    event: String,
    filters: Vec<(String, Vec<String>)>,
}

impl Trigger {
    /// The event, such as `push` or `pull_request_target`.
    #[must_use]
    pub fn event(&self) -> &str {
        &self.event
    }

    /// Each filter, in the order written: its key, such as `branches`,
    /// `tags-ignore`, `paths` or `types`, and its values. A schedule's are
    /// under `cron`, one for each of its entries. A key whose value is a
    /// mapping, such as `inputs`, is no filter and is not here.
    #[must_use]
    pub fn filters(&self) -> &[(String, Vec<String>)] {
        &self.filters
    }

    /// The values of the filter `name`, where it is written.
    #[must_use]
    pub fn filter(&self, name: &str) -> Option<&[String]> {
        self.filters
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, values)| values.as_slice())
    }
}

/// What a workflow or a job may do with its `GITHUB_TOKEN`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Permissions {
    /// `read-all`: every scope read.
    ReadAll,
    /// `write-all`: every scope written.
    WriteAll,
    /// Each scope named, with its access, in the order written; every other
    /// scope none. `{}` names none.
    Scopes(Vec<(String, Access)>),
}

impl Permissions {
    /// The access to `scope`, such as `contents` or `id-token`.
    #[must_use]
    pub fn access(&self, scope: &str) -> Access {
        match self {
            Self::ReadAll => Access::Read,
            Self::WriteAll => Access::Write,
            Self::Scopes(scopes) => scopes
                .iter()
                .find(|(named, _)| named == scope)
                .map_or(Access::None, |(_, access)| *access),
        }
    }
}

/// The access to one scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Access {
    /// `read`.
    Read,
    /// `write`, which reads too.
    Write,
    /// `none`.
    None,
}

impl Access {
    /// The access as a workflow writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::None => "none",
        }
    }

    fn named(text: &str) -> Option<Self> {
        [Self::Read, Self::Write, Self::None]
            .into_iter()
            .find(|access| access.name() == text)
    }
}

/// A job of a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    id: String,
    line: usize,
    name: Option<String>,
    condition: Option<String>,
    needs: Vec<String>,
    permissions: Option<Permissions>,
    uses: Option<Used>,
    steps: Vec<Step>,
}

impl Job {
    /// Its id, the key it is written under.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The line its id is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Its `name`, as written.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its `if`, as written: an expression, kept as text.
    #[must_use]
    pub fn condition(&self) -> Option<&str> {
        self.condition.as_deref()
    }

    /// The ids of the jobs its `needs` names.
    #[must_use]
    pub fn needs(&self) -> &[String] {
        &self.needs
    }

    /// Its own `permissions`, which take the place of the workflow's.
    #[must_use]
    pub const fn permissions(&self) -> Option<&Permissions> {
        self.permissions.as_ref()
    }

    /// The reusable workflow it calls, where it calls one.
    #[must_use]
    pub const fn uses(&self) -> Option<&Used> {
        self.uses.as_ref()
    }

    /// Its steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

/// A step of a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    line: usize,
    id: Option<String>,
    name: Option<String>,
    condition: Option<String>,
    uses: Option<Used>,
    run: Option<String>,
}

impl Step {
    /// The line it starts on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Its `id`.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Its `name`, as written.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its `if`, as written: an expression, kept as text.
    #[must_use]
    pub fn condition(&self) -> Option<&str> {
        self.condition.as_deref()
    }

    /// The action it runs, where it runs one.
    #[must_use]
    pub const fn uses(&self) -> Option<&Used> {
        self.uses.as_ref()
    }

    /// The commands it runs, where it runs some, as written.
    #[must_use]
    pub fn run(&self) -> Option<&str> {
        self.run.as_deref()
    }
}

/// A `uses:` of a workflow: its text, the line it is on, and what it
/// names, or why it names nothing a runner runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    text: String,
    line: usize,
    read: Result<Uses, UsesError>,
}

impl Used {
    /// The text, as written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The line it is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// What it names.
    ///
    /// # Errors
    ///
    /// Why it names nothing a runner runs, as [`Uses::read`] refuses it.
    pub const fn uses(&self) -> Result<&Uses, &UsesError> {
        self.read.as_ref()
    }

    /// Whether what it names cannot change, as [`Uses::pinned`] says;
    /// not where it names nothing.
    #[must_use]
    pub fn pinned(&self) -> bool {
        self.read.as_ref().is_ok_and(Uses::pinned)
    }
}

/// An action's metadata file, `action.yml`: its name, what it runs on, and
/// for a composite action, its steps.
///
/// A composite action runs its steps as a job does, so every `uses:` of
/// one is as much the repository's as a workflow's, and a pin check reads
/// both.
///
/// ```
/// use lunarlight_ci::workflow::{ActionFile, Options};
///
/// let text = "name: setup\nruns:\n  using: composite\n  steps:\n    - uses: actions/cache@v4\n";
/// let action = ActionFile::read(text, &Options::new())?;
/// assert_eq!(action.using(), Some("composite"));
/// let used = action.uses().next().expect("one step uses an action");
/// assert_eq!((used.text(), used.line(), used.pinned()), ("actions/cache@v4", 5, false));
/// # Ok::<(), lunarlight_ci::workflow::WorkflowError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionFile {
    name: Option<String>,
    using: Option<String>,
    steps: Vec<Step>,
}

impl ActionFile {
    /// The action `text` holds, read within `options`, as
    /// [`Workflow::read`] reads a workflow: a key it has no use for is
    /// passed over, and one it reads is held to the shape a runner takes.
    ///
    /// # Errors
    ///
    /// As [`Workflow::read`] refuses a workflow, and [`WorkflowKind::Shape`]
    /// where the file has no `runs` mapping, which every action has.
    pub fn read(text: &str, options: &Options) -> Result<Self, WorkflowError> {
        let document = document(text, options)?;
        let reading = Reading::of(text);
        let root = document.root();
        let top = reading.mapping(root)?;
        let runs = top.get("runs").ok_or_else(|| reading.shape(root))?;
        let runs = reading.mapping(runs)?;
        Ok(Self {
            name: reading.text(top.get("name"))?,
            using: reading.text(runs.get("using"))?,
            steps: reading.steps(runs.get("steps"))?,
        })
    }

    /// Its `name`, as written.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// What it runs on, as its `runs.using` says: `composite`, `docker`, or
    /// a version of Node such as `node20`.
    #[must_use]
    pub fn using(&self) -> Option<&str> {
        self.using.as_deref()
    }

    /// Its steps, in order: a composite action's.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Every `uses:` of its steps, in the order they are written.
    pub fn uses(&self) -> impl Iterator<Item = &Used> {
        self.steps.iter().filter_map(|step| step.uses.as_ref())
    }
}

/// The document `text` holds, read by `yaml` within `options`, with a plain
/// `<<` read as the key it is written as: the runner's reader has no merge
/// keys, so `<<` among a mapping of loose keys, such as `env`, is one of
/// them, and a workflow it runs is read here.
fn document(text: &str, options: &Options) -> Result<lunarlight_yaml::Document, WorkflowError> {
    let options = options.merge_keys(MergeKeys::Plain);
    lunarlight_yaml::read(text, &options).map_err(|error| WorkflowError {
        kind: WorkflowKind::Yaml(error.reason()),
        line: error.line(),
    })
}

/// The document, read into the workflow's parts, each refusal at its line.
struct Reading<'t> {
    lines: Lines<'t>,
}

impl Reading<'_> {
    fn of(text: &str) -> Reading<'_> {
        Reading {
            lines: Lines::with_ends(text, Ends::All),
        }
    }

    fn line(&self, node: Node<'_>) -> usize {
        self.lines.line_of(node.at())
    }

    fn shape(&self, node: Node<'_>) -> WorkflowError {
        WorkflowError {
            kind: WorkflowKind::Shape,
            line: self.line(node),
        }
    }

    fn mapping<'d>(&self, node: Node<'d>) -> Result<Mapping<'d>, WorkflowError> {
        match node.value() {
            Value::Mapping(mapping) => Ok(mapping),
            _ => Err(self.shape(node)),
        }
    }

    /// A scalar a runner reads as text: text as it is, a boolean and an
    /// integer as the core schema writes them. Anything else is refused.
    fn scalar(&self, node: Node<'_>) -> Result<String, WorkflowError> {
        match node.value() {
            Value::String(text) => Ok(text.to_owned()),
            Value::Bool(value) => Ok(value.to_string()),
            Value::Integer(value) => Ok(value.to_string()),
            _ => Err(self.shape(node)),
        }
    }

    fn text(&self, node: Option<Node<'_>>) -> Result<Option<String>, WorkflowError> {
        node.map(|node| self.scalar(node)).transpose()
    }

    /// A scalar, or a sequence of them: what `needs` and a filter take.
    fn texts(&self, node: Node<'_>) -> Result<Vec<String>, WorkflowError> {
        match node.value() {
            Value::Sequence(items) => items.items().map(|item| self.scalar(item)).collect(),
            _ => Ok(vec![self.scalar(node)?]),
        }
    }

    /// `on`: an event, a list of them, or a mapping of each to its filters.
    fn triggers(&self, on: Node<'_>) -> Result<Vec<Trigger>, WorkflowError> {
        let Value::Mapping(events) = on.value() else {
            return Ok(self
                .texts(on)?
                .into_iter()
                .map(|event| Trigger {
                    event,
                    filters: Vec::new(),
                })
                .collect());
        };
        events
            .members()
            .map(|(event, filters)| {
                Ok(Trigger {
                    event: event.name().to_owned(),
                    filters: self.filters(filters)?,
                })
            })
            .collect()
    }

    /// An event's filters: nothing, or a mapping of each to its values. A
    /// schedule is a list of mappings, each with its `cron`.
    fn filters(&self, node: Node<'_>) -> Result<Vec<(String, Vec<String>)>, WorkflowError> {
        match node.value() {
            Value::Null => Ok(Vec::new()),
            Value::Sequence(entries) => {
                let crons = entries
                    .items()
                    .map(|entry| {
                        let cron = self.mapping(entry)?.get("cron");
                        cron.map_or_else(|| Err(self.shape(entry)), |cron| self.scalar(cron))
                    })
                    .collect::<Result<_, _>>()?;
                Ok(vec![("cron".to_owned(), crons)])
            }
            Value::Mapping(filters) => filters
                .members()
                .filter(|(_, values)| !matches!(values.value(), Value::Mapping(_)))
                .map(|(key, values)| Ok((key.name().to_owned(), self.texts(values)?)))
                .collect(),
            _ => Err(self.shape(node)),
        }
    }

    fn permissions(&self, node: Option<Node<'_>>) -> Result<Option<Permissions>, WorkflowError> {
        let Some(node) = node else {
            return Ok(None);
        };
        let permissions = match node.value() {
            Value::String("read-all") => Permissions::ReadAll,
            Value::String("write-all") => Permissions::WriteAll,
            Value::Mapping(scopes) => Permissions::Scopes(
                scopes
                    .members()
                    .map(|(scope, access)| {
                        let named = match access.value() {
                            Value::String(text) => Access::named(text),
                            _ => None,
                        };
                        named
                            .map(|named| (scope.name().to_owned(), named))
                            .ok_or_else(|| self.shape(access))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            _ => return Err(self.shape(node)),
        };
        Ok(Some(permissions))
    }

    fn used(&self, node: Option<Node<'_>>) -> Result<Option<Used>, WorkflowError> {
        let Some(node) = node else {
            return Ok(None);
        };
        let Value::String(text) = node.value() else {
            return Err(self.shape(node));
        };
        Ok(Some(Used {
            text: text.to_owned(),
            line: self.line(node),
            read: Uses::read(text),
        }))
    }

    fn job(&self, id: &str, at: usize, node: Node<'_>) -> Result<Job, WorkflowError> {
        let job = self.mapping(node)?;
        let steps = self.steps(job.get("steps"))?;
        Ok(Job {
            id: id.to_owned(),
            line: self.lines.line_of(at),
            name: self.text(job.get("name"))?,
            condition: self.text(job.get("if"))?,
            needs: job
                .get("needs")
                .map_or(Ok(Vec::new()), |needs| self.texts(needs))?,
            permissions: self.permissions(job.get("permissions"))?,
            uses: self.used(job.get("uses"))?,
            steps,
        })
    }

    /// `steps`: nothing, or a list of steps.
    fn steps(&self, node: Option<Node<'_>>) -> Result<Vec<Step>, WorkflowError> {
        let Some(node) = node else {
            return Ok(Vec::new());
        };
        let Value::Sequence(steps) = node.value() else {
            return Err(self.shape(node));
        };
        steps.items().map(|step| self.step(step)).collect()
    }

    fn step(&self, node: Node<'_>) -> Result<Step, WorkflowError> {
        let step = self.mapping(node)?;
        Ok(Step {
            line: self.line(node),
            id: self.text(step.get("id"))?,
            name: self.text(step.get("name"))?,
            condition: self.text(step.get("if"))?,
            uses: self.used(step.get("uses"))?,
            run: self.text(step.get("run"))?,
        })
    }
}

/// Why a workflow was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorkflowKind {
    /// `yaml` refused the text, as its kind says.
    Yaml(lunarlight_yaml::Kind),
    /// The workflow, a job or a step is not a mapping, or a value it reads
    /// is not in the shape a runner takes: `steps` that are no list,
    /// a `uses` that is no text, a permission that is not `read`, `write`
    /// or `none`.
    Shape,
}

impl WorkflowKind {
    /// The kind's name, in `snake_case`: `yaml`'s own name for what it
    /// refused, or `shape`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Yaml(kind) => kind.name(),
            Self::Shape => "shape",
        }
    }
}

/// Why a workflow was not read, and the line it is on. It quotes nothing
/// of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkflowError {
    kind: WorkflowKind,
    line: usize,
}

impl WorkflowError {
    /// Why.
    #[must_use]
    pub const fn reason(&self) -> WorkflowKind {
        self.kind
    }

    /// Why, in `snake_case`, as [`WorkflowKind::name`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The line it is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }
}

/// `line 3: …`.
impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match self.kind {
            WorkflowKind::Yaml(kind) => write!(f, "{kind}"),
            WorkflowKind::Shape => {
                f.write_str("a value is not in the shape a runner reads a workflow in")
            }
        }
    }
}

impl std::error::Error for WorkflowError {}

#[cfg(test)]
mod tests;
