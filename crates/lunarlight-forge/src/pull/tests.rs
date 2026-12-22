use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::testing::{found, shown, split};
use lunarlight_http::Flow;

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
        let (pulls, listed, _) =
            split(page(Forge::GitLab, format!("[{body}]").as_bytes()).unwrap());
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
    let (pulls, listed, stamps) =
        split(page(Forge::GitHub, format!("[{GITHUB_PULL}]").as_bytes()).unwrap());
    assert_eq!((pulls.len(), listed), (1, 1));
    let changed = pulls[0].updated().map(|at| at.to_string());
    assert_eq!(stamps, [(pulls[0].number().to_string(), changed)]);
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
        found(github.pull(3).unwrap(), response(404, &[], "")).unwrap(),
        None
    );
    assert!(
        found(github.pull(12).unwrap(), response(200, &[], GITHUB_PULL))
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
    let opened = found(
        gitlab.open_pull(&pull).unwrap(),
        response(201, &[], GITLAB_PULL),
    )
    .unwrap();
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
        response(422, &[], r#"{"message":"Validation Failed","errors":[{"message":"A pull request already exists for a:feature."}]}"#),
    )
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (Kind::Answered, Some(422))
    );
    assert_eq!(error.said().map(Quoted::as_str), Some("Validation Failed"));
}

#[test]
fn pull_requests_into_one_base_are_asked_of_each_forge_as_it_can() {
    let url = |api: Api, which: Which| {
        let repository = api.repository("a/b").unwrap();
        shown(&repository.pulls_into(which, "release/1 x").unwrap().start()).0
    };
    assert_eq!(
        url(Api::github(), Which::Open),
        "https://api.github.com/repos/a/b/pulls?state=open&base=release%2F1+x&sort=updated&direction=desc&per_page=100"
    );
    assert_eq!(
        url(Api::gitlab(), Which::All),
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests?state=all&target_branch=release%2F1+x&order_by=updated_at&sort=desc&per_page=100"
    );
    assert_eq!(
        url(Api::codeberg(), Which::Open),
        "https://codeberg.org/api/v1/repos/a/b/pulls?state=open&sort=recentupdate&limit=50"
    );
    let github = Api::github().repository("a/b").unwrap();
    let long = "b".repeat(crate::MOST_NAME + 1);
    for base in ["", long.as_str()] {
        let refused = github.pulls_into(Which::Open, base).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
    }
}

#[test]
fn forgejo_s_pull_requests_into_another_base_are_weighed_and_passed_over() {
    let body = r#"[
      {"number": 2, "title": "t", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z",
       "updated_at": "2026-01-03T00:00:00Z", "base": {"ref": "main"}},
      {"number": 1, "title": "t", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z",
       "base": {"ref": "dev"}},
      {"number": 3, "title": "t", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z"}
    ]"#;
    let (items, listed, stamps) =
        split(into_base(Forge::Forgejo, "main", body.as_bytes()).unwrap());
    let numbers: Vec<_> = items.iter().map(PullRequest::number).collect();
    assert_eq!((numbers, listed), (vec![2], 3));
    assert_eq!(
        stamps[..2],
        [
            ("2".to_owned(), Some("2026-01-03T00:00:00Z".to_owned())),
            ("1".to_owned(), Some("2026-01-01T00:00:00Z".to_owned()))
        ]
    );
    assert_eq!(
        into_base(Forge::Forgejo, "main", b"{}")
            .unwrap_err()
            .reason(),
        Kind::Malformed
    );
}

#[test]
fn pull_requests_from_one_head_are_asked_of_each_forge_as_it_can() {
    let url = |api: Api, which: Which| {
        let repository = api.repository("a.b/c").unwrap();
        shown(&repository.pulls_from(which, "feature/1 x").unwrap().start()).0
    };
    assert_eq!(
        url(Api::github(), Which::Open),
        "https://api.github.com/repos/a.b/c/pulls?state=open&head=a.b:feature%2F1+x&sort=updated&direction=desc&per_page=100"
    );
    assert_eq!(
        url(Api::gitlab(), Which::All),
        "https://gitlab.com/api/v4/projects/a.b%2Fc/merge_requests?state=all&source_branch=feature%2F1+x&order_by=updated_at&sort=desc&per_page=100"
    );
    assert_eq!(
        url(Api::codeberg(), Which::Open),
        "https://codeberg.org/api/v1/repos/a.b/c/pulls?state=open&sort=recentupdate&limit=50"
    );
    let github = Api::github().repository("a/b").unwrap();
    let long = "b".repeat(crate::MOST_NAME + 1);
    for head in ["", long.as_str()] {
        let refused = github.pulls_from(Which::Open, head).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
    }
}

