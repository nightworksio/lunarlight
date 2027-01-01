//! Tests of reading a forge's webhook deliveries.

use lunarlight_http::Headers;
use serde_json::{Value, json};

use super::*;
use crate::Account;
use crate::Visibility;
use crate::check::CheckState;
use crate::review::ReviewState;
use crate::state::State;

mod release;

fn headers(pairs: &[(&str, &str)]) -> Headers {
    Headers::received(pairs.iter().copied())
}

fn delivery(pairs: &[(&str, &str)]) -> Delivery {
    Delivery::from_headers(&headers(pairs)).unwrap()
}

fn read(forge: Forge, name: &str, body: &Value) -> Event {
    Delivery {
        forge,
        name: name.to_owned(),
        kind: EventKind::named(forge, name),
    }
    .read(body.to_string().as_bytes())
    .unwrap()
}

fn refused(forge: Forge, name: &str, body: &[u8]) -> Kind {
    Delivery {
        forge,
        name: name.to_owned(),
        kind: EventKind::named(forge, name),
    }
    .read(body)
    .unwrap_err()
    .reason()
}

fn push(event: Event) -> Push {
    match event {
        Event::Push(push) => push,
        other => panic!("not a push: {other:?}"),
    }
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const ZEROS: &str = "0000000000000000000000000000000000000000";

#[test]
fn each_forge_is_told_by_the_header_only_it_sends() {
    let gitea = delivery(&[
        ("X-GitHub-Event", "push"),
        ("X-Gitea-Event", "push"),
        ("X-Gogs-Event", "push"),
    ]);
    assert_eq!(
        (gitea.forge(), gitea.kind()),
        (Forge::Forgejo, EventKind::Push)
    );
    let forgejo = delivery(&[
        ("x-github-event", "release"),
        ("X-Gitea-Event", "push"),
        ("X-FORGEJO-EVENT", "release"),
    ]);
    assert_eq!(forgejo.forge(), Forge::Forgejo);
    assert_eq!(forgejo.name(), "release");
    assert_eq!(forgejo.kind(), EventKind::Release);
    let gitlab = delivery(&[
        ("X-GitHub-Event", "push"),
        ("X-Gitlab-Event", "Tag Push Hook"),
    ]);
    assert_eq!(
        (gitlab.forge(), gitlab.kind()),
        (Forge::GitLab, EventKind::Push)
    );
    let github = delivery(&[
        ("X-GitHub-Event", "workflow_run"),
        ("X-GitHub-Event", "push"),
    ]);
    assert_eq!(
        (github.forge(), github.name()),
        (Forge::GitHub, "workflow_run")
    );
    // A header with no value names nothing, and the next is read.
    let empty = delivery(&[("X-Forgejo-Event", ""), ("X-Gitea-Event", "pull_request")]);
    assert_eq!(empty.kind(), EventKind::PullRequest);
    for none in [
        &[][..],
        &[("X-GitHub-Event", "")],
        &[("X-Gogs-Event", "push")],
    ] {
        assert_eq!(
            Delivery::from_headers(&headers(none)).unwrap_err().reason(),
            Kind::NotAnEvent
        );
    }
}

#[test]
fn a_forge_named_reads_its_own_headers_alone() {
    let sent = headers(&[("X-GitHub-Event", "push"), ("X-Gitea-Event", "release")]);
    let github = Delivery::from_forge(Forge::GitHub, &sent).unwrap();
    assert_eq!((github.forge(), github.name()), (Forge::GitHub, "push"));
    let forgejo = Delivery::from_forge(Forge::Forgejo, &sent).unwrap();
    assert_eq!(
        (forgejo.forge(), forgejo.name()),
        (Forge::Forgejo, "release")
    );
    assert_eq!(
        Delivery::from_forge(Forge::GitLab, &sent)
            .unwrap_err()
            .reason(),
        Kind::NotAnEvent
    );
}

#[test]
fn each_forge_s_event_names_are_read_as_their_kind() {
    let cases = [
        (Forge::GitHub, "push", EventKind::Push),
        (Forge::GitHub, "release", EventKind::Release),
        (Forge::GitHub, "pull_request", EventKind::PullRequest),
        (Forge::GitHub, "workflow_run", EventKind::WorkflowRun),
        (Forge::GitHub, "Push Hook", EventKind::Other),
        (Forge::GitHub, "workflow_run_success", EventKind::Other),
        (Forge::GitHub, "ping", EventKind::Other),
        (Forge::GitLab, "Push Hook", EventKind::Push),
        (Forge::GitLab, "Tag Push Hook", EventKind::Push),
        (Forge::GitLab, "Release Hook", EventKind::Release),
        (Forge::GitLab, "Merge Request Hook", EventKind::PullRequest),
        (Forge::GitLab, "Pipeline Hook", EventKind::WorkflowRun),
        (Forge::GitLab, "push", EventKind::Other),
        (Forge::GitLab, "push hook", EventKind::Other),
        (Forge::Forgejo, "push", EventKind::Push),
        (Forge::Forgejo, "release", EventKind::Release),
        (Forge::Forgejo, "pull_request", EventKind::PullRequest),
        (Forge::Forgejo, "workflow_run", EventKind::WorkflowRun),
        (
            Forge::Forgejo,
            "workflow_run_failure",
            EventKind::WorkflowRun,
        ),
        (Forge::Forgejo, "action_run_success", EventKind::WorkflowRun),
        (Forge::Forgejo, "workflow_run_", EventKind::Other),
        (Forge::Forgejo, "action_run_", EventKind::Other),
        (Forge::Forgejo, "pull_request_sync", EventKind::Other),
        (Forge::Forgejo, "Pipeline Hook", EventKind::Other),
        (Forge::GitHub, "issues", EventKind::Issue),
        (Forge::Forgejo, "issues", EventKind::Issue),
        (Forge::GitLab, "Issue Hook", EventKind::Issue),
        (Forge::GitLab, "Confidential Issue Hook", EventKind::Issue),
        (Forge::GitHub, "issue", EventKind::Other),
        (Forge::GitHub, "Issue Hook", EventKind::Other),
        (Forge::GitLab, "issues", EventKind::Other),
        (Forge::GitHub, "create", EventKind::Create),
        (Forge::Forgejo, "create", EventKind::Create),
        (Forge::GitLab, "create", EventKind::Other),
        (Forge::GitHub, "package", EventKind::Package),
        (Forge::GitHub, "registry_package", EventKind::Package),
        (Forge::Forgejo, "package", EventKind::Package),
        (Forge::Forgejo, "registry_package", EventKind::Other),
        (Forge::GitHub, "repository", EventKind::Repository),
        (Forge::Forgejo, "repository", EventKind::Repository),
        (
            Forge::GitHub,
            "installation_repositories",
            EventKind::InstallationRepositories,
        ),
        (
            Forge::Forgejo,
            "installation_repositories",
            EventKind::Other,
        ),
    ];
    for (forge, name, kind) in cases {
        assert_eq!(EventKind::named(forge, name), kind, "{forge:?} {name}");
    }
    let names: Vec<&str> = EventKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        [
            "push",
            "release",
            "pull_request",
            "workflow_run",
            "issue",
            "create",
            "package",
            "repository",
            "installation_repositories",
            "milestone",
            "deployment",
            "alert",
            "check",
            "check_suite",
            "review",
            "comment",
            "merge_group",
            "other"
        ]
    );
}

