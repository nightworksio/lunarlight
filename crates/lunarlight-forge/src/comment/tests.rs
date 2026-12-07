use lunarlight_http::{Headers, Request, Response};

use super::*;
use crate::api::Api;
use lunarlight_http::{Flow, Step};

fn shown(request: &Request) -> (String, Value) {
    (
        request.url.expose().to_string(),
        serde_json::from_slice(&request.body).unwrap(),
    )
}

fn found<F: Flow<Error = Error>>(mut flow: F, status: u16, body: &str) -> Result<F::Output, Error> {
    flow.start();
    match flow.answer(Response::new(status, Headers::new(), body))? {
        Step::Done(found) => Ok(found),
        Step::Send(request) => panic!("asked for {request}"),
    }
}

#[test]
fn a_comment_is_written_where_each_forge_keeps_them() {
    let body = Value::Object(Map::from_iter([("body".to_owned(), Value::from("Thanks"))]));
    for (api, issue, pull) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/issues/5/comments",
            "https://api.github.com/repos/a/b/issues/5/comments",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/issues/5/notes",
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/notes",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/issues/5/comments",
            "https://codeberg.org/api/v1/repos/a/b/issues/5/comments",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let on_issue = repository.comment_on_issue(5, "Thanks").unwrap().start();
        assert_eq!(shown(&on_issue), (issue.to_owned(), body.clone()));
        let on_pull = repository.comment_on_pull(5, "Thanks").unwrap().start();
        assert_eq!(shown(&on_pull), (pull.to_owned(), body.clone()));
        for blank in ["", "  "] {
            assert_eq!(
                repository.comment_on_issue(5, blank).unwrap_err().reason(),
                Kind::Empty
            );
            assert_eq!(
                repository.comment_on_pull(5, blank).unwrap_err().reason(),
                Kind::Empty
            );
        }
    }
}

#[test]
fn a_comment_is_read_as_each_forge_describes_it() {
    let github = Api::github().repository("a/b").unwrap();
    let hub = r#"{"id": 42, "body": "Thanks", "user": {"login": "octocat"}, "html_url": "https://github.com/a/b/issues/5#issuecomment-42", "created_at": "2026-01-01T00:00:00Z"}"#;
    let comment = found(github.comment_on_issue(5, "Thanks").unwrap(), 201, hub).unwrap();
    assert_eq!(comment.id(), 42);
    assert_eq!(comment.body(), "Thanks");
    assert_eq!(comment.author().map(Account::login), Some("octocat"));
    assert_eq!(
        comment.url(),
        Some("https://github.com/a/b/issues/5#issuecomment-42")
    );
    assert_eq!(comment.created().to_string(), "2026-01-01T00:00:00Z");
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let note = r#"{"id": 7, "body": null, "author": {"username": "root"}, "created_at": "2026-01-01T00:00:00Z"}"#;
    let comment = found(gitlab.comment_on_pull(5, "Thanks").unwrap(), 201, note).unwrap();
    assert_eq!((comment.id(), comment.body(), comment.url()), (7, "", None));
    for (forge, body) in [
        (Forge::GitHub, r#"{"id": 1, "created_at": "then"}"#),
        (Forge::GitLab, r#"{"id": 1, "created_at": "then"}"#),
        (Forge::GitLab, r#"{"created_at": "2026-01-01T00:00:00Z"}"#),
        (Forge::Forgejo, "[]"),
    ] {
        assert_eq!(
            one(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
    let error = found(
        github.comment_on_issue(5, "x").unwrap(),
        403,
        r#"{"message":"Resource not accessible by integration"}"#,
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Forbidden);
}