#[test]
fn a_pull_request_from_another_head_or_a_fork_is_weighed_and_passed_over() {
    let pull = |number: u64, head: &str, from: &str| {
        format!(
            r#"{{"number": {number}, "title": "t", "html_url": "u", "state": "open",
              "created_at": "2026-01-01T00:00:00Z", "base": {{"ref": "main", "repo": {{"full_name": "a/b"}}}},
              "head": {{"ref": "{head}", "repo": {{"full_name": "{from}"}}}}}}"#
        )
    };
    let body = format!(
        "[{}, {}, {}, {}]",
        pull(4, "x", "A/B"),
        pull(3, "y", "a/b"),
        pull(2, "x", "c/b"),
        r#"{"number": 1, "title": "t", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z", "head": {"ref": "x"}}"#
    );
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let (items, listed, _) = split(from_head(forge, "x", body.as_bytes()).unwrap());
        let numbers: Vec<_> = items.iter().map(PullRequest::number).collect();
        assert_eq!((numbers, listed), (vec![4, 1], 4));
    }
    let lab = r#"[
      {"iid": 2, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z",
       "source_branch": "x", "target_branch": "main", "source_project_id": 7, "target_project_id": 8},
      {"iid": 1, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z",
       "source_branch": "x", "target_branch": "main", "source_project_id": 8, "target_project_id": 8}
    ]"#;
    let (items, _, _) = split(from_head(Forge::GitLab, "x", lab.as_bytes()).unwrap());
    assert_eq!(
        items.iter().map(PullRequest::number).collect::<Vec<_>>(),
        [1]
    );
}

#[test]
fn a_pull_request_is_edited_and_closed_as_each_forge_takes_it() {
    let asked = |api: Api, flow: fn(&Repository) -> Result<Create<PullRequest>, Error>| {
        let repository = api.repository("a/b").unwrap();
        let request = flow(&repository).unwrap().start();
        let (url, body) = shown(&request);
        (request.method, url, body)
    };
    let edit = PullEdit::new().title("T").body("").base("dev");
    let edited = |repository: &Repository| {
        repository.edit_pull(5, &PullEdit::new().title("T").body("").base("dev"))
    };
    assert_eq!(
        asked(Api::github(), edited),
        (
            Method::Patch,
            "https://api.github.com/repos/a/b/pulls/5".to_owned(),
            json!({ "title": "T", "body": "", "base": "dev" })
        )
    );
    assert_eq!(
        asked(Api::gitlab(), edited),
        (
            Method::Put,
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5".to_owned(),
            json!({ "title": "T", "description": "", "target_branch": "dev" })
        )
    );
    let closed = |repository: &Repository| repository.close_pull(5);
    assert_eq!(
        asked(Api::codeberg(), closed).2,
        json!({ "state": "closed" })
    );
    assert_eq!(
        asked(Api::gitlab(), closed).2,
        json!({ "state_event": "close" })
    );
    let github = Api::github().repository("a/b").unwrap();
    let body_alone = github
        .edit_pull(5, &PullEdit::new().body("b"))
        .unwrap()
        .start();
    assert_eq!(shown(&body_alone).1, json!({ "body": "b" }));
    for nothing in [
        PullEdit::new(),
        PullEdit::new().title(" "),
        PullEdit::new().base(""),
        edit.clone().base("\t"),
    ] {
        let refused = github.edit_pull(5, &nothing).unwrap_err();
        assert_eq!(refused.reason(), Kind::Empty, "{nothing:?}");
    }
    let past = crate::MOST_NUMBER + 1;
    assert_eq!(
        github.edit_pull(past, &edit).unwrap_err().reason(),
        Kind::BadName
    );
    assert_eq!(github.close_pull(past).unwrap_err().reason(), Kind::BadName);
    let answered = found(
        github.close_pull(12).unwrap(),
        response(200, &[], GITHUB_PULL),
    );
    assert_eq!(answered.unwrap().number(), 12);
}
