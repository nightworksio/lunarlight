//! What is asked of a forge: a repository's releases, tags, commits,
//! issues, pull requests, checks and files, and two references compared.

use jiff::Timestamp;
use lunarlight_encoding::encode_base64;
use lunarlight_forge::{
    Account, Api, Check, Commit, Error, File, Forge, Issue, Kind, Limits, Listed, MOST_ITEMS,
    MOST_PAGE, MOST_PAGES, Person, PullRequest, Release, Repository, Tag, Token, Which, page_of,
    public_api,
};
use lunarlight_http::Http;
use lunarlight_http::run;
use lunarlight_problem::{Code, Problem};
use lunarlight_said::Sentence;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::call::{
    AGENT, API, Call, INSIDE, JOB_TOKEN, MOST, MOST_ENTRIES, OfForge, PAGE, REF, STATE, number,
};
use super::explain::{
    ASK_LIMITED, ASK_MISSING, ASK_REFUSED, ASK_TOO_LONG, ASK_UNREADABLE, answered, missing,
    refused, unanswered, unasked, usage, waiting,
};

use crate::messages;

/// What `call` is answered by its forge.
///
/// # Errors
///
/// Where the forge, the repository or what is asked of it is not written as
/// one, is not there, or the forge does not answer it.
pub(super) async fn answer<H: Http>(
    call: &Call,
    asked: OfForge,
    secret: Option<&Secret<String>>,
    http: &H,
) -> Result<Value, Problem> {
    let repository = repository(call, secret)?;
    let name = call.word(2);
    match asked {
        OfForge::Releases => listed(run(repository.releases(), http).await, release),
        OfForge::Release => {
            let reading = repository.release(name).map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_release(),
                release,
            )
        }
        OfForge::Tags => listed(run(repository.tags(), http).await, tag),
        OfForge::Tag => {
            let reading = repository.tag(name).map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_tag(),
                tag,
            )
        }
        OfForge::Commits => {
            let reading = repository
                .commits(call.one(REF))
                .map_err(|error| unasked(&error))?;
            listed(run(reading, http).await, commit)
        }
        OfForge::Commit => {
            let reading = repository.commit(name).map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_commit(),
                commit,
            )
        }
        OfForge::Issues => listed(run(repository.issues(which(call)?), http).await, issue),
        OfForge::Issue => {
            let reading = repository
                .issue(numbered(name)?)
                .map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_issue(),
                issue,
            )
        }
        OfForge::Pulls => listed(run(repository.pulls(which(call)?), http).await, pull),
        OfForge::Pull => {
            let reading = repository
                .pull(numbered(name)?)
                .map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_pull(),
                pull,
            )
        }
        OfForge::Checks => {
            let reading = repository.checks(name).map_err(|error| unasked(&error))?;
            listed(run(reading, http).await, check)
        }
        OfForge::File => {
            let reading = repository
                .file_at(name, call.one(REF))
                .map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_file(),
                file,
            )
        }
        OfForge::Compare => {
            let reading = repository
                .compare(name, call.word(3))
                .map_err(|error| unasked(&error))?;
            one(
                run(reading, http).await,
                &messages::explained_missing_compared(),
                |compared| json!(compared),
            )
        }
    }
}

/// The repository `call` names, on its forge's public instance or the one
/// `--api` names, with the credential and the bounds of the call.
pub(super) fn repository(
    call: &Call,
    secret: Option<&Secret<String>>,
) -> Result<Repository, Problem> {
    let forge =
        Forge::named(call.word(0)).ok_or_else(|| usage(&messages::explained_usage_forge()))?;
    let base = call.one(API).unwrap_or(public_api(forge));
    let api = if call.has(INSIDE) {
        Api::at_allowing_http(forge, base)
    } else {
        Api::at(forge, base)
    };
    let mut api = api.map_err(|error| unasked(&error))?;
    if let Some(secret) = secret {
        let token = if call.has(JOB_TOKEN) {
            Token::Job(secret.clone())
        } else {
            Token::Access(secret.clone())
        };
        api = api.token(token).map_err(|error| unasked(&error))?;
    }
    if let Some(agent) = call.one(AGENT) {
        api = api.identified(agent);
    }
    let most = call.count(MOST, MOST_ENTRIES)?.unwrap_or(MOST_ITEMS);
    let page = call.count(PAGE, MOST_PAGE)?.unwrap_or(page_of(forge));
    // As many pages as hold them, and never fewer than are read anyway: a
    // page may hold less than it was asked for.
    let pages = most.div_ceil(page).max(MOST_PAGES);
    api = api.limits(Limits::new().items(most).page(page).pages(pages));
    api.repository(call.word(1))
        .map_err(|error| unasked(&error))
}

