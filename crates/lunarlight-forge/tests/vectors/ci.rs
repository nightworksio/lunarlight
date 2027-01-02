//! The calls of CI, commits and compares past those `call.rs` and
//! `rest.rs` name: runs, pipelines and tasks, their jobs, check suites and
//! statuses, a GitLab pipeline's own checks, whether a commit is
//! verified, two references compared and the files a pull request
//! changes.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names. Every listing here finds its items written whole
//! among the `found` of `pages/…`, and those a poll reads back, runs,
//! tasks, check suites and statuses, among the `found` of `poll/…`.
//!
//! - `runs` `{ "status", "scope", "event", "branch", "head_sha",
//!   "last_changed_first" }`, each of which may be left out, the last `true`
//!   where GitLab is asked for them by when each last changed; `tasks` `{}`; `run`: a run's id. A run is written `{
//!   "id", "number", "attempt", "workflow", "title", "event", "reference",
//!   "sha", "state", "said", "actor", "url", "created", "updated",
//!   "stopped" }`, `actor` an account.
//! - `jobs` `{ "run", "failed", "retried" }`, `run` a run's id and each
//!   flag `true` where it is asked, which may be left out; `job`: a job's
//!   id. A job is written `{ "id", "name", "state", "said", "run", "sha",
//!   "attempt", "allowed_to_fail", "retried", "url" }`.
//! - `check_suites`: a reference. A check suite is written `{ "id", "app",
//!   "app_name", "reference", "sha", "state", "said", "created", "updated"
//!   }`.
//! - `statuses`: a reference. A status is written `{ "id", "context",
//!   "state", "said", "description", "url", "sha", "creator",
//!   "allowed_to_fail", "created", "updated" }`, `creator` an account.
//! - `check_runs`: a reference, GitHub's check runs of it alone, each
//!   written as `pipeline_checks` writes one.
//! - `pipeline_checks` `{ "sha", "pipeline" }`, a GitLab pipeline's id;
//!   each check is written as `checks` writes one, with its `id` beside.
//! - `checks_relisted` `{ "sha", "runs", "statuses" }`: a commit's checks,
//!   as `checks` asks them, asked again by the validators of each page of
//!   GitHub's check runs and of the statuses, each `{ "etag",
//!   "last_modified" }` as `relisted` writes them, and `"ended": true` as
//!   it takes it. What it finds is
//!   written `"unchanged"`, or `{ "found", "whole", "runs", "statuses" }`,
//!   each check written as `pipeline_checks` writes one and the validators
//!   of each page read as they are given.
//! - `verified`: a commit's sha, read as `commit` reads it; what it finds
//!   is written `{ "sha", "verified" }`, `verified` `null` where the forge
//!   says nothing of the commit's signature.
//! - `compare` `{ "base", "head" }`, two references; what it finds is
//!   written `{ "ahead", "behind", "status" }`, `behind` and `status`
//!   `null` where the forge counts no commits behind.
//! - `changed_files`: a pull request's number. A file is written `{
//!   "path", "previous", "status", "said" }`.
//! - `required`: a branch, read as `required_checks` reads it; what it
//!   finds is written `{ "checks", "pipeline", "head", "protected",
//!   "merge_queue", "merge_queue_method", "whole" }`.
//! - `set_status` `{ "sha", "state", "context", "description",
//!   "target_url" }`, `state` a status state's name and each after it
//!   left out where the status does not say it; what it finds is written
//!   as `statuses` writes a status.
//! - `create_check_run` `{ "name", "head_sha", "status", "conclusion",
//!   "output", "details_url", "external_id" }`: `status` is `queued` or
//!   `in_progress`, or `conclusion` a conclusion's name, for a run that
//!   is done, and `output` `{ "title", "summary", "text" }`, each but the
//!   first two left out where the run does not say it. A check run is
//!   written `{ "id", "name", "head_sha", "state", "said", "url",
//!   "details_url", "external_id" }`.
//! - `update_check_run`: as `create_check_run`, with the run's `id` in
//!   place of `head_sha`, `name` left out where it is left as it is, and
//!   `annotations`, each `{ "path", "line", "through", "columns", "level",
//!   "message", "title", "raw_details" }`: `through` the last line,
//!   `columns` `[start, end]` and `level` a level's name, each but `path`,
//!   `line`, `level` and `message` left out where it is not said. What it
//!   finds is written `{ "run" }`, the check run, or `{ "failed": {
//!   "error", "status", "said", "sent" } }` beside the requests it had
//!   asked for by then: the kind, the status the forge answered, what it
//!   said, and how many annotations were sent before it.

