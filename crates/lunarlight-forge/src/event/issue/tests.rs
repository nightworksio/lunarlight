use serde_json::{Value, json};

use super::*;
use crate::event::{Delivery, Event, EventKind};

fn read_as(forge: Forge, name: &str, body: &Value) -> Result<IssueEvent, Error> {
    let headers = match forge {
        Forge::GitHub => [("X-GitHub-Event", name)],
        Forge::GitLab => [("X-Gitlab-Event", name)],
        Forge::Forgejo => [("X-Forgejo-Event", name)],
    };
    let delivery = Delivery::from_headers(&lunarlight_http::Headers::received(headers)).unwrap();
    assert_eq!(delivery.kind(), EventKind::Issue);
    match delivery.read(body.to_string().as_bytes())? {
        Event::Issue(event) => Ok(event),
        other => panic!("not an issue: {other:?}"),
    }
}

fn hub_issue(action: &str) -> Value {
    json!({
        "action": action,
        "issue": {
            "number": 5, "title": "It breaks", "body": "Steps", "state": "open",
            "html_url": "https://github.com/a/b/issues/5", "user": {"login": "octocat"},
            "labels": [{"name": "bug"}], "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-02T00:00:00Z", "closed_at": null
        },
        "repository": {"full_name": "a/b"},
        "sender": {"login": "octocat"}
    })
}

fn lab_issue(action: Option<&str>, state: &str) -> Value {
    json!({
        "object_kind": "issue", "event_type": "issue",
        "user": {"username": "root"},
        "project": {"path_with_namespace": "g/p"},
        "object_attributes": {
            "id": 301, "iid": 5, "title": "It breaks", "description": "Steps", "state": state,
            "url": "https://gitlab.com/g/p/-/issues/5", "confidential": false,
            "created_at": "2026-01-01 00:00:00 UTC", "updated_at": "2026-01-02 00:00:00 UTC",
            "closed_at": null, "action": action
        },
        "labels": [{"id": 1, "title": "bug"}]
    })
}

#[test]
fn an_issue_event_s_action_is_read_as_each_forge_names_it() {
    for (forge, said, action) in [
        (Forge::GitHub, "opened", IssueAction::Opened),
        (Forge::GitHub, "edited", IssueAction::Edited),
        (Forge::GitHub, "closed", IssueAction::Closed),
        (Forge::GitHub, "reopened", IssueAction::Reopened),
        (Forge::GitHub, "deleted", IssueAction::Deleted),
        (Forge::GitHub, "labeled", IssueAction::Other),
        (Forge::GitHub, "open", IssueAction::Other),
        (Forge::Forgejo, "opened", IssueAction::Opened),
        (Forge::Forgejo, "edited", IssueAction::Edited),
        (Forge::Forgejo, "closed", IssueAction::Closed),
        (Forge::Forgejo, "reopened", IssueAction::Reopened),
        (Forge::Forgejo, "deleted", IssueAction::Deleted),
        (Forge::Forgejo, "label_updated", IssueAction::Other),
        (Forge::GitLab, "open", IssueAction::Opened),
        (Forge::GitLab, "update", IssueAction::Edited),
        (Forge::GitLab, "close", IssueAction::Closed),
        (Forge::GitLab, "reopen", IssueAction::Reopened),
        (Forge::GitLab, "deleted", IssueAction::Other),
        (Forge::GitLab, "opened", IssueAction::Other),
        (Forge::GitLab, "", IssueAction::Other),
    ] {
        assert_eq!(IssueAction::named(forge, said), action, "{forge:?} {said}");
    }
    let names: Vec<&str> = IssueAction::ALL
        .iter()
        .map(|action| action.name())
        .collect();
    assert_eq!(
        names,
        ["opened", "edited", "closed", "reopened", "deleted", "other"]
    );
}

#[test]
fn a_github_or_forgejo_issue_event_names_its_issue_as_the_api_does() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let event = read_as(forge, "issues", &hub_issue("opened")).unwrap();
        assert_eq!(event.repository(), "a/b");
        assert_eq!(
            (event.action(), event.said()),
            (IssueAction::Opened, "opened")
        );
        let issue = event.issue();
        assert_eq!((issue.number(), issue.title()), (5, "It breaks"));
        assert_eq!((issue.body(), issue.state()), (Some("Steps"), State::Open));
        assert_eq!(issue.author().map(crate::Account::login), Some("octocat"));
        assert_eq!(issue.labels(), ["bug"]);
        assert_eq!(issue.url(), "https://github.com/a/b/issues/5");
    }
    let mut pull = hub_issue("opened");
    pull["issue"]["pull_request"] = json!({"url": "u"});
    let refused = read_as(Forge::GitHub, "issues", &pull).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
    let mut unread = hub_issue("opened");
    unread["issue"]["state"] = json!("opened");
    let refused = read_as(Forge::GitHub, "issues", &unread).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
    let mut unnamed = hub_issue("opened");
    unnamed["repository"] = Value::Null;
    let refused = read_as(Forge::Forgejo, "issues", &unnamed).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_gitlab_issue_hook_is_read_into_the_same_issue() {
    let event = read_as(
        Forge::GitLab,
        "Issue Hook",
        &lab_issue(Some("close"), "closed"),
    )
    .unwrap();
    assert_eq!(event.repository(), "g/p");
    assert_eq!(
        (event.action(), event.said()),
        (IssueAction::Closed, "close")
    );
    let issue = event.issue();
    assert_eq!((issue.number(), issue.state()), (5, State::Closed));
    assert_eq!((issue.title(), issue.body()), ("It breaks", Some("Steps")));
    assert_eq!(
        (issue.author(), issue.labels()),
        (None, &["bug".to_owned()][..])
    );
    assert_eq!(issue.url(), "https://gitlab.com/g/p/-/issues/5");
    assert_eq!(issue.created().to_string(), "2026-01-01T00:00:00Z");
    assert_eq!(
        issue.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    assert_eq!((issue.closed(), issue.confidential()), (None, false));
    let mut secret = lab_issue(Some("open"), "opened");
    secret["object_attributes"]["confidential"] = json!(true);
    secret["object_attributes"]["closed_at"] = json!("2026-01-03T00:00:00Z");
    secret.as_object_mut().unwrap().remove("labels");
    let event = read_as(Forge::GitLab, "Confidential Issue Hook", &secret).unwrap();
    assert_eq!(event.action(), IssueAction::Opened);
    assert!(event.issue().confidential());
    assert_eq!(event.issue().labels(), [] as [String; 0]);
    assert_eq!(
        event.issue().closed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
    let event = read_as(Forge::GitLab, "Issue Hook", &lab_issue(None, "opened")).unwrap();
    assert_eq!((event.action(), event.said()), (IssueAction::Other, ""));
}

#[test]
fn a_gitlab_issue_hook_that_is_not_as_described_is_refused() {
    let mut cases = Vec::new();
    let mut locked = lab_issue(Some("open"), "locked");
    cases.push(locked.take());
    for (field, value) in [
        ("created_at", json!("then")),
        ("updated_at", json!("then")),
        ("closed_at", json!("then")),
        ("iid", json!(-1)),
        ("url", Value::Null),
    ] {
        let mut body = lab_issue(Some("open"), "opened");
        body["object_attributes"][field] = value;
        cases.push(body);
    }
    let mut unnamed = lab_issue(Some("open"), "opened");
    unnamed.as_object_mut().unwrap().remove("project");
    cases.push(unnamed);
    for body in cases {
        let refused = read_as(Forge::GitLab, "Issue Hook", &body).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
}
