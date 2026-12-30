//! What a commit's checks came to, and what a branch requires of them.

use std::collections::BTreeSet;

use lunarlight_http::{Flow, Request, Response, Step, status};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::answer::{Counted, Object, checked, json};
use crate::api::Forge;
use crate::error::Error;
use crate::list::{List, Listed};
use crate::repository::{Repository, numbered, segment};

#[cfg(feature = "ci")]
mod rechecking;

#[cfg(feature = "ci")]
pub use rechecking::{CheckValidators, Rechecked, Rechecking};

/// Where a check stands, as every forge's states are read into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CheckState {
    /// Not done yet: queued, running, or waiting for a person.
    Pending,
    /// Done, and it does not stand in the way: passed, skipped or neutral.
    Passed,
    /// Done, and it failed, errored, was cancelled or timed out.
    Failed,
}

impl CheckState {
    /// Every state, in this order.
    pub const ALL: [Self; 3] = [Self::Pending, Self::Passed, Self::Failed];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

/// Which of a forge's two kinds of check one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CheckKind {
    /// A GitHub check run, which an app reports.
    Run,
    /// A commit status, by its context on GitHub and Forgejo, or a GitLab
    /// pipeline's job or an external status by its name.
    Status,
}

impl CheckKind {
    /// Every kind, in this order.
    pub const ALL: [Self; 2] = [Self::Run, Self::Status];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Status => "status",
        }
    }
}

/// One check of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    id: Option<u64>,
    name: String,
    kind: CheckKind,
    state: CheckState,
    said: String,
    url: Option<String>,
    description: Option<String>,
    allowed_to_fail: bool,
}

impl Check {
    /// Its id on the forge, where it names one: a check run's, a status's,
    /// a GitLab job's, which a caller tells one of a commit's checks from
    /// another of the same name by, such as a pipeline's own from those of
    /// another pipeline on the commit.
    #[must_use]
    pub const fn id(&self) -> Option<u64> {
        self.id
    }

    /// Its name: a check run's, a status's context, a GitLab job's name. A
    /// branch requires a check by this name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Which kind of check it is.
    #[must_use]
    pub const fn kind(&self) -> CheckKind {
        self.kind
    }

    /// Where it stands.
    #[must_use]
    pub const fn state(&self) -> CheckState {
        self.state
    }

    /// The forge's own word for where it stands, which [`Check::state`]
    /// reads: a check run's conclusion, or its status before it has one; a
    /// status's state.
    #[must_use]
    pub fn said(&self) -> &str {
        &self.said
    }

    /// Where its details are, where the forge names a page.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// What it says of itself, where it says anything: a status's
    /// description, a check run's title.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Whether it may fail without standing in the way, as a GitLab job
    /// that allows failure may; no other forge has such a check.
    #[must_use]
    pub const fn allowed_to_fail(&self) -> bool {
        self.allowed_to_fail
    }
}

/// The conclusions of a GitHub check run that do not stand in the way.
const PASSING_RUN: [&str; 3] = ["success", "neutral", "skipped"];

/// A check run, as GitHub describes one.
#[derive(Deserialize)]
pub(crate) struct HubRun {
    id: Option<Counted>,
    name: String,
    status: String,
    conclusion: Option<String>,
    html_url: Option<String>,
    output: Option<HubOutput>,
}

#[derive(Deserialize)]
struct HubOutput {
    title: Option<String>,
}

/// A page of GitHub's check runs of a commit.
#[derive(Deserialize)]
struct HubRuns {
    check_runs: Vec<HubRun>,
}

/// A commit status, as GitHub describes one, and Forgejo but for the name
/// of its state.
#[derive(Deserialize)]
pub(crate) struct HubStatus {
    id: Option<Counted>,
    context: String,
    #[serde(alias = "status")]
    state: String,
    description: Option<String>,
    target_url: Option<String>,
}

