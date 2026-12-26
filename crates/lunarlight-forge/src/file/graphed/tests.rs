use lunarlight_http::Method;
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::{self, response};
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::file::Revision;
use crate::testing::shown;

fn github() -> Repository {
    Api::github().repository("acme/app").unwrap()
}

/// A change that makes `a`, replaces `b` at `r1` and removes `c` at `r2`.
fn three(message: &str) -> Change {
    Change::new(message)
        .create("a", "1")
        .update("b", "2", Revision::new("r1"))
        .delete("c", Revision::new("r2"))
}

/// The head `h1` and what it holds at each of [`three`]'s paths, each as
/// the change expects it.
fn held() -> Value {
    json!({ "data": { "repository": { "ref": { "target": {
        "oid": "h1",
        "f0": null,
        "f1": { "type": "blob", "mode": 33188, "oid": "r1" },
        "f2": { "type": "blob", "mode": 33261, "oid": "r2" },
    } } } } })
}

/// Every request `flow` asks for, each handed the next of `answers`, and
/// what it found.
fn driven(
    mut flow: CommittingGraphed,
    answers: &[(u16, String)],
) -> (Vec<Request>, Result<Committed, Error>) {
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], body.as_str()));
    let ran = exchange::driven(&mut flow, &mut given);
    (ran.sent, ran.came.expect("the flow asks for more"))
}

/// What the flow of [`three`] comes to where the head answers `head` and
/// the mutation `written`.
fn written(head: &Value, written: &Value) -> Result<Committed, Error> {
    let flow = github().commit_files_graphed("main", &three("m")).unwrap();
    let answers = [(200, head.to_string()), (200, written.to_string())];
    driven(flow, &answers).1
}

/// A mutation's answer of the commit `oid`.
fn made(oid: &str) -> Value {
    json!({ "data": { "createCommitOnBranch": { "commit": { "oid": oid } } } })
}

#[test]
fn the_head_and_every_file_are_read_in_one_query_and_written_in_one_mutation() {
    let flow = github()
        .commit_files_graphed("main", &three("Sync\n\nWhy it is"))
        .unwrap();
    let (sent, found) = driven(
        flow,
        &[(200, held().to_string()), (200, made("c2").to_string())],
    );
    assert_eq!(found.unwrap().commit(), "c2");
    let [read, write] = sent.as_slice() else {
        panic!("two requests: {sent:?}");
    };
    assert_eq!(
        (read.method, read.repeatable, read.sealed),
        (Method::Post, true, false)
    );
    assert_eq!(
        (write.method, write.repeatable, write.sealed),
        (Method::Post, false, true)
    );
    let (url, body) = shown(read);
    assert_eq!(url, "https://api.github.com/graphql");
    assert_eq!(
        body["query"],
        "query($owner: String!, $name: String!, $ref: String!, $p0: String!, $p1: String!, \
         $p2: String!) { repository(owner: $owner, name: $name) { ref(qualifiedName: $ref) { \
         target { ... on Commit { oid f0: file(path: $p0) { type mode oid } \
         f1: file(path: $p1) { type mode oid } f2: file(path: $p2) { type mode oid } } } } } }"
    );
    assert_eq!(
        body["variables"],
        json!({ "owner": "acme", "name": "app", "ref": "refs/heads/main",
                "p0": "a", "p1": "b", "p2": "c" })
    );
    let (url, body) = shown(write);
    assert_eq!(url, "https://api.github.com/graphql");
    assert_eq!(body["query"], MUTATION);
    assert_eq!(
        body["variables"],
        json!({ "input": {
            "branch": { "repositoryNameWithOwner": "acme/app", "branchName": "main" },
            "message": { "headline": "Sync", "body": "Why it is" },
            "expectedHeadOid": "h1",
            "fileChanges": {
                "additions": [
                    { "path": "a", "contents": "MQ==" },
                    { "path": "b", "contents": "Mg==" },
                ],
                "deletions": [{ "path": "c" }],
            },
        } })
    );
}

#[test]
fn a_message_is_written_as_a_headline_and_a_body() {
    for (message, written) in [
        ("Sync", json!({ "headline": "Sync" })),
        ("Sync\nWhy", json!({ "headline": "Sync", "body": "Why" })),
        ("Sync\n\nWhy", json!({ "headline": "Sync", "body": "Why" })),
        (
            "Sync\n\n\nWhy",
            json!({ "headline": "Sync", "body": "\nWhy" }),
        ),
        ("Sync\n", json!({ "headline": "Sync", "body": "" })),
    ] {
        let flow = github()
            .commit_files_graphed("main", &three(message))
            .unwrap();
        let answers = [(200, held().to_string()), (200, made("c2").to_string())];
        let (sent, _) = driven(flow, &answers);
        let body = shown(&sent[1]).1;
        assert_eq!(
            body["variables"]["input"]["message"], written,
            "{message:?}"
        );
    }
}