#[test]
fn an_event_not_read_here_leaves_its_body_unread() {
    let ping = delivery(&[("X-GitHub-Event", "ping")]);
    assert_eq!(ping.kind(), EventKind::Other);
    assert_eq!(ping.read(b"not json").unwrap(), Event::Other);
}

#[test]
fn a_body_longer_than_is_read_is_refused_before_it_is_read() {
    let body = json!({
        "ref": "refs/heads/main", "before": SHA, "after": SHA,
        "repository": { "full_name": "acme/app" },
    })
    .to_string();
    let push = delivery(&[("X-GitHub-Event", "push")]);
    let limits = EventLimits::new().bytes(body.len());
    assert!(push.read_within(body.as_bytes(), &limits).is_ok());
    let limits = limits.bytes(body.len() - 1);
    for kind in ["push", "release", "pull_request", "workflow_run"] {
        let delivery = delivery(&[("X-GitHub-Event", kind)]);
        let error = delivery.read_within(body.as_bytes(), &limits).unwrap_err();
        assert_eq!(
            (error.reason(), error.most()),
            (Kind::TooLong, Some(body.len() - 1))
        );
    }
}

#[test]
fn the_limits_hold_what_they_are_set_to() {
    let limits = EventLimits::default();
    assert_eq!(limits, EventLimits::new());
    assert_eq!(
        (
            limits.most_bytes(),
            limits.most_commits(),
            limits.most_github_pushed()
        ),
        (MOST_EVENT_BYTES, MOST_PUSHED, GITHUB_PUSHED)
    );
    let set = limits.bytes(0).commits(0).github_pushed(0);
    assert_eq!(
        (
            set.most_bytes(),
            set.most_commits(),
            set.most_github_pushed()
        ),
        (0, 1, 1)
    );
    let set = limits.commits(7).github_pushed(9);
    assert_eq!((set.most_commits(), set.most_github_pushed()), (7, 9));
}

fn hub_commit(id: &str, added: &[&str], modified: &[&str], removed: &[&str]) -> Value {
    json!({
        "id": id, "message": format!("change {id}"), "url": format!("https://x.example/{id}"),
        "timestamp": "2026-01-02T03:04:05+01:00",
        "author": { "name": "Ana", "email": "ana@example.com", "username": "ana" },
        "committer": { "name": "Bo", "email": "bo@example.com", "username": "bo" },
        "added": added, "modified": modified, "removed": removed,
    })
}

#[test]
fn a_push_s_paths_are_each_named_once_in_the_order_they_first_are() {
    let body = json!({
        "ref": "refs/heads/main", "before": SHA, "after": SHA,
        "commits": [
            hub_commit("a", &["new.txt", "b.txt"], &["a.txt"], &[]),
            hub_commit("b", &[], &["b.txt", "c.txt"], &["new.txt", "a.txt"]),
        ],
        "repository": { "full_name": "acme/app" },
    });
    let push = push(read(Forge::GitHub, "push", &body));
    assert_eq!(push.repository(), "acme/app");
    assert_eq!(push.reference(), "refs/heads/main");
    assert_eq!((push.branch(), push.tag()), (Some("main"), None));
    assert_eq!((push.before(), push.after()), (SHA, SHA));
    assert!(!push.created() && !push.deleted());
    assert_eq!(push.paths(), ["new.txt", "b.txt", "a.txt", "c.txt"]);
    assert_eq!((push.total(), push.cut_short()), (None, false));
    let first = &push.commits()[0];
    assert_eq!(first.added(), ["new.txt", "b.txt"]);
    assert_eq!(first.modified(), ["a.txt"]);
    assert_eq!(first.removed(), [] as [String; 0]);
    let commit = first.commit();
    assert_eq!(
        (commit.sha(), commit.message(), commit.login(), commit.url()),
        ("a", "change a", Some("ana"), Some("https://x.example/a"))
    );
    let tied = |account: Option<&crate::Account>| account.map(|one| one.login().to_owned());
    assert_eq!(tied(commit.author_account()).as_deref(), Some("ana"));
    assert_eq!(tied(commit.committer_account()).as_deref(), Some("bo"));
    let author = commit.author().unwrap();
    assert_eq!(author.name(), "Ana");
    assert_eq!(author.at().unwrap().to_string(), "2026-01-02T02:04:05Z");
    assert_eq!(commit.committer().unwrap().at(), None);
    assert_eq!(commit.parents(), [] as [String; 0]);
}

