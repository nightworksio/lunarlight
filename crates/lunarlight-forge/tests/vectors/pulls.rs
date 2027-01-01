//! The calls of pull requests and the merge queue past those `call.rs`
//! and `rest.rs` name: a pull request read in detail, those into one base,
//! its reviews, label events, comments and pushes, merged, brought up to
//! date and approved, one queued by the id GitHub's GraphQL API names it
//! by, and GitLab's merge trains.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names. An account here is written `{ "login", "bot", "id"
//! }`, `id` its number or `null`, and every listing finds its items
//! written whole among the `found` of `pages/…`, but `pulls_into` and
//! `pulls_from`, which find the number of each, as `pulls` does, and which
//! a poll reads back.
//!
//! - `pull_detailed`: a number. A pull request is written as `pull` writes
//!   one, its `author` and `merged_by` as accounts here, with `{
//!   "node_id", "head_repository", "source_project", "target_project",
//!   "fork", "reviewers", "requested_teams", "milestone", "association", "mergeable",
//!   "merge_state", "conflicts", "auto_merge", "head_pipeline",
//!   "diverged", "merge_base", "repository_id", "base_visibility",
//!   "locked" }` beside, `reviewers` accounts and `requested_teams`
//!   slugs, each `null` where the forge did not say, `head_pipeline` `{ "id",
//!   "sha", "status" }` or `null` and `base_visibility` a visibility's
//!   name or `null`.
//! - `pulls_into` `{ "which", "base" }` and `pulls_from` `{ "which",
//!   "head" }`, `which` as `pulls` takes it.
//! - `keep_pull` `{ "title", "head", "base", "body", "draft", "by",
//!   "marker" }`, as `open_pull` and `keep_comment` take them; what it
//!   finds is written `{ "kept", "pull" }`, `kept` as a kept comment's is
//!   and `pull` as the core's `pull` writes one.
//! - `pull_commits`: a pull request's number, its commits listed as
//!   `counted_queue` lists a queue, each as `commit` writes one with `{
//!   "author_account", "committer_account" }` beside.
//! - `reviews`: a pull request's number. A review is written `{ "id",
//!   "author", "state", "said", "commit", "association", "official",
//!   "dismissed", "submitted" }`.
//! - `label_events` and `comments`: `{ "issue" }` or `{ "pull" }`, with
//!   its number. A label event is written `{ "id", "actor", "at", "label",
//!   "added" }`, and a comment `{ "id", "body", "author", "url", "created",
//!   "updated", "system" }`.
//! - `pushes` `{ "pull" }`, the body of the pull request as the forge
//!   answers it, which is read as `pull` reads one. A push is written `{
//!   "at", "before", "after", "forced", "actor" }`.
//! - `merge` `{ "number", "method", "head", "title", "message" }`,
//!   `method` a merge method's name and `title` and `message` each left
//!   out where the merge names none; what it finds is written `{ "sha" }`.
//! - `update_branch` `{ "number", "update", "head" }`, `update` an
//!   update's name; it finds `null`.
//! - `approve` `{ "number", "head" }`; what it finds is written `{
//!   "approved_by" }`, accounts.
//! - `enqueue_with_node` `{ "number", "head", "node" }` and
//!   `dequeue_with_node` `{ "number", "node" }`, `node` the id GitHub's
//!   GraphQL API names the pull request by; each finds `null`.
//! - `merge_trains` `{}`; `car`: a merge request's number. An entry is
//!   written as the merge queue's is, with `branch` beside, and `car`
//!   finds `null` where the merge request is on no train.
//! - `counted_queue`: a branch's name, its queue listed as `queue` lists
//!   it; and `open_pulls` `{ "organization", "user" }`, the other left
//!   out. Each finds what a core `counted` call does, `{ "found", "whole",
//!   "total" }`, each entry written as `merge_trains` writes one and each
//!   open pull request `{ "repository", "repository_id", "pull" }`, `pull`
//!   written as `pull_detailed` writes one.
//! - `in_merge_queue`: a pull request's number; `graphql_takes`: a
//!   mutation's name. Each finds `true`, `false`, or `null` where what it
//!   asks of is not there.

use lunarlight_forge::{
    Account, Approval, Comment, Commit, Error, Flow, Kept, LabelEvent, Located, Merge, MergeMethod,
    Merged, NewPull, On, Owner, PullRequest, PushRecord, QueueEntry, Repository, Review, Step,
    Update, Visibility,
};
use lunarlight_testkit::exchange;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::call::{Made, acted, got, listed, made, polled};
use crate::forge_core::counted;
use crate::item::{commit, pull, time};
use crate::rest::{owner_named, queue_entry, which_named};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeepPull {
    title: String,
    head: String,
    base: String,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    by: String,
    marker: String,
}