#[test]
fn a_file_not_as_the_change_expects_it_is_a_conflict_that_names_it() {
    let at = |entries: Value| {
        let mut head = held();
        let target = &mut head["data"]["repository"]["ref"]["target"];
        for (alias, entry) in entries.as_object().unwrap() {
            target[alias] = entry.clone();
        }
        head
    };
    let file = |kind: &str, mode: u64, oid: &str| json!({ "type": kind, "mode": mode, "oid": oid });
    for (entries, path) in [
        // A file where the change makes one.
        (json!({ "f0": file("blob", 33188, "x") }), "a"),
        // No file, a file at another revision, a directory, a link or a
        // submodule where it replaces one.
        (json!({ "f1": null }), "b"),
        (json!({ "f1": file("blob", 33188, "r9") }), "b"),
        (json!({ "f1": file("tree", 16384, "r1") }), "b"),
        (json!({ "f1": file("blob", 40960, "r1") }), "b"),
        (json!({ "f1": file("commit", 57344, "r1") }), "b"),
        (json!({ "f2": null }), "c"),
    ] {
        let refused = written(&at(entries.clone()), &made("c2")).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.path()),
            (Kind::Conflict, Some(path)),
            "{entries}"
        );
    }
    // A file with no mode, or whose mode is no whole number, is no link.
    let unmoded = json!({ "f1": { "type": "blob", "oid": "r1" }, "f2": file("blob", 0, "r2") });
    assert_eq!(written(&at(unmoded), &made("c2")).unwrap().commit(), "c2");
}

#[test]
fn a_repository_or_a_branch_not_there_is_missing() {
    for head in [
        json!({ "data": { "repository": null }, "errors": [{ "type": "NOT_FOUND" }] }),
        json!({ "data": { "repository": { "ref": null } } }),
        json!({ "data": { "repository": { "ref": { "target": {} } } } }),
        json!({ "data": { "repository": { "ref": { "target": { "oid": 7 } } } } }),
    ] {
        let refused = written(&head, &made("c2")).unwrap_err();
        assert_eq!(refused.reason(), Kind::Missing, "{head}");
    }
}

#[test]
fn a_mutation_refused_says_why() {
    let refused = |errors: Value| {
        let answer = json!({ "data": { "createCommitOnBranch": null }, "errors": errors });
        written(&held(), &answer).unwrap_err()
    };
    let stale =
        refused(json!([{ "type": "STALE_DATA", "message": "Expected branch to point to h1" }]));
    assert_eq!((stale.reason(), stale.path()), (Kind::Conflict, None));
    let other = refused(json!([
        { "type": "FORBIDDEN", "message": "Resource not accessible" },
        { "message": "and more" },
        { "type": "UNPROCESSABLE" },
    ]));
    assert_eq!(
        (other.reason(), other.status()),
        (Kind::Declined, Some(200))
    );
    assert_eq!(
        other.said().map(Quoted::as_str),
        Some("Resource not accessible; and more")
    );
    let gone = refused(json!([{ "type": "NOT_FOUND", "message": "Could not resolve" }]));
    assert_eq!(gone.reason(), Kind::Missing);
    let silent = written(
        &held(),
        &json!({ "data": { "createCommitOnBranch": null } }),
    );
    assert_eq!(silent.unwrap_err().reason(), Kind::Malformed);
    let unnamed = json!({ "data": { "createCommitOnBranch": { "commit": { "oid": 7 } } } });
    assert_eq!(
        written(&held(), &unnamed).unwrap_err().reason(),
        Kind::Malformed
    );
    let refused = written(
        &held(),
        &json!({ "data": null, "errors": [{ "message": "no" }] }),
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Declined);
}

#[test]
fn a_flow_started_again_reads_the_head_again() {
    let mut flow = github().commit_files_graphed("main", &three("m")).unwrap();
    let read = flow.start();
    let Ok(Step::Send(_)) = flow.answer(response(200, &[], held().to_string().as_str())) else {
        panic!("the head read leads to the mutation");
    };
    assert_eq!(shown(&flow.start()), shown(&read));
    let Ok(Step::Send(write)) = flow.answer(response(200, &[], held().to_string().as_str())) else {
        panic!("the head read leads to the mutation");
    };
    assert!(write.sealed);
}

#[test]
fn a_change_is_refused_before_anything_is_asked() {
    let change = three("m");
    for (repository, branch, change, kind) in [
        (github(), "", change.clone(), Kind::BadName),
        (github(), "main", Change::new("m"), Kind::Empty),
        (
            github(),
            "main",
            Change::new(" ").create("a", "1"),
            Kind::Empty,
        ),
        (
            Api::gitlab().repository("acme/app").unwrap(),
            "main",
            change.clone(),
            Kind::Unsupported,
        ),
        (
            Api::codeberg().repository("acme/app").unwrap(),
            "main",
            change,
            Kind::Unsupported,
        ),
    ] {
        let refused = repository
            .commit_files_graphed(branch, &change)
            .unwrap_err();
        assert_eq!(refused.reason(), kind, "{branch:?}");
    }
}

#[test]
fn its_debug_shows_each_file_s_content_by_its_length_alone() {
    let change = Change::new("m").create("a", "the secret");
    let mut flow = github().commit_files_graphed("main", &change).unwrap();
    let shown = format!("{flow:?}");
    assert!(!shown.contains("the secret"), "{shown}");
    assert!(shown.contains("10 bytes"), "{shown}");
    flow.start();
    let head =
        json!({ "data": { "repository": { "ref": { "target": { "oid": "h1", "f0": null } } } } });
    let Ok(Step::Send(write)) = flow.answer(response(200, &[], head.to_string().as_str())) else {
        panic!("the head read leads to the mutation");
    };
    let written = format!("{write:?}");
    assert!(!written.contains("dGhlIHNlY3JldA=="), "{written}");
}