/// A page of a commit's combined status, on GitHub and Forgejo.
#[derive(Deserialize)]
struct HubCombined {
    statuses: Option<Vec<HubStatus>>,
}

/// A commit status, as GitLab describes one: a pipeline's job, or a status
/// set from outside.
#[derive(Deserialize)]
struct LabStatus {
    id: Option<Counted>,
    name: String,
    status: String,
    #[serde(default)]
    allow_failure: bool,
    description: Option<String>,
    target_url: Option<String>,
}

impl HubRun {
    /// The check it describes.
    pub(crate) fn read(self) -> Check {
        Check {
            id: self.id.map(|id| id.0),
            name: self.name,
            kind: CheckKind::Run,
            state: run_state(&self.status, self.conclusion.as_deref()),
            said: self.conclusion.unwrap_or(self.status),
            url: self.html_url,
            description: self.output.and_then(|output| output.title),
            allowed_to_fail: false,
        }
    }
}

impl HubStatus {
    /// The check it describes, as `forge` wrote it.
    pub(crate) fn read(self, forge: Forge) -> Check {
        let about = (self.description, self.target_url);
        status(forge, (self.id, self.context), self.state, false, about)
    }
}

/// The state of a check run that is `status`, and `conclusion` where it is
/// done.
pub(crate) fn run_state(status: &str, conclusion: Option<&str>) -> CheckState {
    match (status, conclusion) {
        ("completed", Some(conclusion)) if PASSING_RUN.contains(&conclusion) => CheckState::Passed,
        ("completed", _) => CheckState::Failed,
        _ => CheckState::Pending,
    }
}

/// The state of a status that `forge` says is `said`, which may fail where
/// `allowed`.
pub(crate) fn status_state(forge: Forge, said: &str, allowed: bool) -> CheckState {
    match (forge, said) {
        (Forge::GitLab, "success" | "skipped") | (_, "success") | (Forge::Forgejo, "warning") => {
            CheckState::Passed
        }
        // A manual job that may fail is one a pipeline passes without.
        (Forge::GitLab, "manual") if allowed => CheckState::Passed,
        (Forge::GitLab, "failed" | "canceled") | (_, "failure" | "error") => CheckState::Failed,
        _ => CheckState::Pending,
    }
}

/// Where a GitLab pipeline or job that says `said`, which may fail where
/// `allowed`, or a Forgejo run, job or task that says it, stands: Forgejo
/// names a run's states as no status of its commits is named.
#[cfg(any(feature = "ci", feature = "events"))]
pub(crate) fn ran_state(forge: Forge, said: &str, allowed: bool) -> CheckState {
    match (forge, said) {
        (Forge::Forgejo, "success" | "skipped") => CheckState::Passed,
        (Forge::Forgejo, "failure" | "cancelled") => CheckState::Failed,
        (Forge::Forgejo, _) => CheckState::Pending,
        _ => status_state(forge, said, allowed),
    }
}

/// A page of GitHub's check runs.
fn runs(_forge: Forge, body: &[u8]) -> Result<(Vec<Check>, usize), Error> {
    let page: HubRuns = json(body)?;
    let listed = page.check_runs.len();
    let checks = page.check_runs.into_iter().map(HubRun::read).collect();
    Ok((checks, listed))
}

/// A status `forge` names `name`, numbered `id`, which says `said` and may
/// fail where `allowed_to_fail`.
fn status(
    forge: Forge,
    (id, name): (Option<Counted>, String),
    said: String,
    allowed_to_fail: bool,
    (description, url): (Option<String>, Option<String>),
) -> Check {
    Check {
        id: id.map(|id| id.0),
        name,
        kind: CheckKind::Status,
        state: status_state(forge, &said, allowed_to_fail),
        said,
        url,
        description,
        allowed_to_fail,
    }
}

