use lunarlight_http::Flow;

use super::*;
use crate::api::Api;
use crate::pull::one;
use crate::testing::shown;

fn url(api: &Api, on: On) -> String {
    let repository = api.repository("a/b").unwrap();
    shown(&repository.label_events(on).unwrap().start()).0
}

#[test]
fn label_events_are_asked_where_each_forge_keeps_them() {
    assert_eq!(
        url(&Api::github(), On::Pull(5)),
        "https://api.github.com/repos/a/b/issues/5/events?per_page=100"
    );
    assert_eq!(
        url(&Api::gitlab(), On::Issue(5)),
        "https://gitlab.com/api/v4/projects/a%2Fb/issues/5/resource_label_events?per_page=100"
    );
    assert_eq!(
        url(&Api::gitlab(), On::Pull(5)),
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/resource_label_events?per_page=100"
    );
    assert_eq!(
        url(&Api::codeberg(), On::Pull(5)),
        "https://codeberg.org/api/v1/repos/a/b/issues/5/timeline?limit=50"
    );
    let github = Api::github().repository("a/b").unwrap();
    for on in [
        On::Issue(crate::MOST_NUMBER + 1),
        On::Pull(crate::MOST_NUMBER + 1),
    ] {
        assert_eq!(github.label_events(on).unwrap_err().reason(), Kind::BadName);
    }
}

/// A label event, as `(id, login, label, added)`.
type Labelled = (u64, Option<String>, String, bool);

/// Each label event read, and how many events the page listed.
fn read(forge: Forge, body: &str) -> (Vec<Labelled>, usize) {
    let (events, listed) = labels(forge, body.as_bytes()).unwrap();
    let events = events
        .into_iter()
        .map(|event| {
            let login = event.actor().map(|actor| actor.login().to_owned());
            (event.id(), login, event.label().to_owned(), event.added())
        })
        .collect();
    (events, listed)
}

#[test]
fn a_label_event_is_read_and_every_other_event_passed_over() {
    let github = r#"[
      {"id": 1, "event": "labeled", "actor": {"login": "a", "id": 4}, "created_at": "2026-01-01T00:00:00Z", "label": {"name": "ready", "color": "fff"}},
      {"id": 2, "event": "closed", "actor": null, "created_at": "2026-01-01T00:00:00Z"},
      {"id": 3, "event": "unlabeled", "actor": null, "created_at": "2026-01-02T00:00:00Z", "label": {"name": "ready"}},
      {"id": 4, "event": "labeled", "created_at": "2026-01-02T00:00:00Z", "label": null}
    ]"#;
    assert_eq!(
        read(Forge::GitHub, github),
        (
            vec![
                (1, Some("a".to_owned()), "ready".to_owned(), true),
                (3, None, "ready".to_owned(), false)
            ],
            4
        )
    );
    let (events, _) = labels(Forge::GitHub, github.as_bytes()).unwrap();
    assert_eq!(events[0].actor().and_then(Account::id), Some(4));
    assert_eq!(events[1].at().to_string(), "2026-01-02T00:00:00Z");
    let gitlab = r#"[
      {"id": 7, "user": {"username": "b"}, "created_at": "2026-01-01T00:00:00Z", "label": {"name": "x"}, "action": "add"},
      {"id": 8, "user": null, "created_at": "2026-01-01T00:00:00Z", "label": {"name": "x"}, "action": "remove"},
      {"id": 9, "user": null, "created_at": "2026-01-01T00:00:00Z", "label": null, "action": "add"},
      {"id": 10, "user": null, "created_at": "2026-01-01T00:00:00Z", "label": {"name": "x"}, "action": "moved"}
    ]"#;
    assert_eq!(
        read(Forge::GitLab, gitlab),
        (
            vec![
                (7, Some("b".to_owned()), "x".to_owned(), true),
                (8, None, "x".to_owned(), false)
            ],
            4
        )
    );
    let forgejo = r#"[
      {"id": 11, "type": "label", "user": {"login": "c"}, "created_at": "2026-01-01T00:00:00Z", "body": "1", "label": {"name": "y"}},
      {"id": 12, "type": "label", "user": null, "created_at": "2026-01-01T00:00:00Z", "body": "", "label": {"name": "y"}},
      {"id": 13, "type": "comment", "user": null, "created_at": "2026-01-01T00:00:00Z", "body": "1", "label": null},
      {"id": 14, "type": "label", "user": null, "created_at": "2026-01-01T00:00:00Z", "body": null, "label": null}
    ]"#;
    assert_eq!(
        read(Forge::Forgejo, forgejo),
        (
            vec![
                (11, Some("c".to_owned()), "y".to_owned(), true),
                (12, None, "y".to_owned(), false)
            ],
            4
        )
    );
    let late = r#"[{"id": 1, "event": "labeled", "created_at": "then", "label": {"name": "r"}}]"#;
    assert_eq!(
        labels(Forge::GitHub, late.as_bytes()).unwrap_err().reason(),
        Kind::Malformed
    );
}

/// A GitHub pull request from the fork `f/b`, its head branch `fix`.
const FORKED: &str = r#"{"number": 5, "title": "t", "html_url": "u", "state": "open",
  "created_at": "2026-01-01T00:00:00Z",
  "head": {"ref": "fix/one", "sha": "b", "repo": {"full_name": "f/b"}}}"#;

fn pull(forge: Forge, body: &str) -> PullRequest {
    one(forge, body.as_bytes()).unwrap().unwrap()
}