#[test]
fn a_push_that_made_or_removed_a_tag_says_so() {
    let body = json!({
        "ref": "refs/tags/v1.0.0", "before": ZEROS, "after": SHA,
        "commits": null, "total_commits_count": 0,
        "project": { "path_with_namespace": "group/sub/app" },
    });
    let made = push(read(Forge::GitLab, "Tag Push Hook", &body));
    assert_eq!(made.repository(), "group/sub/app");
    assert_eq!((made.tag(), made.branch()), (Some("v1.0.0"), None));
    assert!(made.created() && !made.deleted());
    assert!(made.commits().is_empty() && !made.cut_short());
    let removed = json!({
        "ref": "refs/tags/v1.0.0", "before": SHA, "after": ZEROS,
        "project": { "path_with_namespace": "group/app" },
    });
    let removed = push(read(Forge::GitLab, "Tag Push Hook", &removed));
    assert!(removed.deleted() && !removed.created());
    assert_eq!(removed.total(), None);
    let odd = json!({
        "ref": "HEAD", "before": "", "after": "00x",
        "repository": { "full_name": "acme/app" },
    });
    let odd = push(read(Forge::Forgejo, "push", &odd));
    assert!(!odd.created() && !odd.deleted());
    assert_eq!((odd.branch(), odd.tag()), (None, None));
}

#[test]
fn a_push_is_cut_short_where_the_forge_lists_fewer_than_were_pushed() {
    let commits = |count: usize| -> Vec<Value> {
        (0..count)
            .map(|at| hub_commit(&format!("c{at}"), &[&format!("f{at}")], &[], &[]))
            .collect()
    };
    let lab = |count: usize, total: u64| {
        let body = json!({
            "ref": "refs/heads/main", "before": SHA, "after": SHA,
            "commits": commits(count), "total_commits_count": total,
            "project": { "path_with_namespace": "group/app" },
        });
        push(read(Forge::GitLab, "Push Hook", &body))
    };
    assert!(lab(20, 21).cut_short());
    assert!(!lab(20, 20).cut_short());
    assert_eq!(lab(3, 3).total(), Some(3));
    let hub = |forge: Forge, count: usize, total: Option<u64>| {
        let body = json!({
            "ref": "refs/heads/main", "before": SHA, "after": SHA,
            "commits": commits(count), "total_commits": total,
            "repository": { "full_name": "acme/app" },
        });
        push(read(forge, "push", &body))
    };
    assert!(hub(Forge::Forgejo, 5, Some(9)).cut_short());
    assert!(!hub(Forge::Forgejo, 5, Some(5)).cut_short());
    assert!(!hub(Forge::Forgejo, 25, None).cut_short());
    assert!(hub(Forge::GitHub, GITHUB_PUSHED, None).cut_short());
    assert!(!hub(Forge::GitHub, GITHUB_PUSHED - 1, None).cut_short());
    assert!(!hub(Forge::GitHub, 25, None).cut_short());
    // Gitea's `total_commits` is read wherever it is written.
    assert!(hub(Forge::GitHub, 2, Some(3)).cut_short());
}

#[test]
fn a_push_s_commits_are_read_no_further_than_the_limit() {
    let body = json!({
        "ref": "refs/heads/main", "before": SHA, "after": SHA,
        "commits": [
            hub_commit("a", &["a"], &[], &[]),
            hub_commit("b", &["b"], &[], &[]),
            hub_commit("c", &["c"], &[], &[]),
        ],
        "total_commits": 3,
        "repository": { "full_name": "acme/app" },
    })
    .to_string();
    let delivery = delivery(&[("X-Gitea-Event", "push")]);
    let read = |most: usize| {
        let limits = EventLimits::new().commits(most);
        push(delivery.read_within(body.as_bytes(), &limits).unwrap())
    };
    let cut = read(2);
    assert_eq!(cut.commits().len(), 2);
    assert_eq!(cut.paths(), ["a", "b"]);
    assert!(cut.cut_short());
    assert!(!read(3).cut_short());
    let github = Delivery::from_headers(&headers(&[("X-GitHub-Event", "push")])).unwrap();
    let limits = EventLimits::new().github_pushed(3);
    assert!(push(github.read_within(body.as_bytes(), &limits).unwrap()).cut_short());
    let limits = limits.github_pushed(4);
    assert!(!push(github.read_within(body.as_bytes(), &limits).unwrap()).cut_short());
}