use lunarlight_forge::{
    Annotating, Annotation, AnnotationLevel, ChangedFile, Check, CheckOutput, CheckRun,
    CheckRunEdit, CheckSuite, CheckValidators, Commit, CommitStatus, Conclusion, Error, Flow, Job,
    JobQuery, MergeMethod, NewCheckRun, NewStatus, Progress, Rechecked, Repository, Required, Run,
    RunQuery, StatusState, Step, Validators,
};
use lunarlight_http::{Request, Response};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Driven, Made, got, listed, made, polled};
use crate::item::{account, check, time};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Runs {
    status: Option<String>,
    scope: Option<String>,
    event: Option<String>,
    branch: Option<String>,
    head_sha: Option<String>,
    #[serde(default)]
    last_changed_first: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Jobs {
    run: u64,
    #[serde(default)]
    failed: bool,
    #[serde(default)]
    retried: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pipelined {
    sha: String,
    pipeline: u64,
}

/// The validators of a page, as a case writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    etag: Option<String>,
    last_modified: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rechecks {
    sha: String,
    runs: Vec<Given>,
    statuses: Vec<Given>,
    #[serde(default)]
    ended: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparing {
    base: String,
    head: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    sha: String,
    state: String,
    context: Option<String>,
    description: Option<String>,
    target_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shown {
    title: String,
    summary: String,
    text: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Noted {
    path: String,
    line: u32,
    through: Option<u32>,
    columns: Option<(u32, u32)>,
    level: String,
    message: String,
    title: Option<String>,
    raw_details: Option<String>,
}

/// A check run made or changed: `head_sha` where it is made, `id` where
/// it is changed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reported {
    id: Option<u64>,
    name: Option<String>,
    head_sha: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    output: Option<Shown>,
    details_url: Option<String>,
    external_id: Option<String>,
    #[serde(default)]
    annotations: Vec<Noted>,
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of this family's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    Some(match name {
        "runs" => runs(repository, &read(value)),
        "tasks" => {
            let Nothing {} = read(value);
            repository.tasks().map(|list| polled(list, run))
        }
        "run" => repository.run(read(value)).map(|flow| got(flow, run)),
        "jobs" => jobs(repository, &read(value)),
        "job" => repository.job(read(value)).map(|flow| got(flow, job)),
        "check_suites" => {
            let reference: String = read(value);
            repository
                .check_suites(&reference)
                .map(|list| polled(list, suite))
        }
        "statuses" => {
            let reference: String = read(value);
            repository
                .statuses(&reference)
                .map(|list| polled(list, status))
        }
        "check_runs" => {
            let reference: String = read(value);
            repository
                .check_runs(&reference)
                .map(|list| listed(list, identified))
        }
        "pipeline_checks" => {
            let asked: Pipelined = read(value);
            repository
                .pipeline_checks(&asked.sha, asked.pipeline)
                .map(|flow| listed(flow, identified))
        }
        "checks_relisted" => rechecked(repository, &read(value)),
        "verified" => {
            let sha: String = read(value);
            repository.commit(&sha).map(|flow| got(flow, verified))
        }
        "compare" => {
            let asked: Comparing = read(value);
            repository
                .compare(&asked.base, &asked.head)
                .map(|flow| got(flow, |compared| json!(compared)))
        }
        "changed_files" => repository
            .changed_files(read(value))
            .map(|list| listed(list, changed)),
        "required" => {
            let branch: String = read(value);
            repository
                .required_checks(&branch)
                .map(|flow| got(flow, required))
        }
        "set_status" => set_status(repository, &read(value)),
        "create_check_run" => create_check_run(repository, &read(value)),
        "update_check_run" => update_check_run(repository, &read(value)),
        _ => return None,
    })
}

/// The checks `asked` names, asked again by their pages' validators.
fn rechecked(repository: &Repository, asked: &Rechecks) -> Result<Made, Error> {
    let given = |pages: &[Given]| -> Vec<Validators> {
        pages
            .iter()
            .map(|page| Validators::given(page.etag.as_deref(), page.last_modified.as_deref()))
            .collect()
    };
    let validators = CheckValidators::new(given(&asked.runs), given(&asked.statuses));
    let rechecking = repository.checks(&asked.sha)?.relisted(validators)?;
    let rechecking = if asked.ended {
        rechecking.ended()
    } else {
        rechecking
    };
    Ok(made(rechecking, |found: &Option<Rechecked>| {
        let written = |pages: &[Validators]| -> Vec<Json> {
            pages
                .iter()
                .map(|page| json!({ "etag": page.etag(), "last_modified": page.last_modified() }))
                .collect()
        };
        match found {
            None => Json::Null,
            Some(Rechecked::Unchanged) => json!("unchanged"),
            Some(Rechecked::Listed { listed, validators }) => json!({
                "found": listed.items().iter().map(identified).collect::<Vec<_>>(),
                "whole": listed.whole(),
                "runs": written(validators.runs()),
                "statuses": written(validators.statuses()),
            }),
        }
    }))
}

/// The one of `all` that `name` names `said`.
fn named<T: Copy>(all: &[T], name: fn(T) -> &'static str, said: &str) -> T {
    all.iter().copied().find(|one| name(*one) == said).unwrap()
}

/// The status `asked` names, set on its commit.
fn set_status(repository: &Repository, asked: &Setting) -> Result<Made, Error> {
    let state = named(&StatusState::ALL, StatusState::name, &asked.state);
    let mut new = NewStatus::new(state);
    if let Some(context) = &asked.context {
        new = new.context(context);
    }
    if let Some(description) = &asked.description {
        new = new.description(description);
    }
    if let Some(url) = &asked.target_url {
        new = new.target_url(url);
    }
    Ok(made(repository.set_status(&asked.sha, &new)?, status))
}

/// How far `asked` says its run is, where it says.
fn progress(asked: &Reported) -> Option<Progress> {
    if let Some(name) = &asked.conclusion {
        assert_eq!(
            asked.status, None,
            "a run that is done says its conclusion alone"
        );
        let conclusion = named(&Conclusion::ALL, Conclusion::name, name);
        return Some(Progress::Completed(conclusion));
    }
    let running = [Progress::Queued, Progress::InProgress];
    asked
        .status
        .as_deref()
        .map(|said| named(&running, Progress::status, said))
}

/// The output `asked` says its run shows, where it says.
fn output(asked: &Reported) -> Option<CheckOutput> {
    asked.output.as_ref().map(|shown| {
        let output = CheckOutput::new(&shown.title, &shown.summary);
        match &shown.text {
            Some(text) => output.text(text),
            None => output,
        }
    })
}

/// The check run `asked` names, made on its commit.
fn create_check_run(repository: &Repository, asked: &Reported) -> Result<Made, Error> {
    assert!(
        asked.id.is_none() && asked.annotations.is_empty(),
        "a run made has no id yet"
    );
    let name = asked.name.as_deref().unwrap();
    let mut run = NewCheckRun::new(name, asked.head_sha.as_deref().unwrap());
    if let Some(progress) = progress(asked) {
        run = run.progress(progress);
    }
    if let Some(output) = output(asked) {
        run = run.output(output);
    }
    if let Some(url) = &asked.details_url {
        run = run.details_url(url);
    }
    if let Some(id) = &asked.external_id {
        run = run.external_id(id);
    }
    Ok(made(repository.create_check_run(&run)?, check_run))
}

/// The annotation `noted` names.
fn annotation(noted: &Noted) -> Annotation {
    let level = named(&AnnotationLevel::ALL, AnnotationLevel::name, &noted.level);
    let mut annotation = Annotation::new(&noted.path, noted.line, level, &noted.message);
    if let Some(line) = noted.through {
        annotation = annotation.through(line);
    }
    if let Some((start, end)) = noted.columns {
        annotation = annotation.columns(start, end);
    }
    if let Some(title) = &noted.title {
        annotation = annotation.title(title);
    }
    if let Some(details) = &noted.raw_details {
        annotation = annotation.raw_details(details);
    }
    annotation
}

/// The check run `asked` names, changed as it says.
fn update_check_run(repository: &Repository, asked: &Reported) -> Result<Made, Error> {
    assert_eq!(asked.head_sha, None, "a run changed stays on its commit");
    let mut edit = CheckRunEdit::new().annotations(asked.annotations.iter().map(annotation));
    if let Some(name) = &asked.name {
        edit = edit.name(name);
    }
    if let Some(progress) = progress(asked) {
        edit = edit.progress(progress);
    }
    if let Some(output) = output(asked) {
        edit = edit.output(output);
    }
    if let Some(url) = &asked.details_url {
        edit = edit.details_url(url);
    }
    if let Some(id) = &asked.external_id {
        edit = edit.external_id(id);
    }
    let flow = repository.update_check_run(asked.id.unwrap(), &edit)?;
    Ok(Made::Driven(Box::new(Changed(flow))))
}

/// A check run changed, what it found written as `{ "run" }`, and what it
/// failed with as `{ "failed": { "error", "status", "said", "sent" } }`
/// beside the requests it had asked for by then.
struct Changed(Annotating);

impl Driven for Changed {
    fn start(&mut self) -> Request {
        self.0.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Json>, Error> {
        let failed = match self.0.answer(response) {
            Ok(Step::Send(next)) => return Ok(Step::Send(next)),
            Ok(Step::Done(run)) => return Ok(Step::Done(json!({ "run": check_run(&run) }))),
            Err(failed) => failed,
        };
        let error = failed.error();
        let said = error.said().map(|said| said.as_str().to_owned());
        let failed = json!({
            "error": failed.kind(), "status": error.status(), "said": said,
            "sent": failed.sent(),
        });
        Ok(Step::Done(json!({ "failed": failed })))
    }
}

/// `value`, read as the input of a call.
fn read<T: DeserializeOwned>(value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

/// The runs `asked` names.
fn runs(repository: &Repository, asked: &Runs) -> Result<Made, Error> {
    let mut query = RunQuery::new();
    if let Some(status) = &asked.status {
        query = query.status(status);
    }
    if let Some(scope) = &asked.scope {
        query = query.scope(scope);
    }
    if let Some(event) = &asked.event {
        query = query.event(event);
    }
    if let Some(branch) = &asked.branch {
        query = query.branch(branch);
    }
    if let Some(sha) = &asked.head_sha {
        query = query.head_sha(sha);
    }
    if asked.last_changed_first {
        query = query.last_changed_first();
    }
    Ok(polled(repository.runs(&query)?, run))
}

/// The jobs `asked` names.
fn jobs(repository: &Repository, asked: &Jobs) -> Result<Made, Error> {
    let mut query = JobQuery::new();
    if asked.failed {
        query = query.failed();
    }
    if asked.retried {
        query = query.retried();
    }
    Ok(listed(repository.jobs(asked.run, &query)?, job))
}

fn run(run: &Run) -> Json {
    json!({
        "id": run.id(), "number": run.number(), "attempt": run.attempt(),
        "workflow": run.workflow(), "title": run.title(), "event": run.event(),
        "reference": run.reference(), "sha": run.sha(), "state": run.state().name(),
        "said": run.said(), "actor": account(run.actor()), "url": run.url(),
        "created": time(run.created()), "updated": time(run.updated()),
        "stopped": time(run.stopped()),
    })
}

fn job(job: &Job) -> Json {
    json!({
        "id": job.id(), "name": job.name(), "state": job.state().name(), "said": job.said(),
        "run": job.run(), "sha": job.sha(), "attempt": job.attempt(),
        "allowed_to_fail": job.allowed_to_fail(), "retried": job.retried(), "url": job.url(),
    })
}

pub(crate) fn suite(suite: &CheckSuite) -> Json {
    json!({
        "id": suite.id(), "app": suite.app(), "app_name": suite.app_name(),
        "reference": suite.reference(), "sha": suite.sha(), "state": suite.state().name(),
        "said": suite.said(), "created": time(suite.created()), "updated": time(suite.updated()),
    })
}

fn status(status: &CommitStatus) -> Json {
    json!({
        "id": status.id(), "context": status.context(), "state": status.state().name(),
        "said": status.said(), "description": status.description(), "url": status.url(),
        "sha": status.sha(), "creator": account(status.creator()),
        "allowed_to_fail": status.allowed_to_fail(), "created": time(status.created()),
        "updated": time(status.updated()),
    })
}

fn check_run(run: &CheckRun) -> Json {
    json!({
        "id": run.id(), "name": run.name(), "head_sha": run.head_sha(),
        "state": run.state().name(), "said": run.said(), "url": run.url(),
        "details_url": run.details_url(), "external_id": run.external_id(),
    })
}

/// A check, as `checks` writes one, with its id beside.
pub(crate) fn identified(found: &Check) -> Json {
    let mut written = check(found);
    if let Some(fields) = written.as_object_mut() {
        fields.insert("id".to_owned(), json!(found.id()));
    }
    written
}

fn verified(commit: &Commit) -> Json {
    json!({ "sha": commit.sha(), "verified": commit.verified() })
}

fn changed(file: &ChangedFile) -> Json {
    json!({
        "path": file.path(), "previous": file.previous(), "status": file.status().name(),
        "said": file.said(),
    })
}

fn required(required: &Required) -> Json {
    json!({
        "checks": required.checks(), "pipeline": required.pipeline(), "head": required.head(),
        "protected": required.protected(), "merge_queue": required.merge_queue(),
        "merge_queue_method": required.merge_queue_method().map(MergeMethod::name),
        "whole": required.whole(),
    })
}