/// A page of a commit's statuses, as `forge` lists them.
fn statuses(forge: Forge, body: &[u8]) -> Result<(Vec<Check>, usize), Error> {
    let checks: Vec<Check> = match forge {
        Forge::GitLab => json::<Vec<LabStatus>>(body)?
            .into_iter()
            .map(|job| {
                let about = (job.description, job.target_url);
                let named = (job.id, job.name);
                status(forge, named, job.status, job.allow_failure, about)
            })
            .collect(),
        Forge::GitHub | Forge::Forgejo => json::<HubCombined>(body)?
            .statuses
            .unwrap_or_default()
            .into_iter()
            .map(|set| set.read(forge))
            .collect(),
    };
    let listed = checks.len();
    Ok((checks, listed))
}

/// The flow that reads every check of a commit: on GitHub its check runs and
/// then its statuses, each a listing of its own; elsewhere its statuses.
/// It finds nothing where the forge has no such repository or commit, or
/// shows none to the token.
#[derive(Debug)]
pub struct Checking {
    #[cfg(feature = "ci")]
    lists: Lists,
    runs: Option<List<Check>>,
    statuses: List<Check>,
    on_runs: bool,
    found: Vec<Check>,
    whole: bool,
}

/// Where a commit's checks are listed: GitHub's check runs, where they are
/// asked, and the statuses, each by the tail of its path, so that a
/// relisting makes each listing again as often as it asks it.
#[derive(Debug, Clone)]
struct Lists {
    repository: Repository,
    runs: Option<String>,
    statuses: String,
}

impl Lists {
    /// The listing of the check runs, where they are asked.
    fn runs(&self) -> Option<List<Check>> {
        let tail = self.runs.as_ref()?;
        Some(List::new(&self.repository, tail, runs))
    }

    /// The listing of the statuses.
    fn statuses(&self) -> List<Check> {
        List::new(&self.repository, &self.statuses, statuses)
    }

    /// The flow that reads the checks these list.
    fn checking(self) -> Checking {
        Checking {
            runs: self.runs(),
            statuses: self.statuses(),
            #[cfg(feature = "ci")]
            lists: self,
            on_runs: false,
            found: Vec::new(),
            whole: true,
        }
    }
}

impl Flow for Checking {
    type Output = Option<Listed<Check>>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.found.clear();
        self.whole = true;
        self.on_runs = self.runs.is_some();
        match &mut self.runs {
            Some(runs) => runs.start(),
            None => self.statuses.start(),
        }
    }

    /// # Errors
    ///
    /// As each listing is refused: where the forge refuses a page, answers
    /// one that is too long or not a listing, or names a next page that
    /// cannot be read or is outside its API.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let list = match (&mut self.runs, self.on_runs) {
            (Some(runs), true) => runs,
            _ => &mut self.statuses,
        };
        let listed = match list.answer(response)? {
            Step::Send(request) => return Ok(Step::Send(request)),
            Step::Done(listed) => listed,
        };
        let first = self.on_runs || self.runs.is_none();
        match listed {
            // The first listing says whether there is such a commit; the
            // statuses after GitHub's check runs answering that there are
            // none of it list nothing.
            None if first => return Ok(Step::Done(None)),
            None => {}
            Some(listed) => {
                self.whole = self.whole && listed.whole();
                self.found.extend(listed.into_items());
            }
        }
        if self.on_runs {
            self.on_runs = false;
            return Ok(Step::Send(self.statuses.start()));
        }
        let found = std::mem::take(&mut self.found);
        Ok(Step::Done(Some(Listed::new(found, self.whole))))
    }
}

/// How a pull request's commits are brought into its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MergeMethod {
    /// A merge commit.
    Merge,
    /// One commit of all its changes.
    Squash,
    /// Each of its commits, made again on the base.
    Rebase,
    /// The base moved on to its head, where the head holds the base: on
    /// Forgejo alone, whose call names it.
    FastForward,
}

impl MergeMethod {
    /// Every method, in this order.
    pub const ALL: [Self; 4] = [Self::Merge, Self::Squash, Self::Rebase, Self::FastForward];

