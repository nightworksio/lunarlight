use lunarlight_http::{Headers, Request, Response};
use lunarlight_secret::withheld::Quoted;
use serde_json::json;

use super::*;
use crate::api::Api;
use lunarlight_http::{Flow, Step};

const GITHUB_PULL: &str = r#"{
  "number": 12, "title": "Add a thing", "body": null, "state": "closed",
  "html_url": "https://github.com/a/b/pull/12",
  "user": {"login": "dependabot[bot]", "type": "Bot"},
  "draft": false, "merged_at": "2026-01-02T00:00:00Z",
  "merged_by": {"login": "octocat", "type": "User"},
  "closed_at": "2026-01-02T00:00:00Z", "created_at": "2026-01-01T00:00:00Z",
  "updated_at": "2026-01-02T00:00:00Z",
  "base": {"ref": "main", "sha": "aaa"}, "head": {"ref": "deps", "sha": "bbb"},
  "labels": [{"name": "dependencies"}]
}"#;

const GITLAB_PULL: &str = r#"{
  "id": 1000, "iid": 4, "title": "Draft: Refactor", "description": "Text", "state": "merged",
  "web_url": "https://gitlab.com/g/p/-/merge_requests/4",
  "author": {"username": "dev"}, "draft": true,
  "merge_user": {"username": "lead"}, "merged_by": {"username": "older"},
  "merged_at": "2026-01-02T00:00:00Z", "closed_at": null,
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z",
  "source_branch": "refactor", "target_branch": "main", "sha": "ccc", "labels": ["x"]
}"#;

