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
//! - `runs` `{ "status", "event", "branch", "head_sha" }`, each of which
//!   may be left out; `tasks` `{}`; `run`: a run's id. A run is written `{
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
//! - `pipeline_checks` `{ "sha", "pipeline" }`, a GitLab pipeline's id;
//!   each check is written as `checks` writes one, with its `id` beside.
//! - `checks_relisted` `{ "sha", "runs", "statuses" }`: a commit's checks,
//!   as `checks` asks them, asked again by the validators of each page of
//!   GitHub's check runs and of the statuses, each `{ "etag",
//!   "last_modified" }` as `relisted` writes them. What it finds is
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
//!   "merge_queue", "merge_queue_method" }`.

use lunarlight_forge::{
    ChangedFile, Check, CheckSuite, CheckValidators, Commit, CommitStatus, CompareStatus, Compared,
    Error, Job, JobQuery, MergeMethod, Rechecked, Repository, Required, Run, RunQuery, Validators,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Made, got, listed, made, polled};
use crate::item::{account, check, time};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Runs {
    status: Option<String>,
    event: Option<String>,
    branch: Option<String>,
    head_sha: Option<String>,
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
                .map(|flow| got(flow, compared))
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
    if let Some(event) = &asked.event {
        query = query.event(event);
    }
    if let Some(branch) = &asked.branch {
        query = query.branch(branch);
    }
    if let Some(sha) = &asked.head_sha {
        query = query.head_sha(sha);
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

fn suite(suite: &CheckSuite) -> Json {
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

/// A check, as `checks` writes one, with its id beside.
fn identified(found: &Check) -> Json {
    let mut written = check(found);
    if let Some(fields) = written.as_object_mut() {
        fields.insert("id".to_owned(), json!(found.id()));
    }
    written
}

fn verified(commit: &Commit) -> Json {
    json!({ "sha": commit.sha(), "verified": commit.verified() })
}

fn compared(compared: &Compared) -> Json {
    json!({
        "ahead": compared.ahead(), "behind": compared.behind(),
        "status": compared.status().map(CompareStatus::name),
    })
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
    })
}