    /// Its name, as each language writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Squash => "squash",
            Self::Rebase => "rebase",
            Self::FastForward => "fast_forward",
        }
    }
}

/// What a branch requires before a pull request into it is merged, and
/// what it is when read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Required {
    checks: Vec<String>,
    pipeline: bool,
    head: Option<String>,
    protected: bool,
    merge_queue: bool,
    merge_queue_method: Option<MergeMethod>,
    /// How far its rules were read.
    rules: Extent,
}

/// How far the rules of a branch were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Extent {
    /// To their end.
    #[default]
    Whole,
    /// No further than the limits, before their end.
    Cut,
}

impl Required {
    /// Whether it is everything the branch requires: not where GitHub lists
    /// more rules of the branch than the
    /// [`Limits`](crate::Limits) read. A check that must pass may then be
    /// one that is not named, and a merge queue one that is not said, so a
    /// caller that merges by what is required merges nothing by this.
    #[must_use]
    pub const fn whole(&self) -> bool {
        matches!(self.rules, Extent::Whole)
    }

    /// The names of the checks that must pass, each once, in the order the
    /// forge first names them: on GitHub those its branch protection and
    /// its rulesets require, together; on Forgejo those its branch
    /// protection names, which may be patterns a name is matched against.
    /// GitLab requires no check by its name.
    #[must_use]
    pub fn checks(&self) -> &[String] {
        &self.checks
    }

    /// Whether every pipeline must succeed, as a GitLab project may require
    /// of each merge request; no other forge has such a rule.
    #[must_use]
    pub const fn pipeline(&self) -> bool {
        self.pipeline
    }

    /// The commit the branch's head was at when it was read, where the
    /// forge names it, so that a caller that merges after it can tell the
    /// branch moved on.
    #[must_use]
    pub fn head(&self) -> Option<&str> {
        self.head.as_deref()
    }

    /// Whether the forge says the branch is protected, as it says with the
    /// branch.
    #[must_use]
    pub const fn protected(&self) -> bool {
        self.protected
    }

    /// Whether a pull request into the branch is merged through a queue:
    /// GitHub's where a ruleset's `merge_queue` rule applies to it,
    /// GitLab's where its project runs merge trains. Forgejo has no merge
    /// queue.
    #[must_use]
    pub const fn merge_queue(&self) -> bool {
        self.merge_queue
    }

    /// How GitHub's merge queue merges what it holds, where its rule says
    /// so in a way read here.
    #[must_use]
    pub const fn merge_queue_method(&self) -> Option<MergeMethod> {
        self.merge_queue_method
    }
}

/// A branch, as GitHub describes the protection it has and its head.
#[derive(Deserialize)]
struct HubProtected {
    protection: Option<HubProtection>,
    #[serde(default)]
    protected: bool,
    commit: Option<HubHead>,
}

/// A branch's head, as GitHub names it.
#[derive(Deserialize)]
struct HubHead {
    sha: String,
}

/// A branch's head, as GitLab and Forgejo name it.
#[derive(Deserialize)]
struct LabHead {
    id: String,
}

/// A branch, as GitLab describes it.
#[derive(Deserialize)]
struct LabBranch {
    #[serde(default)]
    protected: bool,
    commit: Option<LabHead>,
}

#[derive(Deserialize)]
struct HubProtection {
    required_status_checks: Option<HubRequired>,
}

#[derive(Deserialize)]
struct HubRequired {
    #[serde(default)]
    contexts: Vec<String>,
    #[serde(default)]
    checks: Vec<HubContext>,
}

#[derive(Deserialize)]
struct HubContext {
    context: String,
}

/// A rule GitHub applies to a branch, of any of its rulesets.
#[derive(Deserialize)]
struct HubRule {
    #[serde(rename = "type")]
    kind: String,
    parameters: Option<HubParameters>,
}

/// What a rule is set with: the checks a rule of required status checks
/// names and the method a rule of a merge queue merges by, where they are,
/// and anything for a rule of another type, whose parameters are not read.
/// A member written twice reads as neither, as a value would keep only the
/// last of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum HubParameters {
    Read(Object<HubRuleParameters>),
    Other(IgnoredAny),
}