/// A pull request kept, written `{ "kept", "pull" }`.
fn kept_pull(kept: &Kept<PullRequest>) -> Json {
    json!({ "kept": kept.name(), "pull": pull(kept.item()) })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Into {
    which: Option<String>,
    base: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Headed {
    which: Option<String>,
    head: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Numbered {
    issue: Option<u64>,
    pull: Option<u64>,
}

impl Numbered {
    fn on(&self) -> On {
        match (self.issue, self.pull) {
            (Some(number), None) => On::Issue(number),
            (None, Some(number)) => On::Pull(number),
            _ => panic!("an issue or a pull request, by its number"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pushed {
    pull: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Merging {
    number: u64,
    method: String,
    head: String,
    title: Option<String>,
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Updating {
    number: u64,
    update: String,
    head: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approving {
    number: u64,
    head: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Noded {
    number: u64,
    head: Option<String>,
    node: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Owning {
    organization: Option<String>,
    user: Option<String>,
}

/// The owner `owning` names, on `repository`'s API.
fn owner(repository: &Repository, owning: &Owning) -> Result<Owner, Error> {
    owner_named(
        repository,
        owning.organization.as_deref(),
        owning.user.as_deref(),
    )
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of this family's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    Some(match name {
        "pull_detailed" => repository
            .pull_detailed(read(value))
            .map(|flow| got(flow, detailed)),
        "pulls_into" => {
            let asked: Into = read(value);
            repository
                .pulls_into(which_named(asked.which.as_deref()), &asked.base)
                .map(|list| polled(list, |p: &PullRequest| json!(p.number())))
        }
        "pulls_from" => {
            let asked: Headed = read(value);
            repository
                .pulls_from(which_named(asked.which.as_deref()), &asked.head)
                .map(|list| polled(list, |p: &PullRequest| json!(p.number())))
        }
        "keep_pull" => {
            let asked: KeepPull = read(value);
            let mut pull = NewPull::new(&asked.title, &asked.head, &asked.base);
            if let Some(body) = &asked.body {
                pull = pull.body(body);
            }
            if asked.draft {
                pull = pull.draft();
            }
            repository
                .keep_pull(&pull, &asked.by, &asked.marker)
                .map(|flow| got(flow, kept_pull))
        }
        "pull_commits" => repository
            .pull_commits(read(value))
            .map(|list| counted(list, tied)),
        "reviews" => repository
            .reviews(read(value))
            .map(|list| listed(list, review)),
        "label_events" => {
            let asked: Numbered = read(value);
            repository
                .label_events(asked.on())
                .map(|list| listed(list, label_event))
        }
        "comments" => {
            let asked: Numbered = read(value);
            repository
                .comments(asked.on())
                .map(|list| listed(list, comment))
        }
        "pushes" => {
            let asked: Pushed = read(value);
            repository
                .pushes(&pulled(repository, &asked.pull))
                .map(|list| listed(list, push))
        }
        "merge" => {
            let asked: Merging = read(value);
            repository
                .merge(asked.number, &merge(&asked))
                .map(|flow| made(flow, merged))
        }
        "update_branch" => {
            let asked: Updating = read(value);
            repository
                .update_branch(asked.number, update(&asked.update), &asked.head)
                .map(acted)
        }
        "approve" => {
            let asked: Approving = read(value);
            repository.approve(asked.number, &asked.head).map(|flow| {
                made(flow, |approval: &Approval| {
                    json!({ "approved_by": accounts(Some(approval.approved_by())) })
                })
            })
        }
        _ => return queued(repository, name, value),
    })
}

/// The flow the call `name` makes of `value` on `repository` where it is of
/// a merge queue or asks what the forge's GraphQL API takes, or `None`.
fn queued(repository: &Repository, name: &str, value: &Json) -> Option<Result<Made, Error>> {
    Some(match name {
        "enqueue_with_node" => {
            let asked: Noded = read(value);
            let head = asked.head.as_deref().unwrap_or_default();
            repository
                .enqueue(asked.number, head)
                .map(|flow| acted(flow.with_node(&asked.node)))
        }
        "dequeue_with_node" => {
            let asked: Noded = read(value);
            repository
                .dequeue(asked.number)
                .map(|flow| acted(flow.with_node(&asked.node)))
        }
        "merge_trains" => {
            let Nothing {} = read(value);
            repository.merge_trains().map(|list| listed(list, car))
        }
        "car" => repository.car(read(value)).map(|flow| got(flow, car)),
        "counted_queue" => {
            let branch: String = read(value);
            repository.queue(&branch).map(|list| counted(list, car))
        }
        "open_pulls" => owner(repository, &read(value))
            .and_then(|owner| owner.open_pulls())
            .map(|list| counted(list, located)),
        "in_merge_queue" => repository
            .in_merge_queue(read(value))
            .map(|flow| made(flow, |found: &Option<bool>| json!(found))),
        "graphql_takes" => {
            let name: String = read(value);
            repository
                .api()
                .graphql_takes(&name)
                .map(|flow| made(flow, |found: &Option<bool>| json!(found)))
        }
        _ => return None,
    })
}

/// `value`, read as the input of a call.
fn read<T: DeserializeOwned>(value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

/// The pull request `body` describes, read as `pull` reads the forge's
/// answer.
fn pulled(repository: &Repository, body: &str) -> PullRequest {
    let mut reading = repository.pull(1).unwrap();
    reading.start();
    match reading.answer(exchange::response(200, &[], body)) {
        Ok(Step::Done(Some(pull))) => pull,
        _ => panic!("the pull request a push is of is read"),
    }
}

fn merge(asked: &Merging) -> Merge {
    let method = MergeMethod::ALL
        .into_iter()
        .find(|method| method.name() == asked.method)
        .unwrap_or_else(|| panic!("no such merge method: {}", asked.method));
    let mut merge = Merge::new(method, &asked.head);
    if let Some(title) = &asked.title {
        merge = merge.title(title);
    }
    if let Some(message) = &asked.message {
        merge = merge.message(message);
    }
    merge
}

fn update(named: &str) -> Update {
    Update::ALL
        .into_iter()
        .find(|update| update.name() == named)
        .unwrap_or_else(|| panic!("no such update: {named}"))
}

fn account(account: Option<&Account>) -> Json {
    account.map_or(
        Json::Null,
        |account| json!({ "login": account.login(), "bot": account.bot(), "id": account.id() }),
    )
}

/// A commit, with the accounts its forge tied it to.
fn tied(found: &Commit) -> Json {
    let mut written = commit(found);
    written["author_account"] = account(found.author_account());
    written["committer_account"] = account(found.committer_account());
    written
}

/// The accounts a list names, or `null` where the forge did not say.
pub(crate) fn accounts(accounts: Option<&[Account]>) -> Json {
    accounts.map_or(Json::Null, |accounts| {
        accounts.iter().map(|one| account(Some(one))).collect()
    })
}

fn detailed(found: &PullRequest) -> Json {
    let mut written = pull(found);
    let pipeline = found.head_pipeline().map(|pipeline| {
        json!({ "id": pipeline.id(), "sha": pipeline.sha(), "status": pipeline.status() })
    });
    let detail = json!({
        "author": account(found.author()), "merged_by": account(found.merged_by()),
        "node_id": found.node_id(), "head_repository": found.head_repository(),
        "source_project": found.source_project(), "target_project": found.target_project(),
        "fork": found.fork(), "reviewers": accounts(found.reviewers()),
        "requested_teams": found.requested_teams(),
        "milestone": found.milestone(), "association": found.association(),
        "mergeable": found.mergeable(), "merge_state": found.merge_state(),
        "conflicts": found.conflicts(), "auto_merge": found.auto_merge(),
        "head_pipeline": pipeline, "diverged": found.diverged(),
        "merge_base": found.merge_base(), "repository_id": found.repository_id(),
        "base_visibility": found.base_visibility().map(Visibility::name),
        "locked": found.locked(),
    });
    if let (Some(written), Json::Object(detail)) = (written.as_object_mut(), detail) {
        written.extend(detail);
    }
    written
}

pub(crate) fn review(review: &Review) -> Json {
    json!({
        "id": review.id(), "author": account(review.author()), "state": review.state().name(),
        "said": review.said(), "commit": review.commit(), "association": review.association(),
        "official": review.official(), "dismissed": review.dismissed(),
        "submitted": time(review.submitted()),
    })
}

fn label_event(event: &LabelEvent) -> Json {
    json!({
        "id": event.id(), "actor": account(event.actor()), "at": time(Some(event.at())),
        "label": event.label(), "added": event.added(),
    })
}

pub(crate) fn comment(comment: &Comment) -> Json {
    json!({
        "id": comment.id(), "body": comment.body(), "author": account(comment.author()),
        "url": comment.url(), "created": time(Some(comment.created())),
        "updated": time(comment.updated()), "system": comment.system(),
    })
}

fn push(push: &PushRecord) -> Json {
    json!({
        "at": time(Some(push.at())), "before": push.before(), "after": push.after(),
        "forced": push.forced(), "actor": account(push.actor()),
    })
}

fn merged(merged: &Merged) -> Json {
    json!({ "sha": merged.sha() })
}

fn car(entry: &QueueEntry) -> Json {
    let mut written = queue_entry(entry);
    if let Some(written) = written.as_object_mut() {
        written.insert("branch".to_owned(), json!(entry.branch()));
    }
    written
}

fn located(found: &Located<PullRequest>) -> Json {
    json!({
        "repository": found.repository(), "repository_id": found.repository_id(),
        "pull": detailed(found.item()),
    })
}