/// Which issues or pull requests `call` lists: the open ones unless it asks
/// for all.
fn which(call: &Call) -> Result<Which, Problem> {
    match call.one(STATE) {
        None | Some("open") => Ok(Which::Open),
        Some("all") => Ok(Which::All),
        Some(_) => Err(usage(&messages::explained_usage_states())),
    }
}

/// `text` as the number of an issue or a pull request.
fn numbered(text: &str) -> Result<u64, Problem> {
    number(text).ok_or_else(|| usage(&messages::explained_usage_number()))
}

/// A listing, each item as `each` shows it, and whether it is all there is.
fn listed<T>(
    found: Result<Option<Listed<T>>, Error>,
    each: fn(&T) -> Value,
) -> Result<Value, Problem> {
    let found = found.map_err(|error| told(&error))?;
    let found = found.ok_or_else(|| missing(&messages::explained_missing_listing()))?;
    Ok(json!({
        "whole": found.whole(),
        "total": found.total(),
        "items": found.items().iter().map(each).collect::<Vec<_>>(),
    }))
}

/// One thing, as `shown` shows it, or that there is no such `what`.
fn one<T>(
    found: Result<Option<T>, Error>,
    what: &Sentence<'static>,
    shown: fn(&T) -> Value,
) -> Result<Value, Problem> {
    let found = found.map_err(|error| told(&error))?;
    found.as_ref().map(shown).ok_or_else(|| missing(what))
}

/// `at` as RFC 3339 writes it, where it is known.
fn moment(at: Option<Timestamp>) -> Option<String> {
    at.map(|at| at.to_string())
}

fn release(release: &Release) -> Value {
    json!({
        "tag": release.tag(),
        "name": release.name(),
        "body": release.body(),
        "draft": release.draft(),
        "pre_release": release.prerelease(),
        "url": release.url(),
        "created": moment(release.created()),
        "published": moment(release.published()),
    })
}

fn tag(tag: &Tag) -> Value {
    json!({
        "name": tag.name(),
        "commit": tag.commit(),
        "target": tag.target().id(),
        "unconfirmed": tag.unconfirmed(),
        "message": tag.message(),
        "created": moment(tag.created()),
        "committed": moment(tag.committed()),
    })
}

/// A commit, its author by name and login: an email
/// address is personal, and is left out.
fn commit(commit: &Commit) -> Value {
    json!({
        "sha": commit.sha(),
        "message": commit.message(),
        "author": commit.author().map(Person::name),
        "login": commit.login(),
        "authored": moment(commit.author().and_then(Person::at)),
        "committed": moment(commit.committer().and_then(Person::at)),
        "parents": commit.parents(),
        "verified": commit.verified(),
        "url": commit.url(),
    })
}

fn issue(issue: &Issue) -> Value {
    json!({
        "number": issue.number(),
        "title": issue.title(),
        "body": issue.body(),
        "state": issue.state().name(),
        "author": issue.author().map(Account::login),
        "labels": issue.labels(),
        "url": issue.url(),
        "created": issue.created().to_string(),
        "updated": moment(issue.updated()),
        "closed": moment(issue.closed()),
    })
}

fn pull(pull: &PullRequest) -> Value {
    json!({
        "number": pull.number(),
        "title": pull.title(),
        "body": pull.body(),
        "state": pull.state().name(),
        "draft": pull.draft(),
        "author": pull.author().map(Account::login),
        "labels": pull.labels(),
        "base": pull.base(),
        "head": pull.head(),
        "head_sha": pull.head_sha(),
        "url": pull.url(),
        "created": pull.created().to_string(),
        "updated": moment(pull.updated()),
        "merged": moment(pull.merged()),
        "closed": moment(pull.closed()),
    })
}

fn check(check: &Check) -> Value {
    json!({
        "name": check.name(),
        "kind": check.kind().name(),
        "state": check.state().name(),
        "said": check.said(),
        "allowed_to_fail": check.allowed_to_fail(),
        "url": check.url(),
    })
}

/// A file, its content as text where it is text, and else in base64.
fn file(file: &File) -> Value {
    let text = std::str::from_utf8(file.content()).ok();
    let coded = text.is_none().then(|| encode_base64(file.content()));
    json!({
        "path": file.path(),
        "sha": file.sha(),
        "size": file.content().len(),
        "text": text,
        "base64": coded,
    })
}

/// `error`, of what the forge answered.
fn told(error: &Error) -> Problem {
    let code: Code = match error.reason() {
        Kind::Unauthorized | Kind::Forbidden => ASK_REFUSED,
        Kind::RateLimited => ASK_LIMITED,
        Kind::TooLong | Kind::TooMany => ASK_TOO_LONG,
        Kind::Missing | Kind::NotAFile => ASK_MISSING,
        Kind::Answered => answered(error.status()),
        Kind::Unanswered(kind) => unanswered(kind),
        _ => ASK_UNREADABLE,
    };
    let problem = refused(error, code, error.status());
    waiting(problem, error.retry_after())
}