#[test]
fn pushes_are_asked_where_each_forge_keeps_them() {
    let github = Api::github().repository("a/b").unwrap();
    let forked = pull(Forge::GitHub, FORKED);
    assert_eq!(
        shown(&github.pushes(&forked).unwrap().start()).0,
        "https://api.github.com/repos/f/b/activity?ref=refs%2Fheads%2Ffix%2Fone&direction=desc&per_page=100"
    );
    let long = FORKED.replace("fix/one", &"b".repeat(crate::MOST_NAME));
    let long = pull(Forge::GitHub, &long);
    assert_eq!(github.pushes(&long).unwrap_err().reason(), Kind::BadName);
    for gone in [
        FORKED.replace(r#", "repo": {"full_name": "f/b"}"#, ""),
        r#"{"number": 5, "title": "t", "html_url": "u", "state": "open", "created_at": "2026-01-01T00:00:00Z"}"#.to_owned(),
    ] {
        let gone = pull(Forge::GitHub, &gone);
        assert_eq!(github.pushes(&gone).unwrap_err().reason(), Kind::Missing);
    }
    let elsewhere = pull(Forge::GitHub, &FORKED.replace("f/b", "f/b/c"));
    assert_eq!(
        github.pushes(&elsewhere).unwrap_err().reason(),
        Kind::BadRepository
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let merge = r#"{"iid": 6, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z"}"#;
    assert_eq!(
        shown(&gitlab.pushes(&pull(Forge::GitLab, merge)).unwrap().start()).0,
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/6/versions?per_page=100"
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        shown(
            &forgejo
                .pushes(&pull(Forge::Forgejo, FORKED))
                .unwrap()
                .start()
        )
        .0,
        "https://codeberg.org/api/v1/repos/a/b/issues/5/timeline?limit=50"
    );
}

/// Each push read, as `(before, after, forced, login)`.
type Read = (Option<String>, Option<String>, Option<bool>, Option<String>);

fn pushed(forge: Forge, body: &str) -> (Vec<Read>, usize) {
    let (read, listed) = pushes(forge, body.as_bytes()).unwrap();
    let read = read
        .into_iter()
        .map(|push| {
            (
                push.before().map(str::to_owned),
                push.after().map(str::to_owned),
                push.forced(),
                push.actor().map(|actor| actor.login().to_owned()),
            )
        })
        .collect();
    (read, listed)
}

fn some(text: &str) -> Option<String> {
    text.parse().ok()
}

#[test]
fn a_push_is_read_as_each_forge_records_it() {
    let github = r#"[
      {"id": 1, "before": "b1", "after": "a1", "timestamp": "2026-01-03T00:00:00Z", "activity_type": "force_push", "actor": {"login": "x"}},
      {"id": 2, "before": "a0", "after": "b1", "timestamp": "2026-01-02T00:00:00Z", "activity_type": "branch_deletion"},
      {"id": 3, "before": "0000000000000000000000000000000000000000", "after": "a0", "timestamp": "2026-01-01T00:00:00Z", "activity_type": "branch_creation"}
    ]"#;
    assert_eq!(
        pushed(Forge::GitHub, github),
        (
            vec![
                (some("b1"), some("a1"), Some(true), some("x")),
                (None, some("a0"), Some(false), None)
            ],
            3
        )
    );
    let (read, _) = pushes(Forge::GitHub, github.as_bytes()).unwrap();
    assert_eq!(read[0].at().to_string(), "2026-01-03T00:00:00Z");
    let gitlab = r#"[
      {"id": 2, "head_commit_sha": "h2", "created_at": "2026-01-02T00:00:00Z"},
      {"id": 1, "head_commit_sha": "h1", "created_at": "2026-01-01T00:00:00Z"}
    ]"#;
    assert_eq!(
        pushed(Forge::GitLab, gitlab),
        (
            vec![
                (None, some("h2"), None, None),
                (None, some("h1"), None, None)
            ],
            2
        )
    );
    let forgejo = r#"[
      {"id": 1, "type": "pull_push", "user": {"login": "y"}, "created_at": "2026-01-01T00:00:00Z", "body": "{\"is_force_push\": false, \"commit_ids\": [\"c1\", \"c2\"]}"},
      {"id": 2, "type": "comment", "user": null, "created_at": "2026-01-01T00:00:00Z", "body": "hi"},
      {"id": 3, "type": "pull_push", "user": null, "created_at": "2026-01-02T00:00:00Z", "body": "{\"is_force_push\": true, \"commit_ids\": [\"c2\", \"c3\"]}"},
      {"id": 4, "type": "pull_push", "user": null, "created_at": "2026-01-03T00:00:00Z", "body": "{}"}
    ]"#;
    assert_eq!(
        pushed(Forge::Forgejo, forgejo),
        (
            vec![
                (None, some("c2"), Some(false), some("y")),
                (some("c2"), some("c3"), Some(true), None),
                (None, None, Some(false), None)
            ],
            4
        )
    );
    for (forge, body) in [
        (
            Forge::Forgejo,
            r#"[{"id": 1, "type": "pull_push", "created_at": "2026-01-01T00:00:00Z", "body": "not json"}]"#,
        ),
        (
            Forge::Forgejo,
            r#"[{"id": 1, "type": "pull_push", "created_at": "2026-01-01T00:00:00Z", "body": null}]"#,
        ),
        (
            Forge::GitLab,
            r#"[{"head_commit_sha": "h", "created_at": "then"}]"#,
        ),
    ] {
        assert_eq!(
            pushes(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
}
