use lunarlight_testkit::exchange::response;

use super::*;
use crate::api::{Api, Limits};
use crate::testing::{found, shown, split};
use lunarlight_http::Flow;

const GITHUB_ISSUE: &str = r#"{
  "number": 7, "title": "Crash", "body": "It crashes.", "state": "closed",
  "html_url": "https://github.com/a/b/issues/7",
  "user": {"login": "octocat", "type": "User"},
  "state_reason": "completed",
  "labels": [{"name": "bug"}, {"name": "p1"}],
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-03T00:00:00Z",
  "closed_at": "2026-01-02T00:00:00Z"
}"#;

const GITLAB_ISSUE: &str = r#"{
  "id": 900, "iid": 3, "title": "Secret plan", "description": null, "state": "opened",
  "web_url": "https://gitlab.com/g/p/-/issues/3",
  "author": {"username": "project_1_bot_abc"},
  "labels": ["ops"], "confidential": true,
  "created_at": "2026-01-01T10:00:00.081+01:00", "updated_at": null, "closed_at": null
}"#;

#[test]
fn an_issue_is_read_as_github_and_forgejo_describe_it() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let issue = one(forge, GITHUB_ISSUE.as_bytes()).unwrap().unwrap();
        assert_eq!(issue.number(), 7);
        assert_eq!(issue.title(), "Crash");
        assert_eq!(issue.body(), Some("It crashes."));
        assert_eq!(issue.state(), State::Closed);
        assert_eq!(issue.author().map(Account::login), Some("octocat"));
        assert_eq!(issue.labels(), ["bug", "p1"]);
        assert_eq!(issue.url(), "https://github.com/a/b/issues/7");
        assert_eq!(issue.created().to_string(), "2026-01-01T00:00:00Z");
        assert_eq!(
            issue.updated().map(|at| at.to_string()).as_deref(),
            Some("2026-01-03T00:00:00Z")
        );
        assert_eq!(
            issue.closed().map(|at| at.to_string()).as_deref(),
            Some("2026-01-02T00:00:00Z")
        );
        assert!(!issue.confidential());
        assert_eq!(issue.reason(), Some("completed"));
    }
}