/// What a GitHub rule of required status checks or of a merge queue is
/// set with.
#[derive(Deserialize)]
struct HubRuleParameters {
    required_status_checks: Option<Vec<HubContext>>,
    merge_method: Option<String>,
}

/// What one of GitHub's rules of a branch requires, of those read.
#[derive(Debug)]
enum Rule {
    /// The check of this name must pass.
    Check(String),
    /// Pull requests are merged through a queue, by this method where it
    /// says.
    Queue(Option<MergeMethod>),
}

/// A branch, as Forgejo describes the protection it has.
#[derive(Deserialize)]
struct ForgejoProtected {
    #[serde(default)]
    enable_status_check: bool,
    status_check_contexts: Option<Vec<String>>,
    #[serde(default)]
    protected: bool,
    commit: Option<LabHead>,
}

/// A GitLab project, as far as what it requires of a merge request.
#[derive(Deserialize)]
struct LabProject {
    #[serde(default)]
    only_allow_merge_if_pipeline_succeeds: bool,
    #[serde(default)]
    merge_trains_enabled: bool,
}

/// A page of the rules GitHub applies to a branch: what they require, and
/// how many rules it lists. A rule of required status checks that names
/// no parameters requires no check; one of a merge queue that names none
/// merges by a method it does not say.
fn rules(_forge: Forge, body: &[u8]) -> Result<(Vec<Rule>, usize), Error> {
    let rules: Vec<HubRule> = json(body)?;
    let listed = rules.len();
    let mut read = Vec::new();
    for rule in rules {
        let parameters = match rule.parameters {
            None => None,
            Some(HubParameters::Read(Object(parameters))) => Some(parameters),
            Some(HubParameters::Other(_)) if is_read(&rule.kind) => {
                return Err(Error::new(crate::Kind::Malformed));
            }
            Some(HubParameters::Other(_)) => continue,
        };
        match rule.kind.as_str() {
            "required_status_checks" => {
                let checks = match parameters {
                    None => Vec::new(),
                    Some(parameters) => parameters
                        .required_status_checks
                        .ok_or_else(|| Error::new(crate::Kind::Malformed))?,
                };
                read.extend(checks.into_iter().map(|check| Rule::Check(check.context)));
            }
            "merge_queue" => read.push(Rule::Queue(
                parameters
                    .and_then(|parameters| parameters.merge_method)
                    .and_then(|method| queued_by(&method)),
            )),
            _ => {}
        }
    }
    Ok((read, listed))
}

/// Whether the parameters of a rule of type `kind` are read.
fn is_read(kind: &str) -> bool {
    matches!(kind, "required_status_checks" | "merge_queue")
}

/// The method GitHub's merge queue names `said`, where it is one of those
/// it names.
fn queued_by(said: &str) -> Option<MergeMethod> {
    match said {
        "MERGE" => Some(MergeMethod::Merge),
        "SQUASH" => Some(MergeMethod::Squash),
        "REBASE" => Some(MergeMethod::Rebase),
        _ => None,
    }
}

/// Where the flow of what a branch requires stands.
#[derive(Debug)]
enum Asking {
    /// The branch is read.
    Branch,
    /// GitHub's rules of the branch are listed.
    Rules,
    /// GitLab's project is read.
    Project,
}

/// The flow that reads what a branch requires: nothing where the forge has
/// no such repository or branch, or shows none to the token.
///
/// GitHub's branch protection is read with the branch, and its rulesets'
/// rules after it, and the checks either requires are together what is
/// required. GitLab requires a pipeline to succeed, where its project says
/// so, of a merge request into any branch. Forgejo names the checks its
/// branch protection requires with the branch.
#[derive(Debug)]
pub struct Requiring {
    repository: Repository,
    branch: Request,
    rules: List<Rule>,
    stage: Asking,
    required: Required,
    /// The names in `required`, so that a name is looked up in time that
    /// does not grow with how many a forge lists.
    seen: BTreeSet<String>,
}

