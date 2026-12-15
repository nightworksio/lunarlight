use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::repository::MOST_NUMBER;
use crate::testing::{asked, first, shown};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("g/p").unwrap()
}

const NODE: &str = r#"{"number": 5, "node_id": "PR_kw"}"#;

const QUEUED: &str = r#"{"data": {"enqueuePullRequest": {"mergeQueueEntry": {"id": "MQE_1"}}}}"#;

const DEQUEUED: &str = r#"{"data": {"dequeuePullRequest": {"mergeQueueEntry": {"id": "MQE_1"}}}}"#;

#[test]
fn github_reads_the_pull_request_s_id_then_asks_its_graphql_api() {
    let (urls, found) = asked(
        github().enqueue(5, HEAD).unwrap(),
        &[(200, NODE), (200, QUEUED)],
    );
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/pulls/5",
            "POST https://api.github.com/graphql",
        ]
    );
    found.unwrap();
    let mut flow = github().enqueue(5, HEAD).unwrap();
    flow.start();
    let Step::Send(mutation) = flow.answer(response(200, &[], NODE)).unwrap() else {
        panic!("the mutation is not sent");
    };
    assert_eq!(
        shown(&mutation).1,
        json!({ "query": ENQUEUE, "variables": { "id": "PR_kw", "head": HEAD } })
    );
    let (urls, found) = asked(
        github().dequeue(5).unwrap(),
        &[(200, NODE), (200, DEQUEUED)],
    );
    assert_eq!(urls.len(), 2);
    found.unwrap();
    let mut flow = github().dequeue(5).unwrap();
    flow.start();
    let Step::Send(mutation) = flow.answer(response(200, &[], NODE)).unwrap() else {
        panic!("the mutation is not sent");
    };
    assert_eq!(
        shown(&mutation).1,
        json!({ "query": DEQUEUE, "variables": { "id": "PR_kw" } })
    );
}