fn response(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn shown(request: &Request) -> (String, Value) {
    let body = match request.body.as_slice() {
        [] => Value::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    (request.url.expose().to_string(), body)
}

fn found<F: Flow<Error = Error>>(mut flow: F, answer: Response) -> Result<F::Output, Error> {
    flow.start();
    match flow.answer(answer)? {
        Step::Done(found) => Ok(found),
        Step::Send(request) => panic!("asked for {request}"),
    }
}

#[test]
fn a_pull_request_is_read_as_github_describes_it() {
    let pull = one(Forge::GitHub, GITHUB_PULL.as_bytes()).unwrap().unwrap();
    assert_eq!(pull.number(), 12);
    assert_eq!(pull.title(), "Add a thing");
    assert_eq!(pull.body(), None);
    // GitHub's listing names no `merged`: when it was merged says it.
    assert_eq!(pull.state(), State::Merged);
    assert!(!pull.draft());
    assert!(pull.author().unwrap().bot());
    assert_eq!(pull.base(), Some("main"));
    assert_eq!(pull.head(), Some("deps"));
    assert_eq!(pull.head_sha(), Some("bbb"));
    assert_eq!(pull.merged_by().map(Account::login), Some("octocat"));
    assert_eq!(pull.labels(), ["dependencies"]);
    assert_eq!(pull.url(), "https://github.com/a/b/pull/12");
    assert_eq!(pull.created().to_string(), "2026-01-01T00:00:00Z");
    assert!(pull.updated().is_some() && pull.merged().is_some() && pull.closed().is_some());
}

#[test]
fn a_pull_request_s_state_is_told_by_whether_it_was_merged() {
    for (state, merged, merged_at, read) in [
        ("open", false, "null", State::Open),
        ("closed", true, "null", State::Merged),
        ("closed", false, r#""2026-01-02T00:00:00Z""#, State::Merged),
        ("closed", false, "null", State::Closed),
    ] {
        let body = format!(
            r#"{{"number": 1, "title": "t", "html_url": "u", "state": "{state}", "merged": {merged}, "merged_at": {merged_at}, "created_at": "2026-01-01T00:00:00Z"}}"#
        );
        let pull = one(Forge::Forgejo, body.as_bytes()).unwrap().unwrap();
        assert_eq!(pull.state(), read, "{body}");
        assert_eq!(
            (pull.author(), pull.base(), pull.head_sha()),
            (None, None, None)
        );
    }
    let gone = r#"{"number": 1, "title": "t", "html_url": "u", "state": "gone", "created_at": "2026-01-01T00:00:00Z"}"#;
    assert_eq!(
        one(Forge::GitHub, gone.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
}

#[test]
fn a_forgejo_draft_is_told_by_its_title_as_forgejo_marks_one() {
    for (title, draft) in [
        ("WIP: thing", true),
        ("wip: thing", true),
        ("[WIP] thing", true),
        ("thing WIP:", false),
        ("thing", false),
    ] {
        let body = format!(
            r#"{{"number": 1, "title": "{title}", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z"}}"#
        );
        assert_eq!(
            one(Forge::Forgejo, body.as_bytes())
                .unwrap()
                .unwrap()
                .draft(),
            draft,
            "{title}"
        );
    }
    let github_wip = r#"{"number": 1, "title": "WIP: x", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z"}"#;
    assert!(
        !one(Forge::GitHub, github_wip.as_bytes())
            .unwrap()
            .unwrap()
            .draft()
    );
}

#[test]
fn a_merge_request_is_read_as_gitlab_describes_it() {
    let pull = one(Forge::GitLab, GITLAB_PULL.as_bytes()).unwrap().unwrap();
    assert_eq!(pull.number(), 4);
    assert_eq!(pull.state(), State::Merged);
    assert!(pull.draft());
    assert_eq!(pull.body(), Some("Text"));
    assert_eq!(pull.base(), Some("main"));
    assert_eq!(pull.head(), Some("refactor"));
    assert_eq!(pull.head_sha(), Some("ccc"));
    assert_eq!(pull.merged_by().map(Account::login), Some("lead"));
    assert_eq!(pull.closed(), None);
    let older = GITLAB_PULL.replace(r#""merge_user": {"username": "lead"}, "#, "");
    let pull = one(Forge::GitLab, older.as_bytes()).unwrap().unwrap();
    assert_eq!(pull.merged_by().map(Account::login), Some("older"));
    let wip = GITLAB_PULL.replace(r#""draft": true"#, r#""work_in_progress": true"#);
    assert!(one(Forge::GitLab, wip.as_bytes()).unwrap().unwrap().draft());
    for (state, read) in [
        ("opened", State::Open),
        ("locked", State::Open),
        ("closed", State::Closed),
    ] {
        let body = GITLAB_PULL.replace(r#""state": "merged""#, &format!(r#""state": "{state}""#));
        let (pulls, listed) = page(Forge::GitLab, format!("[{body}]").as_bytes()).unwrap();
        assert_eq!((pulls[0].state(), listed), (read, 1));
    }
    let bad = GITLAB_PULL.replace(r#""state": "merged""#, r#""state": "open""#);
    assert_eq!(
        one(Forge::GitLab, bad.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
    let bad = GITLAB_PULL.replace("2026-01-01T00:00:00Z", "soon");
    assert_eq!(
        one(Forge::GitLab, bad.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
    assert_eq!(
        page(Forge::GitHub, b"{}").unwrap_err().reason(),
        Kind::Malformed
    );
    let (pulls, listed) = page(Forge::GitHub, format!("[{GITHUB_PULL}]").as_bytes()).unwrap();
    assert_eq!((pulls.len(), listed), (1, 1));
}

#[test]
fn pull_requests_are_listed_and_read_where_each_forge_keeps_them() {
    for (api, url, one_url) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/pulls?state=all&sort=updated&direction=desc&per_page=100",
            "https://api.github.com/repos/a/b/pulls/3",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests?state=all&order_by=updated_at&sort=desc&per_page=100",
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/3",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/pulls?state=all&sort=recentupdate&limit=50",
            "https://codeberg.org/api/v1/repos/a/b/pulls/3",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        assert_eq!(shown(&repository.pulls(Which::All).start()).0, url);
        assert_eq!(shown(&repository.pull(3).unwrap().start()).0, one_url);
    }
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        found(github.pull(3).unwrap(), response(404, "")).unwrap(),
        None
    );
    assert!(
        found(github.pull(12).unwrap(), response(200, GITHUB_PULL))
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_pull_request_is_opened_as_each_forge_takes_one() {
    let pull = NewPull::new("Add", "feature", "main").body("Why");
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        shown(&github.open_pull(&pull).unwrap().start()),
        (
            "https://api.github.com/repos/a/b/pulls".to_owned(),
            json!({"title": "Add", "head": "feature", "base": "main", "body": "Why", "draft": false})
        )
    );
    assert_eq!(
        shown(&github.open_pull(&pull.clone().draft()).unwrap().start()).1["draft"],
        json!(true)
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    assert_eq!(
        shown(&gitlab.open_pull(&pull.clone().draft()).unwrap().start()),
        (
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests".to_owned(),
            json!({"title": "Draft: Add", "source_branch": "feature", "target_branch": "main", "description": "Why"})
        )
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        shown(
            &forgejo
                .open_pull(&NewPull::new("Add", "f", "main").draft())
                .unwrap()
                .start()
        )
        .1,
        json!({"title": "WIP: Add", "head": "f", "base": "main"})
    );
    assert_eq!(
        shown(
            &gitlab
                .open_pull(&NewPull::new("Add", "f", "main"))
                .unwrap()
                .start()
        )
        .1["title"],
        json!("Add")
    );
    let opened = found(gitlab.open_pull(&pull).unwrap(), response(201, GITLAB_PULL)).unwrap();
    assert_eq!(opened.number(), 4);
    for blank in [
        NewPull::new(" ", "f", "main"),
        NewPull::new("t", "", "main"),
        NewPull::new("t", "f", "\t"),
    ] {
        assert_eq!(github.open_pull(&blank).unwrap_err().reason(), Kind::Empty);
    }
    let error = found(
        github.open_pull(&pull).unwrap(),
        response(422, r#"{"message":"Validation Failed","errors":[{"message":"A pull request already exists for a:feature."}]}"#),
    )
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (Kind::Answered, Some(422))
    );
    assert_eq!(error.said().map(Quoted::as_str), Some("Validation Failed"));
}