impl Requiring {
    /// `names` added to what is required, each that is not there yet, in
    /// the order the forge named them.
    fn add(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            if self.seen.insert(name.clone()) {
                self.required.checks.push(name);
            }
        }
    }

    /// What was found.
    fn done(&mut self) -> Step<Option<Required>> {
        Step::Done(Some(std::mem::take(&mut self.required)))
    }
}

impl Flow for Requiring {
    type Output = Option<Required>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.stage = Asking::Branch;
        self.required = Required::default();
        self.seen.clear();
        self.branch.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, or answers what is too long or not a
    /// branch, a project or a listing of rules.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let forge = self.repository.forge();
        match std::mem::replace(&mut self.stage, Asking::Branch) {
            Asking::Branch => {
                if response.status == status::NOT_FOUND {
                    return Ok(Step::Done(None));
                }
                let body = checked(forge, &response)?;
                match forge {
                    Forge::GitHub => {
                        let branch: HubProtected = json(body)?;
                        self.required.head = branch.commit.map(|commit| commit.sha);
                        self.required.protected = branch.protected;
                        if let Some(required) = branch
                            .protection
                            .and_then(|protection| protection.required_status_checks)
                        {
                            self.add(required.contexts);
                            self.add(required.checks.into_iter().map(|check| check.context));
                        }
                        self.stage = Asking::Rules;
                        Ok(Step::Send(self.rules.start()))
                    }
                    Forge::GitLab => {
                        let branch: LabBranch = json(body)?;
                        self.required.head = branch.commit.map(|commit| commit.id);
                        self.required.protected = branch.protected;
                        self.stage = Asking::Project;
                        Ok(Step::Send(self.repository.get("")))
                    }
                    Forge::Forgejo => {
                        let branch: ForgejoProtected = json(body)?;
                        self.required.head = branch.commit.map(|commit| commit.id);
                        self.required.protected = branch.protected;
                        if branch.enable_status_check {
                            self.add(branch.status_check_contexts.unwrap_or_default());
                        }
                        Ok(self.done())
                    }
                }
            }
            Asking::Rules => match self.rules.answer(response)? {
                Step::Send(request) => {
                    self.stage = Asking::Rules;
                    Ok(Step::Send(request))
                }
                Step::Done(listed) => {
                    if listed.as_ref().is_some_and(|rules| !rules.whole()) {
                        self.required.rules = Extent::Cut;
                    }
                    // A GitHub that keeps no rulesets has no such listing.
                    for rule in listed.map(Listed::into_items).unwrap_or_default() {
                        match rule {
                            Rule::Check(name) => self.add([name]),
                            Rule::Queue(method) => {
                                self.required.merge_queue = true;
                                self.required.merge_queue_method =
                                    self.required.merge_queue_method.or(method);
                            }
                        }
                    }
                    Ok(self.done())
                }
            },
            Asking::Project => {
                let project: LabProject = json(checked(forge, &response)?)?;
                self.required.pipeline = project.only_allow_merge_if_pipeline_succeeds;
                self.required.merge_queue = project.merge_trains_enabled;
                Ok(self.done())
            }
        }
    }
}

impl Repository {
    /// The flow that reads every check of the commit `sha`: its check runs
    /// and its statuses on GitHub, each in the order the forge lists them,
    /// its statuses elsewhere, the latest of each name on GitHub and
    /// Forgejo and of each job on GitLab. GitHub and Forgejo take a branch
    /// or a tag in place of a commit; GitLab takes a commit's sha alone.
    ///
    /// Each listing is read within the limits a listing is, and what was
    /// found is not whole where either stopped at them.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `sha` is empty, `.` or
    /// `..`, or longer than is read.
    pub fn checks(&self, sha: &str) -> Result<Checking, Error> {
        let sha = segment(sha)?;
        let size = self.api().read_within().page_on(self.forge());
        let (runs, statuses) = match self.forge() {
            Forge::GitHub => (
                Some(self.runs_of(&sha)),
                format!("/commits/{sha}/status?per_page={size}"),
            ),
            Forge::GitLab => (
                None,
                format!("/repository/commits/{sha}/statuses?per_page={size}"),
            ),
            Forge::Forgejo => (None, format!("/commits/{sha}/status?limit={size}")),
        };
        Ok(Lists {
            repository: self.clone(),
            runs,
            statuses,
        }
        .checking())
    }

