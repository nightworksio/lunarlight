use std::time::Duration;

use serde_json::Value;

use super::*;
use crate::api::{Api, Limits};
use crate::testing::{asked, first, shown};

/// A page of GitHub's merge queue holding `nodes`, ending at `cursor`
/// where there is a next.
fn queue_page(nodes: &[Value], cursor: Option<&str>) -> String {
    json!({"data": {"repository": {"mergeQueue": {"entries": {
        "nodes": nodes,
        "pageInfo": {"hasNextPage": cursor.is_some(), "endCursor": cursor},
    }}}}})
    .to_string()
}

/// An entry of GitHub's merge queue, of the pull request `number`.
fn entry(position: u64, number: u64, state: &str) -> Value {
    json!({
        "position": position, "state": state, "enqueuedAt": "2026-03-01T10:00:00Z",
        "estimatedTimeToMerge": 600, "enqueuer": {"login": "ana", "type": "User"},
        "headCommit": {"oid": "0123456789abcdef0123456789abcdef01234567"},
        "pullRequest": {"number": number, "url": format!("https://github.com/a/b/pull/{number}")},
    })
}

#[test]
fn github_asks_its_graphql_api_for_a_branch_s_queue() {
    let repository = Api::github().repository("a/b").unwrap();
    let (url, body) = shown(&first(repository.queue("release/1").unwrap()));
    assert_eq!(url, "https://api.github.com/graphql");
    assert_eq!(
        body,
        json!({"query": QUERY, "variables": {
            "owner": "a", "name": "b", "branch": "release/1", "first": 100, "after": null,
        }})
    );
    let small = Api::github()
        .limits(Limits::default().page(5))
        .repository("a/b")
        .unwrap();
    assert_eq!(
        shown(&first(small.queue("main").unwrap())).1["variables"]["first"],
        5
    );
}

