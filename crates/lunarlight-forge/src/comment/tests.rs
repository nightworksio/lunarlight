use super::*;
use crate::api::Api;
use crate::testing::{answered, shown};
use lunarlight_http::Flow;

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
    let comment = answered(github.comment_on_issue(5, "Thanks").unwrap(), 201, hub).unwrap();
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
    let comment = answered(gitlab.comment_on_pull(5, "Thanks").unwrap(), 201, note).unwrap();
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
    let error = answered(
        github.comment_on_issue(5, "x").unwrap(),
        403,
        r#"{"message":"Resource not accessible by integration"}"#,
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Forbidden);
}

#[test]
fn the_comments_are_listed_oldest_first_where_each_forge_keeps_them() {
    let url = |api: Api, on: On| {
        let repository = api.repository("a/b").unwrap();
        shown(&repository.comments(on).unwrap().start()).0
    };
    assert_eq!(
        url(Api::github(), On::Pull(5)),
        "https://api.github.com/repos/a/b/issues/5/comments?per_page=100"
    );
    assert_eq!(
        url(Api::gitlab(), On::Issue(5)),
        "https://gitlab.com/api/v4/projects/a%2Fb/issues/5/notes?sort=asc&order_by=created_at&per_page=100"
    );
    assert_eq!(
        url(Api::gitlab(), On::Pull(5)),
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/notes?sort=asc&order_by=created_at&per_page=100"
    );
    assert_eq!(
        url(Api::codeberg(), On::Issue(5)),
        "https://codeberg.org/api/v1/repos/a/b/issues/5/comments"
    );
    let github = Api::github().repository("a/b").unwrap();
    for on in [
        On::Issue(crate::MOST_NUMBER + 1),
        On::Pull(crate::MOST_NUMBER + 1),
    ] {
        assert_eq!(github.comments(on).unwrap_err().reason(), Kind::BadName);
    }
}

#[test]
fn a_gitlab_note_of_what_was_done_is_listed_and_marked() {
    let notes = r#"[
      {"id": 1, "body": "approved this merge request", "author": {"username": "lead", "id": 3},
       "system": true, "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"},
      {"id": 2, "body": "Thanks", "author": {"username": "dev"},
       "created_at": "2026-01-02T00:00:00Z", "updated_at": "2026-01-03T00:00:00Z"}
    ]"#;
    let read = page(Forge::GitLab, "", notes.as_bytes()).unwrap();
    assert_eq!((read.listed, read.end), (2, End::Paged));
    let marked: Vec<_> = read
        .items
        .iter()
        .map(|comment| (comment.id(), comment.system()))
        .collect();
    assert_eq!(marked, [(1, true), (2, false)]);
    assert_eq!(read.items[0].author().and_then(Account::id), Some(3));
    assert_eq!(
        read.items[1].updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
    let forgejo =
        r#"[{"id": 9, "body": "b", "created_at": "2026-01-01T00:00:00Z", "updated_at": null}]"#;
    let read = page(Forge::Forgejo, "", forgejo.as_bytes()).unwrap();
    assert_eq!(read.end, End::Last);
    assert!(!read.items[0].system());
    assert_eq!(read.items[0].updated(), None);
    let bad = r#"[{"id": 9, "created_at": "2026-01-01T00:00:00Z", "updated_at": "then"}]"#;
    assert_eq!(
        page(Forge::GitHub, "", bad.as_bytes())
            .err()
            .map(|e| e.reason()),
        Some(Kind::Malformed)
    );
}