    /// The flow that lists GitHub's check runs of the commit `sha`, or of a
    /// branch or a tag, the most recent ones, in the order GitHub lists
    /// them, without the statuses [`checks`](Self::checks) asks for after
    /// them: for a caller that reads what GitHub Actions and other apps
    /// report alone, at one request less. What only a status says is not
    /// among them, so they do not say that a commit passed.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`](crate::Kind::Unsupported) on GitLab and Forgejo,
    /// which have statuses alone; and
    /// [`Kind::BadName`](crate::Kind::BadName) where `sha` is empty, `.` or
    /// `..`, or longer than is read.
    pub fn check_runs(&self, sha: &str) -> Result<List<Check>, Error> {
        if self.forge() != Forge::GitHub {
            return Err(Error::new(crate::Kind::Unsupported));
        }
        let tail = self.runs_of(&segment(sha)?);
        Ok(List::new(self, &tail, runs))
    }

    /// Where GitHub lists the check runs of the commit `sha`, escaped, below
    /// the repository.
    fn runs_of(&self, sha: &str) -> String {
        let size = self.api().read_within().page_on(Forge::GitHub);
        format!("/commits/{sha}/check-runs?per_page={size}")
    }

    /// The flow that reads the checks of the commit `sha` that the GitLab
    /// pipeline `pipeline` ran: its jobs and the statuses set on it from
    /// outside, the latest of each job, as [`checks`](Self::checks) reads
    /// them of every pipeline on the commit. A caller tells a pipeline's own
    /// checks from those of the commit's other pipelines so, as a merge
    /// request's pipeline and a branch's both run on its head.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`](crate::Kind::Unsupported) on GitHub and
    /// Forgejo, which run no pipelines; and
    /// [`Kind::BadName`](crate::Kind::BadName) where `sha` is empty, `.` or
    /// `..`, or longer than is read, or `pipeline` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn pipeline_checks(&self, sha: &str, pipeline: u64) -> Result<Checking, Error> {
        if self.forge() != Forge::GitLab {
            return Err(Error::new(crate::Kind::Unsupported));
        }
        let sha = segment(sha)?;
        let pipeline = numbered(pipeline)?;
        let size = self.api().read_within().page_on(self.forge());
        Ok(Lists {
            repository: self.clone(),
            runs: None,
            statuses: format!(
                "/repository/commits/{sha}/statuses?pipeline_id={pipeline}&per_page={size}"
            ),
        }
        .checking())
    }

    /// The flow that reads what the branch `name` requires of a pull
    /// request into it before it is merged.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `name` is empty, `.`
    /// or `..`, or longer than is read.
    pub fn required_checks(&self, name: &str) -> Result<Requiring, Error> {
        let named = segment(name)?;
        let size = self.api().read_within().page_on(self.forge());
        let branch = match self.forge() {
            Forge::GitLab => format!("/repository/branches/{named}"),
            Forge::GitHub | Forge::Forgejo => format!("/branches/{named}"),
        };
        Ok(Requiring {
            repository: self.clone(),
            branch: self.get(&branch),
            rules: List::new(
                self,
                &format!("/rules/branches/{named}?per_page={size}"),
                rules,
            ),
            stage: Asking::Branch,
            required: Required::default(),
            seen: BTreeSet::new(),
        })
    }
}

#[cfg(test)]
mod tests;