#[test]
fn github_s_entries_are_read_page_by_page_by_their_cursor() {
    let mut bot = entry(2, 8, "MERGEABLE");
    bot["enqueuer"] = json!({"login": "merger[bot]", "type": "Bot"});
    bot["estimatedTimeToMerge"] = Value::Null;
    bot["headCommit"] = Value::Null;
    let mut unseen = entry(3, 9, "LOCKED");
    unseen["pullRequest"] = Value::Null;
    let repository = Api::github().repository("a/b").unwrap();
    let (urls, found) = asked(
        repository.queue("main").unwrap(),
        &[
            (
                200,
                &queue_page(&[entry(1, 7, "AWAITING_CHECKS")], Some("MQ")),
            ),
            (200, &queue_page(&[bot, unseen], None)),
        ],
    );
    assert_eq!(urls.len(), 2);
    let listed = found.unwrap().unwrap();
    assert!(listed.whole());
    let [checking, mergeable] = listed.items() else {
        panic!("two entries are found, the one of no pull request passed over");
    };
    assert_eq!(checking.number(), 7);
    assert_eq!(
        (checking.state(), checking.said()),
        (QueueState::Checking, "AWAITING_CHECKS")
    );
    assert_eq!(checking.position(), Some(1));
    assert_eq!(checking.queued().to_string(), "2026-03-01T10:00:00Z");
    assert_eq!(checking.estimate(), Some(Duration::from_secs(600)));
    let by = checking.by().unwrap();
    assert_eq!((by.login(), by.bot()), ("ana", false));
    assert_eq!(
        checking.head(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    assert_eq!(checking.url(), Some("https://github.com/a/b/pull/7"));
    assert_eq!(mergeable.state(), QueueState::Mergeable);
    assert!(mergeable.by().unwrap().bot());
    assert_eq!((mergeable.estimate(), mergeable.head()), (None, None));
}

#[test]
fn a_branch_with_no_queue_lists_nothing_and_an_entry_not_as_described_is_refused() {
    let repository = Api::github().repository("a/b").unwrap();
    for body in [
        r#"{"data": {"repository": null}}"#,
        r#"{"data": {"repository": {"mergeQueue": null}}}"#,
        r#"{"data": {"repository": {"mergeQueue": {"entries": null}}}}"#,
    ] {
        let (_, found) = asked(repository.queue("main").unwrap(), &[(200, body)]);
        assert!(found.unwrap().is_none(), "{body}");
    }
    for (field, value) in [
        ("enqueuedAt", json!("then")),
        ("position", Value::Null),
        ("estimatedTimeToMerge", json!(-1)),
        ("state", json!(1)),
    ] {
        let mut node = entry(1, 7, "QUEUED");
        node[field] = value;
        let (_, found) = asked(
            repository.queue("main").unwrap(),
            &[(200, &queue_page(&[node], None))],
        );
        assert_eq!(found.unwrap_err().reason(), Kind::Malformed, "{field}");
    }
    // A time not written as one is refused where the pull request is not
    // seen as well.
    let mut node = entry(1, 7, "QUEUED");
    node["pullRequest"] = Value::Null;
    node["enqueuedAt"] = json!("then");
    let (_, found) = asked(
        repository.queue("main").unwrap(),
        &[(200, &queue_page(&[node], None))],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let limited = r#"{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}"#;
    let (_, found) = asked(repository.queue("main").unwrap(), &[(200, limited)]);
    assert_eq!(found.unwrap_err().reason(), Kind::RateLimited);
}

#[test]
fn gitlab_lists_its_merge_train_and_forgejo_has_none() {
    let project = Api::gitlab().repository("g/p").unwrap();
    let body = json!([
        {"id": 110, "merge_request": {"iid": 59, "web_url": "https://gitlab.com/g/p/-/merge_requests/59"},
         "user": {"username": "root"}, "status": "fresh", "created_at": "2026-02-06T08:39:14.883Z",
         "target_branch": "release/1", "duration": 70},
        {"id": 111, "merge_request": {"iid": 60}, "user": null, "status": "idle",
         "created_at": "2026-02-06T08:40:00Z"},
        {"id": 112, "merge_request": {"iid": 61}, "status": "merging",
         "created_at": "2026-02-06T08:41:00Z"},
    ])
    .to_string();
    let (urls, found) = asked(project.queue("release/1").unwrap(), &[(200, &body)]);
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/g%2Fp/merge_trains/release%2F1?scope=active&sort=asc&per_page=100"
        ]
    );
    let listed = found.unwrap().unwrap();
    let [fresh, idle, merging] = listed.items() else {
        panic!("three merge requests are found");
    };
    assert_eq!(fresh.number(), 59);
    assert_eq!(
        (fresh.state(), fresh.said()),
        (QueueState::Checking, "fresh")
    );
    assert_eq!(fresh.position(), None);
    assert_eq!(fresh.queued().to_string(), "2026-02-06T08:39:14.883Z");
    assert_eq!(fresh.by().map(Account::login), Some("root"));
    assert_eq!(
        fresh.url(),
        Some("https://gitlab.com/g/p/-/merge_requests/59")
    );
    assert_eq!((fresh.estimate(), fresh.head()), (None, None));
    assert_eq!(
        (idle.state(), idle.by(), idle.url()),
        (QueueState::Queued, None, None)
    );
    assert_eq!(merging.state(), QueueState::Merging);
    assert_eq!((fresh.branch(), idle.branch()), (Some("release/1"), None));
    let (_, gone) = asked(project.queue("main").unwrap(), &[(404, "{}")]);
    assert!(gone.unwrap().is_none());
    let (_, unread) = asked(
        project.queue("main").unwrap(),
        &[(
            200,
            r#"[{"merge_request": {"iid": 1}, "status": "idle", "created_at": "then"}]"#,
        )],
    );
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
    let numbered = Api::gitlab().project(7).unwrap();
    assert_eq!(
        shown(&first(numbered.queue("main").unwrap())).0,
        "https://gitlab.com/api/v4/projects/7/merge_trains/main?scope=active&sort=asc&per_page=100"
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        forgejo.queue("main").unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(forgejo.queue("").unwrap_err().reason(), Kind::Unsupported);
    let long = "b".repeat(crate::MOST_NAME + 1);
    for branch in ["", "..", long.as_str()] {
        assert_eq!(project.queue(branch).unwrap_err().reason(), Kind::BadName);
    }
}

#[test]
fn each_forge_s_word_is_read_into_one_state() {
    for (forge, said, state) in [
        (Forge::GitHub, "QUEUED", QueueState::Queued),
        (Forge::GitHub, "AWAITING_CHECKS", QueueState::Checking),
        (Forge::GitHub, "MERGEABLE", QueueState::Mergeable),
        (Forge::GitHub, "UNMERGEABLE", QueueState::Unmergeable),
        (Forge::GitHub, "LOCKED", QueueState::Merging),
        (Forge::GitHub, "PAUSED", QueueState::Other),
        (Forge::GitHub, "queued", QueueState::Other),
        (Forge::GitLab, "idle", QueueState::Queued),
        (Forge::GitLab, "stale", QueueState::Queued),
        (Forge::GitLab, "fresh", QueueState::Checking),
        (Forge::GitLab, "merging", QueueState::Merging),
        (Forge::GitLab, "merged", QueueState::Merged),
        (Forge::GitLab, "skip_merged", QueueState::Merged),
        (Forge::GitLab, "QUEUED", QueueState::Other),
    ] {
        assert_eq!(QueueState::said(forge, said), state, "{said}");
    }
    assert_eq!(
        QueueState::ALL.map(QueueState::name),
        [
            "queued",
            "checking",
            "mergeable",
            "unmergeable",
            "merging",
            "merged",
            "other"
        ]
    );
}

#[test]
fn gitlab_lists_every_train_of_a_project_and_reads_one_car() {
    let project = Api::gitlab().repository("g/p").unwrap();
    let body = json!([
        {"id": 110, "merge_request": {"iid": 59}, "status": "idle",
         "created_at": "2026-02-06T08:39:14Z", "target_branch": "main"},
        {"id": 111, "merge_request": {"iid": 60}, "status": "fresh",
         "created_at": "2026-02-06T08:40:00Z", "target_branch": "release/1"},
    ])
    .to_string();
    let (urls, found) = asked(project.merge_trains().unwrap(), &[(200, &body)]);
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/g%2Fp/merge_trains?scope=active&sort=asc&per_page=100"
        ]
    );
    let listed = found.unwrap().unwrap();
    let branches: Vec<_> = listed.items().iter().map(QueueEntry::branch).collect();
    assert_eq!(branches, [Some("main"), Some("release/1")]);
    let car = r#"{"id": 110, "merge_request": {"iid": 59}, "status": "merged",
      "created_at": "2026-02-06T08:39:14Z", "target_branch": "main"}"#;
    let (urls, found) = asked(project.car(59).unwrap(), &[(200, car)]);
    assert_eq!(
        urls,
        ["GET https://gitlab.com/api/v4/projects/g%2Fp/merge_trains/merge_requests/59"]
    );
    let read = found.unwrap().unwrap();
    assert_eq!((read.number(), read.state()), (59, QueueState::Merged));
    let (_, none) = asked(project.car(59).unwrap(), &[(404, "{}")]);
    assert!(none.unwrap().is_none());
    let (_, unread) = asked(project.car(59).unwrap(), &[(200, "[]")]);
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
    assert_eq!(
        project.car(crate::MOST_NUMBER + 1).unwrap_err().reason(),
        Kind::BadName
    );
    for api in [Api::github(), Api::codeberg()] {
        let other = api.repository("a/b").unwrap();
        assert_eq!(
            other.merge_trains().unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(other.car(1).unwrap_err().reason(), Kind::Unsupported);
    }
}