#[test]
fn a_gitlab_commit_s_time_is_read_in_either_way_gitlab_writes_one() {
    let commit = |timestamp: &str| {
        json!({
            "ref": "refs/heads/main", "before": SHA, "after": SHA,
            "commits": [{
                "id": SHA, "message": "m", "timestamp": timestamp,
                "author": { "name": "Ana", "email": "ana@example.com" },
                "added": null, "modified": ["a"], "removed": null,
            }],
            "project": { "path_with_namespace": "group/app" },
        })
    };
    let pushed = push(read(
        Forge::GitLab,
        "Push Hook",
        &commit("2026-01-02 03:04:05 UTC"),
    ));
    let first = &pushed.commits()[0];
    let author = first.commit().author().unwrap();
    assert_eq!(author.at().unwrap().to_string(), "2026-01-02T03:04:05Z");
    assert_eq!(
        (first.commit().login(), first.commit().committer()),
        (None, None)
    );
    assert!(first.added().is_empty() && first.removed().is_empty());
    assert_eq!(
        refused(
            Forge::GitLab,
            "Push Hook",
            commit("yesterday").to_string().as_bytes()
        ),
        Kind::Malformed
    );
    // GitHub's times are RFC 3339 alone.
    let hub = json!({
        "ref": "refs/heads/main", "before": SHA, "after": SHA,
        "commits": [{ "id": SHA, "message": "m", "timestamp": "2026-01-02 03:04:05 UTC" }],
        "repository": { "full_name": "acme/app" },
    });
    assert_eq!(
        refused(Forge::GitHub, "push", hub.to_string().as_bytes()),
        Kind::Malformed
    );
}

#[test]
fn a_body_that_is_not_its_event_is_malformed() {
    let cases = [
        (Forge::GitHub, "push", "{"),
        (
            Forge::GitHub,
            "push",
            r#"{"ref":"refs/heads/main","before":"a","after":"b"}"#,
        ),
        (
            Forge::GitLab,
            "Push Hook",
            r#"{"ref":"r","before":"a","after":"b","repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitHub,
            "push",
            r#"{"ref":"r","before":"a","after":"b","total_commits":-1,"repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitHub,
            "push",
            r#"{"ref":"r","ref":"s","before":"a","after":"b","repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitHub,
            "release",
            r#"{"action":"published","repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitHub,
            "pull_request",
            r#"{"action":"opened","repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitHub,
            "workflow_run",
            r#"{"workflow_run":{"id":1},"repository":{"full_name":"a/b"}}"#,
        ),
        (
            Forge::GitLab,
            "Pipeline Hook",
            r#"{"object_attributes":{"id":1,"status":"x"}}"#,
        ),
        (
            Forge::Forgejo,
            "action_run_success",
            r#"{"run":{"id":1,"status":"success"}}"#,
        ),
        (
            Forge::GitLab,
            "Merge Request Hook",
            r#"{"project":{"path_with_namespace":"a/b"},"object_attributes":{"iid":1,"title":"t","url":"u","state":"weird","created_at":"2026-01-01T00:00:00Z"}}"#,
        ),
    ];
    for (forge, name, body) in cases {
        assert_eq!(
            refused(forge, name, body.as_bytes()),
            Kind::Malformed,
            "{name} {body}"
        );
    }
}

fn pull_of(event: Event) -> PullEvent {
    match event {
        Event::PullRequest(pull) => pull,
        other => panic!("not a pull request: {other:?}"),
    }
}

#[test]
fn a_pull_request_event_s_action_is_read_as_each_forge_names_it() {
    let hub = |forge: Forge, action: &str, merged: bool| {
        let body = json!({
            "action": action, "before": "b1",
            "pull_request": {
                "number": 7, "title": "Fix", "body": null, "html_url": "https://x.example/p/7",
                "state": if action == "closed" { "closed" } else { "open" }, "merged": merged,
                "user": { "login": "ana", "type": "User" },
                "created_at": "2026-01-01T00:00:00Z",
                "base": { "ref": "main", "sha": "s0" }, "head": { "ref": "fix", "sha": "s1" },
            },
            "repository": { "full_name": "acme/app" },
        });
        pull_of(read(forge, "pull_request", &body))
    };
    let cases = [
        (Forge::GitHub, "opened", false, PullAction::Opened),
        (Forge::GitHub, "reopened", false, PullAction::Reopened),
        (Forge::GitHub, "synchronize", false, PullAction::Pushed),
        (Forge::GitHub, "synchronized", false, PullAction::Other),
        (Forge::GitHub, "closed", false, PullAction::Closed),
        (Forge::GitHub, "closed", true, PullAction::Merged),
        (Forge::GitHub, "labeled", false, PullAction::Other),
        (Forge::GitHub, "ready_for_review", false, PullAction::Ready),
        (
            Forge::GitHub,
            "converted_to_draft",
            false,
            PullAction::Drafted,
        ),
        (Forge::Forgejo, "ready_for_review", false, PullAction::Other),
        (
            Forge::Forgejo,
            "converted_to_draft",
            false,
            PullAction::Other,
        ),
        (Forge::Forgejo, "synchronized", false, PullAction::Pushed),
        (Forge::Forgejo, "synchronize", false, PullAction::Other),
        (Forge::Forgejo, "closed", true, PullAction::Merged),
    ];
    for (forge, said, merged, action) in cases {
        let event = hub(forge, said, merged);
        assert_eq!(
            (event.action(), event.said()),
            (action, said),
            "{forge:?} {said}"
        );
        assert_eq!(
            (event.repository(), event.before()),
            ("acme/app", Some("b1"))
        );
        assert_eq!(event.pull().head_sha(), Some("s1"));
    }
    let names: Vec<&str> = PullAction::ALL.iter().map(|action| action.name()).collect();
    assert_eq!(
        names,
        [
            "opened", "reopened", "pushed", "closed", "merged", "ready", "drafted", "other"
        ]
    );
}