#[test]
fn an_issue_is_read_as_gitlab_describes_it() {
    let issue = one(Forge::GitLab, GITLAB_ISSUE.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(issue.number(), 3);
    assert_eq!(issue.body(), None);
    assert_eq!(issue.state(), State::Open);
    assert!(issue.author().unwrap().bot());
    assert_eq!(issue.labels(), ["ops"]);
    assert!(issue.confidential());
    assert_eq!(issue.created().to_string(), "2026-01-01T09:00:00.081Z");
    assert_eq!(
        (issue.updated(), issue.closed(), issue.reason()),
        (None, None, None)
    );
}

#[test]
fn a_pull_request_among_issues_is_left_out_but_counted() {
    let page_text = format!(
        r#"[{GITHUB_ISSUE}, {{"number": 8, "title": "PR", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z", "pull_request": {{"url": "x"}}}}]"#
    );
    let (issues, listed, stamps) = split(page(Forge::GitHub, page_text.as_bytes()).unwrap());
    assert_eq!(issues.len(), 1);
    assert_eq!(listed, 2);
    // The pull request is weighed all the same, by when it was made where
    // it says no change.
    assert_eq!(
        stamps.last(),
        Some(&("8".to_owned(), Some("2026-01-01T00:00:00Z".to_owned())))
    );
    let pull = r#"{"number": 8, "title": "PR", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z", "pull_request": null}"#;
    assert!(one(Forge::Forgejo, pull.as_bytes()).unwrap().is_some());
    let pull = pull.replace("null", "{}");
    assert_eq!(one(Forge::Forgejo, pull.as_bytes()).unwrap(), None);
    let (issues, listed, stamps) =
        split(page(Forge::GitLab, format!("[{GITLAB_ISSUE}]").as_bytes()).unwrap());
    assert_eq!((issues.len(), listed), (1, 1));
    let made = issues[0].created().to_string();
    assert_eq!(issues[0].updated(), None);
    assert_eq!(stamps, [(issues[0].number().to_string(), Some(made))]);
}

#[test]
fn an_issue_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_ISSUE.replace(r#""state": "closed""#, r#""state": "opened""#),
        ),
        (
            Forge::GitLab,
            GITLAB_ISSUE.replace(r#""state": "opened""#, r#""state": "open""#),
        ),
        (
            Forge::GitHub,
            GITHUB_ISSUE.replace("2026-01-01T00:00:00Z", "yesterday"),
        ),
        (
            Forge::GitLab,
            GITLAB_ISSUE.replace("2026-01-01T10:00:00.081+01:00", ""),
        ),
        (Forge::GitHub, r#"{"number": 1}"#.to_owned()),
        (Forge::GitLab, "[]".to_owned()),
    ] {
        assert_eq!(
            one(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
    assert_eq!(
        page(Forge::GitHub, b"{}").unwrap_err().reason(),
        Kind::Malformed
    );
    let bad = format!("[{}]", GITLAB_ISSUE.replace("opened", "locked"));
    assert_eq!(
        page(Forge::GitLab, bad.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
    let bad = format!("[{}]", GITHUB_ISSUE.replace("closed\"", "gone\""));
    assert_eq!(
        page(Forge::Forgejo, bad.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
}

#[test]
fn issues_are_listed_as_each_forge_takes_the_query() {
    let limits = Limits::default().page(30);
    for (api, which, url) in [
        (
            Api::github(),
            Which::Open,
            "https://api.github.com/repos/a/b/issues?state=open&sort=updated&direction=desc&per_page=30",
        ),
        (
            Api::gitlab(),
            Which::Open,
            "https://gitlab.com/api/v4/projects/a%2Fb/issues?state=opened&order_by=updated_at&sort=desc&per_page=30",
        ),
        (
            Api::codeberg(),
            Which::All,
            "https://codeberg.org/api/v1/repos/a/b/issues?state=all&type=issues&limit=30",
        ),
    ] {
        let repository = api.limits(limits).repository("a/b").unwrap();
        assert_eq!(shown(&repository.issues(which).start()).0, url);
    }
    let at: Timestamp = "2026-02-03T04:05:06Z".parse().unwrap();
    let github = Api::github().repository("a/b").unwrap();
    assert!(
        shown(&github.issues(Which::All).since(at).start())
            .0
            .ends_with("&per_page=100&since=2026-02-03T04:05:06Z")
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    assert!(
        shown(&gitlab.issues(Which::All).since(at).start())
            .0
            .ends_with("&updated_after=2026-02-03T04:05:06Z")
    );
}

#[test]
fn a_listing_without_confidential_issues_asks_gitlab_and_is_as_it_was_elsewhere() {
    let at: Timestamp = "2026-02-03T04:05:06Z".parse().unwrap();
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let asked = shown(
        &gitlab
            .issues(Which::Open)
            .without_confidential()
            .since(at)
            .start(),
    )
    .0;
    assert_eq!(
        asked,
        "https://gitlab.com/api/v4/projects/a%2Fb/issues?state=opened&order_by=updated_at\
         &sort=desc&per_page=100&confidential=false&updated_after=2026-02-03T04:05:06Z"
    );
    for api in [Api::github(), Api::codeberg()] {
        let repository = api.repository("a/b").unwrap();
        let without = shown(&repository.issues(Which::All).without_confidential().start());
        assert_eq!(without, shown(&repository.issues(Which::All).start()));
    }
}

#[test]
fn one_issue_is_read_or_nothing_where_there_is_none() {
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        shown(&github.issue(7).unwrap().start()).0,
        "https://api.github.com/repos/a/b/issues/7"
    );
    let issue = found(github.issue(7).unwrap(), response(200, &[], GITHUB_ISSUE)).unwrap();
    assert_eq!(issue.map(|issue| issue.number()), Some(7));
    assert_eq!(
        found(github.issue(7).unwrap(), response(404, &[], "")).unwrap(),
        None
    );
    let error = found(github.issue(7).unwrap(), response(401, &[], "")).unwrap_err();
    assert_eq!(error.reason(), Kind::Unauthorized);
}

#[test]
fn an_issue_is_opened_as_each_forge_takes_one() {
    let issue = NewIssue::new("Crash")
        .body("It crashes.")
        .labels(["bug", "p1"]);
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        shown(&github.open_issue(&issue).unwrap().start()),
        (
            "https://api.github.com/repos/a/b/issues".to_owned(),
            serde_json::json!({"body": "It crashes.", "labels": ["bug", "p1"], "title": "Crash"})
        )
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    assert_eq!(
        shown(&gitlab.open_issue(&issue).unwrap().start()).1,
        serde_json::json!({"description": "It crashes.", "labels": "bug,p1", "title": "Crash"})
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        shown(&forgejo.open_issue(&NewIssue::new("Crash")).unwrap().start()).1,
        serde_json::json!({"title": "Crash"})
    );
    let by_id = NewIssue::new("Crash")
        .body("It crashes.")
        .label_ids([3, 14]);
    assert_eq!(
        shown(&forgejo.open_issue(&by_id).unwrap().start()),
        (
            "https://codeberg.org/api/v1/repos/a/b/issues".to_owned(),
            serde_json::json!({"body": "It crashes.", "labels": [3, 14], "title": "Crash"})
        )
    );
    let opened = found(
        github.open_issue(&issue).unwrap(),
        response(201, &[], GITHUB_ISSUE),
    )
    .unwrap();
    assert_eq!(opened.number(), 7);
}

#[test]
fn an_issue_the_forge_cannot_take_is_refused_before_it_is_sent() {
    let labelled = NewIssue::new("t").labels(["bug"]);
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        forgejo.open_issue(&labelled).unwrap_err().reason(),
        Kind::Unsupported
    );
    let by_id = NewIssue::new("t").label_ids([3]);
    for api in [Api::github(), Api::gitlab()] {
        let repository = api.repository("a/b").unwrap();
        assert_eq!(
            repository.open_issue(&by_id).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let comma = NewIssue::new("t").labels(["a,b"]);
    assert_eq!(
        gitlab.open_issue(&comma).unwrap_err().reason(),
        Kind::Unsupported
    );
    for blank in ["", " \n"] {
        assert_eq!(
            gitlab
                .open_issue(&NewIssue::new(blank))
                .unwrap_err()
                .reason(),
            Kind::Empty
        );
    }
}

#[test]
fn a_pull_request_answered_where_an_issue_was_opened_is_refused() {
    let github = Api::github().repository("a/b").unwrap();
    let pull = r#"{"number": 8, "title": "PR", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z", "pull_request": {}}"#;
    let error = found(
        github.open_issue(&NewIssue::new("t")).unwrap(),
        response(201, &[], pull),
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Malformed);
}

#[test]
fn an_issue_names_the_repository_it_is_in_where_the_forge_does() {
    let issue = one(Forge::GitHub, GITHUB_ISSUE.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(issue.project(), None);
    let named = GITHUB_ISSUE.replace(
        r#""number": 7,"#,
        r#""number": 7, "repository": {"id": 1, "full_name": "a/b"},"#,
    );
    let issue = one(Forge::Forgejo, named.as_bytes()).unwrap().unwrap();
    assert_eq!(issue.project(), Some("a/b"));
    let issue = one(Forge::GitLab, GITLAB_ISSUE.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(issue.project(), None);
    let referenced = GITLAB_ISSUE.replace(
        r#""iid": 3,"#,
        r##""iid": 3, "references": {"short": "#3", "full": "g/sub/p#3"},"##,
    );
    let issue = one(Forge::GitLab, referenced.as_bytes()).unwrap().unwrap();
    assert_eq!(issue.project(), Some("g/sub/p"));
    let unreferenced =
        GITLAB_ISSUE.replace(r#""iid": 3,"#, r#""iid": 3, "references": {"full": "p"},"#);
    let issue = one(Forge::GitLab, unreferenced.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(issue.project(), None);
}

/// The milestone `body` answers to `repository`'s read of the milestone
/// `number`.
fn milestone(repository: &Repository, number: u64, body: &str) -> Milestone {
    crate::testing::answered(repository.milestone(number).unwrap(), 200, body)
        .unwrap()
        .unwrap()
}

#[test]
fn issues_in_a_milestone_are_asked_as_each_forge_names_it() {
    let github = Api::github().repository("a/b").unwrap();
    let one_zero = milestone(
        &github,
        3,
        r#"{"number": 3, "title": "1.0 beta", "state": "open"}"#,
    );
    assert!(
        shown(&github.issues(Which::Open).in_milestone(&one_zero).start())
            .0
            .ends_with("&per_page=100&milestone=3")
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let titled = milestone(
        &gitlab,
        3,
        r#"[{"id": 12, "iid": 3, "title": "1.0 beta&rc", "state": "active"}]"#,
    );
    assert!(
        shown(&gitlab.issues(Which::Open).in_milestone(&titled).start())
            .0
            .ends_with("&per_page=100&milestone=1.0+beta%26rc")
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let numbered = milestone(&forgejo, 7, r#"{"id": 7, "title": "1.0", "state": "open"}"#);
    assert!(
        shown(&forgejo.issues(Which::Open).in_milestone(&numbered).start())
            .0
            .ends_with("&limit=50&milestones=7")
    );
}

#[test]
fn a_gitlab_group_lists_the_issues_of_its_projects() {
    let group = Api::gitlab().organization("g/sub").unwrap();
    assert_eq!(
        shown(&group.issues(Which::Open).unwrap().start()).0,
        "https://gitlab.com/api/v4/groups/g%2Fsub/issues?state=opened&order_by=updated_at\
         &sort=desc&per_page=100"
    );
    let referenced = GITLAB_ISSUE.replace(
        r#""iid": 3,"#,
        r#""iid": 3, "references": {"full": "g/sub/p#3"},"#,
    );
    let listed = found(
        group.issues(Which::All).unwrap(),
        response(200, &[], format!("[{referenced}]")),
    )
    .unwrap()
    .unwrap();
    assert_eq!(listed.items()[0].project(), Some("g/sub/p"));
    for owner in [
        Api::gitlab().user("root").unwrap(),
        Api::github().organization("acme").unwrap(),
        Api::codeberg().organization("acme").unwrap(),
    ] {
        assert_eq!(
            owner.issues(Which::All).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}
