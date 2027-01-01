//! An item written as JSON, as the vectors write it.

use jiff::Timestamp;
use lunarlight_encoding::encode_base64;
use lunarlight_forge::{
    Account, Branch, Check, Comment, Commit, Committed, Ensured, Entry, File, FileRead, Issue,
    Kept, Person, PullRequest, Release, RepositoryInfo, Required, Visibility,
};
use serde_json::{Value as Json, json};

pub(crate) fn file(file: &File) -> Json {
    json!({
        "path": file.path(), "sha": file.sha(), "revision": file.revision().as_str(),
        "base64": encode_base64(file.content()),
    })
}

/// What was found at a path: its name, and of a file what it is.
pub(crate) fn read(read: &FileRead) -> Json {
    let mut written = match read {
        FileRead::File(found) => file(found),
        _ => json!({}),
    };
    written["read"] = read.name().into();
    written
}

pub(crate) fn committed(committed: &Committed) -> Json {
    json!({ "commit": committed.commit() })
}

pub(crate) fn branch(branch: &Branch) -> Json {
    json!({ "name": branch.name(), "sha": branch.sha(), "protected": branch.protected() })
}

pub(crate) fn texts(texts: &[Option<Vec<u8>>]) -> Json {
    texts
        .iter()
        .map(|text| {
            text.as_ref()
                .map_or(Json::Null, |text| json!(encode_base64(text)))
        })
        .collect()
}

pub(crate) fn ensured(ensured: &Ensured) -> Json {
    match ensured {
        Ensured::There(there) => json!({ "there": branch(there) }),
        Ensured::Made(made) => json!({ "made": committed(made) }),
    }
}

pub(crate) fn check(check: &Check) -> Json {
    json!({
        "name": check.name(), "kind": check.kind().name(), "state": check.state().name(),
        "said": check.said(), "url": check.url(), "description": check.description(),
        "allowed_to_fail": check.allowed_to_fail(),
    })
}

pub(crate) fn required(required: &Required) -> Json {
    json!({ "checks": required.checks(), "pipeline": required.pipeline() })
}

pub(crate) fn kept(kept: &Kept<Comment>) -> Json {
    json!({ "kept": kept.name(), "comment": comment(kept.item()) })
}

pub(crate) fn entry(entry: &Entry) -> Json {
    json!({ "path": entry.path(), "sha": entry.sha(), "kind": entry.kind().name() })
}

pub(crate) fn time(at: Option<Timestamp>) -> Json {
    at.map_or(Json::Null, |at| json!(at.to_string()))
}

pub(crate) fn account(account: Option<&Account>) -> Json {
    account.map_or(
        Json::Null,
        |account| json!({ "login": account.login(), "bot": account.bot() }),
    )
}

pub(crate) fn person(person: Option<&Person>) -> Json {
    person.map_or(
        Json::Null,
        |person| json!({ "name": person.name(), "email": person.email(), "at": time(person.at()) }),
    )
}

pub(crate) fn issue(issue: &Issue) -> Json {
    json!({
        "number": issue.number(), "title": issue.title(), "body": issue.body(),
        "state": issue.state().name(), "author": account(issue.author()),
        "labels": issue.labels(), "url": issue.url(), "created": time(Some(issue.created())),
        "updated": time(issue.updated()), "closed": time(issue.closed()),
        "confidential": issue.confidential(), "reason": issue.reason(),
    })
}

pub(crate) fn pull(pull: &PullRequest) -> Json {
    json!({
        "number": pull.number(), "title": pull.title(), "body": pull.body(),
        "state": pull.state().name(), "draft": pull.draft(), "author": account(pull.author()),
        "base": pull.base(), "head": pull.head(), "head_sha": pull.head_sha(),
        "merged_by": account(pull.merged_by()), "labels": pull.labels(), "url": pull.url(),
        "created": time(Some(pull.created())), "updated": time(pull.updated()),
        "merged": time(pull.merged()), "closed": time(pull.closed()),
    })
}

pub(crate) fn commit(commit: &Commit) -> Json {
    json!({
        "sha": commit.sha(), "message": commit.message(), "author": person(commit.author()),
        "committer": person(commit.committer()), "login": commit.login(),
        "parents": commit.parents(), "url": commit.url(),
    })
}

pub(crate) fn release(release: &Release) -> Json {
    json!({
        "tag": release.tag(), "name": release.name(), "body": release.body(),
        "draft": release.draft(), "prerelease": release.prerelease(),
        "upcoming": release.upcoming(), "url": release.url(),
        "created": time(release.created()), "published": time(release.published()),
    })
}

pub(crate) fn comment(comment: &Comment) -> Json {
    json!({
        "id": comment.id(), "body": comment.body(), "author": account(comment.author()),
        "url": comment.url(), "created": time(Some(comment.created())),
    })
}

/// A repository's custom properties, each with its values by name, or
/// `null` where the forge did not say them.
pub(crate) fn properties(set: Option<&[(String, Vec<String>)]>) -> Json {
    set.map_or(Json::Null, |set| {
        let named = set
            .iter()
            .map(|(name, values)| (name.clone(), json!(values)));
        Json::Object(named.collect())
    })
}

/// A repository as a forge describes it beside a delivery or a package.
pub(crate) fn info(info: &RepositoryInfo) -> Json {
    json!({
        "id": info.id(), "name": info.name(), "title": info.title(), "path": info.path(),
        "url": info.url(), "visibility": info.visibility().map(Visibility::name),
        "topics": info.topics(), "properties": properties(info.properties()), "archived": info.archived(),
        "fork": info.fork(), "template": info.template(), "language": info.language(),
    })
}