#[test]
fn an_event_only_one_forge_sends_is_read_of_no_other() {
    use EventKind::{Alert, Check, CheckSuite, Comment, Deployment, MergeGroup, Milestone, Review};
    let github = [
        ("milestone", Milestone),
        ("deployment", Deployment),
        ("deployment_status", Deployment),
        ("code_scanning_alert", Alert),
        ("dependabot_alert", Alert),
        ("secret_scanning_alert", Alert),
        ("check_run", Check),
        ("check_suite", CheckSuite),
        ("pull_request_review", Review),
        ("pull_request_review_comment", Comment),
        ("commit_comment", Comment),
        ("merge_group", MergeGroup),
    ];
    let gitlab = [
        ("Milestone Hook", Milestone),
        ("Deployment Hook", Deployment),
        ("Vulnerability Hook", Alert),
        ("Note Hook", Comment),
        ("Confidential Note Hook", Comment),
    ];
    let forgejo = [
        ("pull_request_approved", Review),
        ("pull_request_rejected", Review),
        ("pull_request_comment", Review),
    ];
    let senders: [(Forge, &[(&str, EventKind)]); 3] = [
        (Forge::GitHub, &github),
        (Forge::GitLab, &gitlab),
        (Forge::Forgejo, &forgejo),
    ];
    for (sender, names) in senders {
        for (name, kind) in names {
            for forge in [Forge::GitHub, Forge::GitLab, Forge::Forgejo] {
                let read = if forge == sender {
                    *kind
                } else {
                    EventKind::Other
                };
                assert_eq!(EventKind::named(forge, name), read, "{forge:?} {name}");
            }
        }
    }
    for (name, kind) in [("status", Check), ("issue_comment", Comment)] {
        assert_eq!(EventKind::named(Forge::GitHub, name), kind);
        assert_eq!(EventKind::named(Forge::Forgejo, name), kind);
        assert_eq!(EventKind::named(Forge::GitLab, name), EventKind::Other);
    }
}

#[test]
fn a_gitlab_update_that_changes_whether_it_is_a_draft_says_which() {
    let lab = |action: &str, oldrev: Option<&str>, changes: Value| {
        let body = json!({
            "user": { "id": 1, "username": "ana" }, "changes": changes,
            "project": { "path_with_namespace": "g/a" },
            "object_attributes": {
                "iid": 3, "title": "x", "state": "opened", "action": action, "oldrev": oldrev,
                "url": "https://gitlab.example/g/a/-/merge_requests/3",
                "created_at": "2026-01-01 00:00:00 UTC", "author_id": 2,
            },
        });
        let event = pull_of(read(Forge::GitLab, "Merge Request Hook", &body));
        assert_eq!(event.pull().author().is_some(), action == "open");
        event.action()
    };
    let draft = |current: Value| json!({ "draft": { "previous": null, "current": current } });
    for (action, oldrev, changes, expected) in [
        ("update", None, draft(json!(false)), PullAction::Ready),
        ("update", None, draft(json!(true)), PullAction::Drafted),
        ("update", None, draft(Value::Null), PullAction::Other),
        ("update", None, json!({}), PullAction::Other),
        ("update", None, Value::Null, PullAction::Other),
        (
            "update",
            Some("a1"),
            draft(json!(false)),
            PullAction::Pushed,
        ),
        ("close", None, draft(json!(false)), PullAction::Closed),
        ("open", None, draft(json!(true)), PullAction::Opened),
    ] {
        assert_eq!(lab(action, oldrev, changes.clone()), expected, "{changes}");
    }
}