#[test]
fn github_s_refusal_in_its_graphql_answer_is_said() {
    let errors = r#"{"data": {"enqueuePullRequest": null}, "errors": [{"message": "Pull request is not mergeable"}]}"#;
    let (_, found) = asked(
        github().enqueue(5, HEAD).unwrap(),
        &[(200, NODE), (200, errors)],
    );
    let declined = found.unwrap_err();
    assert_eq!(declined.reason(), Kind::Declined);
    assert_eq!(declined.status(), Some(200));
    assert_eq!(
        declined.said().map(Quoted::as_str),
        Some("Pull request is not mergeable")
    );
    for unsaid in [
        r#"{"data": {"enqueuePullRequest": null}}"#,
        r#"{"data": {"enqueuePullRequest": {"mergeQueueEntry": null}}}"#,
        r#"{"data": null}"#,
        r#"{"data": {}}"#,
    ] {
        let (_, found) = asked(
            github().enqueue(5, HEAD).unwrap(),
            &[(200, NODE), (200, unsaid)],
        );
        assert_eq!(found.unwrap_err().reason(), Kind::Malformed, "{unsaid}");
    }
    let (_, found) = asked(github().enqueue(5, HEAD).unwrap(), &[(200, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let (_, found) = asked(github().enqueue(5, HEAD).unwrap(), &[(404, "{}")]);
    let missing = found.unwrap_err();
    assert_eq!(
        (missing.reason(), missing.status()),
        (Kind::Missing, Some(404))
    );
    let (_, found) = asked(github().enqueue(5, HEAD).unwrap(), &[(403, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Forbidden);
    let (_, found) = asked(github().dequeue(5).unwrap(), &[(200, NODE), (401, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Unauthorized);
}

#[test]
fn gitlab_adds_a_merge_request_to_its_train_once_its_pipeline_passes() {
    let flow = gitlab().enqueue(5, HEAD).unwrap();
    let request = first(flow);
    assert_eq!(request.method.as_str(), "POST");
    assert_eq!(
        shown(&request),
        (
            "https://gitlab.com/api/v4/projects/g%2Fp/merge_trains/merge_requests/5".to_owned(),
            json!({ "sha": HEAD, "auto_merge": true })
        )
    );
    let (urls, found) = asked(gitlab().enqueue(5, HEAD).unwrap(), &[(201, "[]")]);
    assert_eq!(urls.len(), 1);
    found.unwrap();
    let (_, found) = asked(gitlab().enqueue(5, HEAD).unwrap(), &[(404, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Missing);
    let (_, found) = asked(gitlab().enqueue(5, HEAD).unwrap(), &[(405, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
    let (_, found) = asked(gitlab().enqueue(5, HEAD).unwrap(), &[(400, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn gitlab_cancels_the_automatic_merge_the_older_way_where_the_newer_is_not_routed() {
    let cancel = "POST https://gitlab.com/api/v4/projects/g%2Fp/merge_requests/5/cancel_auto_merge";
    let older = "POST https://gitlab.com/api/v4/projects/g%2Fp/merge_requests/5/cancel_merge_when_pipeline_succeeds";
    let (urls, found) = asked(gitlab().dequeue(5).unwrap(), &[(201, "{}")]);
    assert_eq!(urls, [cancel]);
    found.unwrap();
    assert_eq!(first(gitlab().dequeue(5).unwrap()).body, b"");
    for unrouted in UNROUTED {
        for (body, done) in [
            (r#"{"status": "success"}"#, true),
            (r#"{"iid": 5, "title": "Change"}"#, true),
        ] {
            let (urls, found) = asked(
                gitlab().dequeue(5).unwrap(),
                &[(unrouted, "{}"), (201, body)],
            );
            assert_eq!(urls, [cancel, older]);
            assert_eq!(found.is_ok(), done);
        }
    }
    let failed = r#"{"status": "failed", "message": "Can't cancel the automatic merge"}"#;
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (201, failed)]);
    let declined = found.unwrap_err();
    assert_eq!(declined.reason(), Kind::Declined);
    assert_eq!(
        declined.said().map(Quoted::as_str),
        Some("Can't cancel the automatic merge")
    );
    let listed = r#"{"status": "failed", "message": ["not", "now"]}"#;
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (201, listed)]);
    let declined = found.unwrap_err();
    assert_eq!(
        declined.said().map(Quoted::as_str),
        Some(r#"["not","now"]"#)
    );
    let silent = r#"{"status": "failed"}"#;
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (201, silent)]);
    let declined = found.unwrap_err();
    assert_eq!((declined.reason(), declined.said()), (Kind::Declined, None));
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (201, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (404, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Missing);
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(404, "{}"), (405, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
    let (_, found) = asked(gitlab().dequeue(5).unwrap(), &[(406, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn a_flow_started_again_asks_from_the_start() {
    let mut flow = gitlab().dequeue(5).unwrap();
    flow.start();
    flow.answer(response(404, &[], "{}")).unwrap();
    assert!(shown(&flow.start()).0.ends_with("/cancel_auto_merge"));
    let mut flow = github().enqueue(5, HEAD).unwrap();
    flow.start();
    flow.answer(response(200, &[], NODE)).unwrap();
    assert!(shown(&flow.start()).0.ends_with("/pulls/5"));
}

#[test]
fn a_queue_the_forge_has_not_or_a_name_it_cannot_take_is_refused() {
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        forgejo.enqueue(5, HEAD).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(forgejo.dequeue(5).unwrap_err().reason(), Kind::Unsupported);
    for head in ["main", &HEAD[1..], &HEAD.to_uppercase()] {
        assert_eq!(
            github().enqueue(5, head).unwrap_err().reason(),
            Kind::BadName
        );
    }
    assert!(github().enqueue(5, &"a".repeat(64)).is_ok());
    let past = MOST_NUMBER + 1;
    assert_eq!(
        github().enqueue(past, HEAD).unwrap_err().reason(),
        Kind::BadName
    );
    assert_eq!(gitlab().dequeue(past).unwrap_err().reason(), Kind::BadName);
}

#[test]
fn a_flow_given_the_pull_request_s_id_sends_github_its_mutation_at_once() {
    let (urls, found) = asked(
        github().enqueue(5, HEAD).unwrap().with_node("PR_kw"),
        &[(200, QUEUED)],
    );
    assert_eq!(urls, ["POST https://api.github.com/graphql"]);
    found.unwrap();
    let mut flow = github().dequeue(5).unwrap().with_node("PR_kw");
    assert_eq!(
        shown(&flow.start()).1,
        json!({ "query": DEQUEUE, "variables": { "id": "PR_kw" } })
    );
    assert_eq!(
        shown(&flow.start()).0,
        "https://api.github.com/graphql",
        "started again, it sends the mutation again"
    );
    let (urls, found) = asked(
        gitlab().enqueue(5, HEAD).unwrap().with_node("PR_kw"),
        &[(201, "[]")],
    );
    assert_eq!(urls.len(), 1);
    assert!(!urls[0].contains("graphql"));
    found.unwrap();
}

#[test]
fn a_pull_request_not_there_is_missing_with_what_the_forge_said() {
    let (_, found) = asked(
        github().enqueue(5, HEAD).unwrap(),
        &[(404, r#"{"message": "Not Found"}"#)],
    );
    let missing = found.unwrap_err();
    assert_eq!(missing.reason(), Kind::Missing);
    assert_eq!(missing.said().map(Quoted::as_str), Some("Not Found"));
}