#[test]
fn a_time_a_forge_has_none_of_is_no_time_and_the_next_is_read() {
    let none = Some("0001-01-01T00:00:00Z".to_owned());
    let first = Some("1970-01-01T00:00:00Z".to_owned());
    let written = Some("2026-01-01 00:00:00 UTC".to_owned());
    let read = latest([None, none.clone(), first.clone(), written]).unwrap();
    assert_eq!(read.unwrap().to_string(), "2026-01-01T00:00:00Z");
    assert_eq!(latest([None, none, first]).unwrap(), None);
    let refused = latest([Some("yesterday".to_owned())]).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_gitlab_merge_request_names_who_acted_where_that_is_its_author_or_merger() {
    let lab = |action: Option<&str>, oldrev: Option<&str>, state: &str| {
        let body = json!({
            "user": { "username": "ana" },
            "project": { "path_with_namespace": "g/a" },
            "object_attributes": {
                "iid": 3, "title": "Draft: x", "description": "d",
                "url": "https://gitlab.example/g/a/-/merge_requests/3", "state": state,
                "action": action, "work_in_progress": true,
                "source_branch": "x", "target_branch": "main",
                "last_commit": { "id": "s2" }, "oldrev": oldrev,
                "created_at": "2026-01-01 10:00:00 UTC", "updated_at": "2026-01-02T00:00:00Z",
            },
            "labels": [{ "title": "bug" }],
        });
        pull_of(read(Forge::GitLab, "Merge Request Hook", &body))
    };
    let opened = lab(Some("open"), None, "opened");
    assert_eq!(opened.action(), PullAction::Opened);
    let pull = opened.pull();
    assert_eq!(pull.author().map(Account::login), Some("ana"));
    assert_eq!(pull.merged_by(), None);
    assert_eq!(
        (pull.number(), pull.state(), pull.draft()),
        (3, State::Open, true)
    );
    assert_eq!(
        (pull.base(), pull.head(), pull.head_sha()),
        (Some("main"), Some("x"), Some("s2"))
    );
    assert_eq!(pull.labels(), ["bug"]);
    assert_eq!(pull.created().to_string(), "2026-01-01T10:00:00Z");
    assert_eq!(pull.updated().unwrap().to_string(), "2026-01-02T00:00:00Z");
    let merged = lab(Some("merge"), None, "merged");
    assert_eq!(merged.action(), PullAction::Merged);
    assert_eq!(merged.pull().merged_by().map(Account::login), Some("ana"));
    assert_eq!(merged.pull().author(), None);
    let pushed = lab(Some("update"), Some("s1"), "opened");
    assert_eq!(
        (pushed.action(), pushed.before()),
        (PullAction::Pushed, Some("s1"))
    );
    let edited = lab(Some("update"), None, "locked");
    assert_eq!(
        (edited.action(), edited.pull().state()),
        (PullAction::Other, State::Open)
    );
    for (said, action) in [
        ("reopen", PullAction::Reopened),
        ("close", PullAction::Closed),
        ("unapproved", PullAction::Other),
    ] {
        assert_eq!(lab(Some(said), None, "opened").action(), action);
    }
    let unnamed = lab(None, None, "closed");
    assert_eq!((unnamed.action(), unnamed.said()), (PullAction::Other, ""));
}

/// A merge request's event as GitLab sends it, its `reviewers` and
/// `reviewer_ids` as they are given.
fn hooked(action: &str, reviewers: &Value, ids: &Value) -> PullEvent {
    let mut body = json!({
        "user": { "username": "lead", "id": 12 },
        "project": { "path_with_namespace": "g/a" },
        "object_attributes": {
            "iid": 3, "title": "x", "url": "https://gitlab.example/g/a/-/merge_requests/3",
            "state": "opened", "action": action, "author_id": 9,
            "detailed_merge_status": "not_approved",
            "created_at": "2026-01-01 10:00:00 UTC",
        },
        "reviewers": reviewers,
    });
    body["object_attributes"]["reviewer_ids"] = ids.clone();
    pull_of(read(Forge::GitLab, "Merge Request Hook", &body))
}

#[test]
fn a_gitlab_merge_request_says_who_acted_who_reviews_and_where_its_merge_stands() {
    let event = hooked(
        "approval",
        &json!([{ "username": "ana", "id": 7, "state": "unreviewed" }]),
        &json!([7]),
    );
    assert_eq!(event.said(), "approval");
    let actor = event.actor().unwrap();
    assert_eq!((actor.login(), actor.id()), ("lead", Some(12)));
    assert_eq!(event.reason(), None);
    let pull = event.pull();
    assert_eq!(pull.merge_state(), Some("not_approved"));
    assert_eq!(pull.requested_teams(), None);
    let reviewers: Vec<&str> = pull
        .reviewers()
        .unwrap()
        .iter()
        .map(Account::login)
        .collect();
    assert_eq!(reviewers, ["ana"]);
}

/// GitLab leaves `reviewers` out where there are none, and an older one
/// names none of them either way.
#[test]
fn a_gitlab_merge_request_of_no_reviewers_is_told_from_one_that_does_not_say() {
    let none = Value::Null;
    for (reviewers, ids, told) in [
        (&none, json!([]), Some(0)),
        (&json!([]), Value::Null, Some(0)),
        (&none, Value::Null, None),
        // It names them by their ids alone, so who they are is not said.
        (&none, json!([7]), None),
    ] {
        let event = hooked("update", reviewers, &ids);
        let found = event.pull().reviewers().map(<[Account]>::len);
        assert_eq!(found, told, "{reviewers} {ids}");
    }
}

#[test]
fn a_github_pull_request_s_event_says_who_did_it_and_why_it_left_the_queue() {
    let of = |more: Value, pull: Value| {
        let mut body = json!({
            "action": "dequeued", "sender": { "login": "merge[bot]", "id": 5, "type": "Bot" },
            "pull_request": {
                "number": 3, "title": "x", "state": "open", "html_url": "u",
                "created_at": "2026-01-01T00:00:00Z",
            },
            "repository": { "full_name": "acme/app" },
        });
        let merged = |into: &mut Value, from: Value| {
            into.as_object_mut()
                .unwrap()
                .extend(from.as_object().unwrap().clone());
        };
        merged(&mut body, more);
        merged(&mut body["pull_request"], pull);
        pull_of(read(Forge::GitHub, "pull_request", &body))
    };
    let event = of(
        json!({ "reason": "a word of GitHub's" }),
        json!({
            "requested_reviewers": [],
            "requested_teams": [{ "slug": "core", "name": "The core" }, { "slug": "docs" }],
        }),
    );
    assert_eq!(event.action(), PullAction::Other);
    assert_eq!(event.reason(), Some("a word of GitHub's"));
    assert_eq!(event.actor().map(Account::login), Some("merge[bot]"));
    assert_eq!(event.pull().reviewers(), Some(&[][..]));
    let teams = ["core".to_owned(), "docs".to_owned()];
    assert_eq!(event.pull().requested_teams(), Some(&teams[..]));
    let quiet = of(json!({ "sender": null }), json!({}));
    assert_eq!((quiet.reason(), quiet.actor()), (None, None));
    assert_eq!(quiet.pull().reviewers(), None);
    assert_eq!(quiet.pull().requested_teams(), None);
}

#[test]
fn a_status_says_the_branches_its_commit_is_on_and_whether_it_may_be_on_more() {
    let of = |branches: Value| {
        let body = json!({
            "sha": SHA, "state": "success", "context": "ci", "branches": branches,
            "repository": { "full_name": "acme/app" },
        });
        match read(Forge::GitHub, "status", &body) {
            Event::Check(event) => event,
            other => panic!("not a check: {other:?}"),
        }
    };
    let named = |count: usize| {
        let all: Vec<Value> = (0..count)
            .map(|at| json!({ "name": format!("b{at}"), "commit": { "sha": SHA } }))
            .collect();
        of(Value::Array(all))
    };
    assert_eq!(named(2).branches().unwrap(), ["b0", "b1"]);
    assert_eq!(named(0).branches(), Some(&[][..]));
    assert_eq!(of(Value::Null).branches(), None);
    assert!(!of(Value::Null).branches_cut_short());
    assert!(!named(GITHUB_MOST_STATUS_BRANCHES - 1).branches_cut_short());
    assert!(named(GITHUB_MOST_STATUS_BRANCHES).branches_cut_short());
}

#[test]
fn a_gitlab_deployment_names_its_tier_and_what_there_is_of_its_commit() {
    let of = |commit_url: Value| {
        let body = json!({
            "status": "success", "deployment_id": 15, "environment": "stage-eu",
            "environment_tier": "staging", "short_sha": "279484c0",
            "commit_title": "Add new file", "commit_url": commit_url,
            "project": { "path_with_namespace": "g/a" },
        });
        match read(Forge::GitLab, "Deployment Hook", &body) {
            Event::Deployment(event) => event.deployment().clone(),
            other => panic!("not a deployment: {other:?}"),
        }
    };
    let whole = format!("https://gitlab.example/g/a/-/commit/{SHA}");
    for (url, sha) in [(json!(whole), Some(SHA)), (Value::Null, None)] {
        let deployment = of(url);
        assert_eq!(
            (deployment.tier(), deployment.production()),
            (Some("staging"), false)
        );
        assert_eq!(deployment.sha(), sha);
        assert_eq!(deployment.short_sha(), Some("279484c0"));
        assert_eq!(deployment.commit_title(), Some("Add new file"));
    }
}

#[test]
fn a_gitlab_merge_request_approved_is_a_review_sent_that_approves() {
    let body = json!({
        "user": { "username": "ana" },
        "project": { "path_with_namespace": "g/a" },
        "object_attributes": {
            "iid": 3, "title": "x", "url": "https://gitlab.example/g/a/-/merge_requests/3",
            "state": "opened", "action": "approved", "author_id": 9,
            "created_at": "2026-01-01 10:00:00 UTC",
        },
    });
    let Event::Review(event) = read(Forge::GitLab, "Merge Request Hook", &body) else {
        panic!("not a review");
    };
    assert_eq!(
        (event.action(), event.said(), event.repository()),
        (ReviewAction::Submitted, "approved", "g/a")
    );
    assert_eq!(event.actor().map(Account::login), Some("ana"));
    let review = event.review();
    assert_eq!(
        (review.state(), review.said(), review.id(), review.commit()),
        (ReviewState::Approved, "approved", None, None)
    );
    assert_eq!(review.author().map(Account::login), Some("ana"));
    assert_eq!((event.body(), event.url()), (None, None));
    assert_eq!((event.pull().number(), event.pull().author()), (3, None));
}

fn run_of(event: Event) -> WorkflowRun {
    match event {
        Event::WorkflowRun(run) => run,
        other => panic!("not a run: {other:?}"),
    }
}

#[test]
fn a_run_says_when_it_stopped_once_it_has() {
    let at = "2026-01-01T00:05:00Z";
    let of = |forge, name: &str, status: &str| {
        let body = match forge {
            Forge::GitLab => json!({
                "object_attributes": { "id": 1, "status": status, "finished_at": at },
                "project": { "path_with_namespace": "g/a" },
            }),
            Forge::Forgejo if name != "workflow_run" => json!({
                "run": {
                    "id": 1, "status": status, "stopped": at, "updated": "2026-01-01T00:06:00Z",
                    "repository": { "full_name": "acme/app" },
                },
            }),
            _ => json!({
                "workflow_run": {
                    "id": 1, "status": status, "completed_at": at,
                    "conclusion": (status == "completed").then_some("success"),
                },
                "repository": { "full_name": "acme/app" },
            }),
        };
        run_of(read(forge, name, &body))
    };
    for (forge, name, stopped, running) in [
        (Forge::GitLab, "Pipeline Hook", "failed", "running"),
        (Forge::Forgejo, "action_run_failure", "failure", "running"),
        (Forge::Forgejo, "workflow_run", "completed", "in_progress"),
    ] {
        let run = of(forge, name, stopped);
        assert_eq!(run.stopped().map(|at| at.to_string()).as_deref(), Some(at));
        assert_eq!(of(forge, name, running).stopped(), None, "{name}");
    }
}

#[test]
fn a_run_is_read_as_each_forge_describes_one() {
    let hub = |forge: Forge, status: &str, conclusion: Option<&str>| {
        let body = json!({
            "action": "completed",
            "workflow_run": {
                "id": 30433, "name": null, "run_number": 562, "run_attempt": 2,
                "event": "push", "status": status, "conclusion": conclusion,
                "head_branch": "main", "head_sha": SHA,
                "html_url": "https://x.example/runs/30433", "display_title": "Fix",
            },
            "workflow": { "name": "CI" },
            "repository": { "full_name": "acme/app" },
        });
        run_of(read(forge, "workflow_run", &body))
    };
    let run = hub(Forge::GitHub, "completed", Some("failure"));
    assert_eq!(
        (run.repository(), run.id(), run.number(), run.attempt()),
        ("acme/app", 30433, Some(562), Some(2))
    );
    assert_eq!(
        (run.workflow(), run.event(), run.reference(), run.sha()),
        (Some("CI"), Some("push"), Some("main"), Some(SHA))
    );
    assert_eq!((run.state(), run.said()), (CheckState::Failed, "failure"));
    assert_eq!(
        (run.url(), run.title()),
        (Some("https://x.example/runs/30433"), Some("Fix"))
    );
    let queued = hub(Forge::Forgejo, "queued", None);
    assert_eq!(
        (queued.state(), queued.said()),
        (CheckState::Pending, "queued")
    );
    let pipeline = |status: &str| {
        let body = json!({
            "object_attributes": {
                "id": 31, "iid": 3, "name": "Pipeline for branch: main", "ref": "main",
                "sha": SHA, "status": status, "source": "merge_request_event",
                "url": "https://gitlab.example/g/a/-/pipelines/31",
            },
            "project": { "path_with_namespace": "g/a" },
        });
        run_of(read(Forge::GitLab, "Pipeline Hook", &body))
    };
    for (status, state) in [
        ("success", CheckState::Passed),
        ("skipped", CheckState::Passed),
        ("failed", CheckState::Failed),
        ("canceled", CheckState::Failed),
        ("manual", CheckState::Pending),
        ("running", CheckState::Pending),
    ] {
        let run = pipeline(status);
        assert_eq!((run.state(), run.said()), (state, status));
        assert_eq!(
            (run.number(), run.attempt(), run.title()),
            (Some(3), None, None)
        );
        assert_eq!(run.event(), Some("merge_request_event"));
    }
    let forgejo = |name: &str, status: &str| {
        let body = json!({
            "action": "run_completed",
            "run": {
                "id": 30433, "index_in_repo": 562, "workflow_id": "testing.yml",
                "title": "Update README.md", "status": status, "event": "push",
                "prettyref": "forgejo", "commit_sha": SHA,
                "html_url": "https://codeberg.org/forgejo/forgejo/actions/runs/562",
                "repository": { "full_name": "forgejo/forgejo" },
            },
        });
        run_of(read(Forge::Forgejo, name, &body))
    };
    for (status, state) in [
        ("success", CheckState::Passed),
        ("skipped", CheckState::Passed),
        ("failure", CheckState::Failed),
        ("cancelled", CheckState::Failed),
        ("running", CheckState::Pending),
        ("blocked", CheckState::Pending),
    ] {
        let run = forgejo("workflow_run_x", status);
        assert_eq!((run.state(), run.said()), (state, status));
        assert_eq!(
            (run.repository(), run.number(), run.workflow()),
            ("forgejo/forgejo", Some(562), Some("testing.yml"))
        );
        assert_eq!(
            (run.reference(), run.title()),
            (Some("forgejo"), Some("Update README.md"))
        );
    }
    assert_eq!(forgejo("action_run_failure", "failure").attempt(), None);
}

#[test]
fn an_event_names_its_repository_as_the_delivery_describes_it() {
    let release = json!({ "tag_name": "v1", "html_url": "https://h/v1" });
    let hub = json!({
        "action": "published", "release": release,
        "repository": { "id": 7, "full_name": "acme/app", "private": false, "topics": ["cli"] },
    });
    let Event::Release(event) = read(Forge::GitHub, "release", &hub) else {
        panic!("a release");
    };
    assert_eq!(event.repository(), "acme/app");
    assert_eq!(event.source().id(), Some(7));
    assert_eq!(event.source().visibility(), Some(Visibility::Public));
    assert_eq!(event.source().topics(), Some(&["cli".to_owned()][..]));
    let lab = json!({
        "action": "create", "tag": "v1", "url": "https://l/v1",
        "project": { "id": 9, "name": "My App", "path_with_namespace": "group/app" },
    });
    let Event::Release(event) = read(Forge::GitLab, "Release Hook", &lab) else {
        panic!("a release");
    };
    assert_eq!(event.repository(), "group/app");
    assert_eq!(event.source().title(), "My App");
    assert_eq!(event.source().visibility(), None);
    let ended = json!({ "run": {
        "id": 3, "status": "success",
        "repository": { "id": 5, "full_name": "acme/app", "internal": true, "private": false },
    } });
    let Event::WorkflowRun(run) = read(Forge::Forgejo, "workflow_run_success", &ended) else {
        panic!("a run");
    };
    assert_eq!(run.source().id(), Some(5));
    assert_eq!(run.source().visibility(), Some(Visibility::Internal));
}

#[test]
fn what_an_owner_s_repositories_came_to_is_read_by_its_kind() {
    let repository = json!({ "id": 7, "full_name": "acme/app" });
    let made = json!({ "ref": "v1", "ref_type": "tag", "repository": repository });
    assert!(matches!(
        read(Forge::GitHub, "create", &made),
        Event::Create(event) if event.tag() == Some("v1")
    ));
    let published = json!({
        "action": "published",
        "registry_package": { "name": "app", "package_type": "container" },
    });
    assert!(matches!(
        read(Forge::GitHub, "registry_package", &published),
        Event::Package(event) if event.name() == "app"
    ));
    let renamed = json!({ "action": "renamed", "repository": repository });
    assert!(matches!(
        read(Forge::Forgejo, "repository", &renamed),
        Event::Repository(event) if event.said() == "renamed"
    ));
    let given = json!({ "action": "added", "installation": { "id": 4 } });
    assert!(matches!(
        read(Forge::GitHub, "installation_repositories", &given),
        Event::InstallationRepositories(event) if event.installation().id() == 4
    ));
}
