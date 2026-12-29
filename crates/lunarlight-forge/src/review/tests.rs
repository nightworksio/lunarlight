use lunarlight_http::Flow;

use super::*;
use crate::api::Api;
use crate::testing::{answered, shown};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn each_review_state_is_named_as_each_language_writes_it() {
    let names: Vec<_> = ReviewState::ALL.iter().map(|state| state.name()).collect();
    assert_eq!(
        names,
        [
            "approved",
            "changes_requested",
            "commented",
            "dismissed",
            "pending",
            "other"
        ]
    );
    for (said, state) in [
        ("APPROVED", ReviewState::Approved),
        ("CHANGES_REQUESTED", ReviewState::ChangesRequested),
        ("REQUEST_CHANGES", ReviewState::ChangesRequested),
        ("COMMENTED", ReviewState::Commented),
        ("COMMENT", ReviewState::Commented),
        ("DISMISSED", ReviewState::Dismissed),
        ("PENDING", ReviewState::Pending),
        ("REQUEST_REVIEW", ReviewState::Other),
        // As the webhook writes it.
        ("approved", ReviewState::Approved),
        ("approve", ReviewState::Other),
    ] {
        assert_eq!(ReviewState::said(said), state, "{said}");
    }
}

#[test]
fn reviews_are_asked_where_each_forge_keeps_them() {
    let url = |api: Api| {
        let repository = api.repository("a/b").unwrap();
        shown(&repository.reviews(5).unwrap().start()).0
    };
    assert_eq!(
        url(Api::github()),
        "https://api.github.com/repos/a/b/pulls/5/reviews?per_page=100"
    );
    assert_eq!(
        url(Api::gitlab()),
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/approvals"
    );
    assert_eq!(
        url(Api::codeberg()),
        "https://codeberg.org/api/v1/repos/a/b/pulls/5/reviews?limit=50"
    );
    let github = Api::github().repository("a/b").unwrap();
    let past = github.reviews(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
}

#[test]
fn a_review_is_read_as_github_and_forgejo_describe_it() {
    let body = r#"[
      {"id": 1, "user": {"login": "a", "id": 3}, "state": "APPROVED", "commit_id": "c1",
       "author_association": "MEMBER", "submitted_at": "2026-01-01T00:00:00Z"},
      {"id": 2, "user": null, "state": "DISMISSED", "commit_id": ""},
      {"id": 3, "user": {"login": "b"}, "state": "APPROVED", "commit_id": "c2",
       "official": true, "dismissed": true, "stale": false}
    ]"#;
    let read = page(Forge::GitHub, "", body.as_bytes()).unwrap();
    assert_eq!((read.listed, read.end), (3, End::Paged));
    let [first, second, third] = read.items.as_slice() else {
        panic!("three reviews");
    };
    assert_eq!(first.id(), Some(1));
    assert_eq!(first.author().and_then(Account::id), Some(3));
    assert_eq!(
        (first.state(), first.said()),
        (ReviewState::Approved, "APPROVED")
    );
    assert_eq!(first.commit(), Some("c1"));
    assert_eq!(first.association(), Some("MEMBER"));
    assert_eq!(first.official(), None);
    assert!(!first.dismissed());
    assert_eq!(
        first.submitted().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(second.state(), ReviewState::Dismissed);
    assert!(second.dismissed());
    assert_eq!(
        (second.author(), second.commit(), second.submitted()),
        (None, None, None)
    );
    // Forgejo keeps the state a dismissed review had, and flags it beside.
    assert_eq!(third.state(), ReviewState::Approved);
    assert!(third.dismissed());
    assert_eq!(third.official(), Some(true));
    let late = r#"[{"id": 1, "state": "APPROVED", "submitted_at": "then"}]"#;
    assert_eq!(
        page(Forge::Forgejo, "", late.as_bytes())
            .err()
            .map(|e| e.reason()),
        Some(Kind::Malformed)
    );
}

#[test]
fn gitlab_s_approvals_are_reviews_that_approve_no_commit() {
    let body = r#"{"approved": true, "approved_by": [
      {"user": {"username": "lead", "id": 4}}, {"user": null}
    ]}"#;
    let read = page(Forge::GitLab, "", body.as_bytes()).unwrap();
    assert_eq!((read.listed, read.end), (2, End::Last));
    let review = &read.items[0];
    assert_eq!(
        (review.state(), review.said()),
        (ReviewState::Approved, "approved")
    );
    assert_eq!(review.author().map(Account::login), Some("lead"));
    assert_eq!((review.id(), review.commit()), (None, None));
    assert_eq!(read.items[1].author(), None);
    let none = page(Forge::GitLab, "", br#"{"approved": false}"#).unwrap();
    assert_eq!(none.listed, 0);
    assert_eq!(
        page(Forge::GitLab, "", b"[]").err().map(|e| e.reason()),
        Some(Kind::Malformed)
    );
}

#[test]
fn an_approval_is_sent_at_the_head_the_caller_saw() {
    for (api, url, body) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/pulls/5/reviews",
            json!({ "event": "APPROVE", "commit_id": HEAD }),
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/pulls/5/reviews",
            json!({ "event": "APPROVE", "commit_id": HEAD }),
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/approve",
            json!({ "sha": HEAD }),
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let request = repository.approve(5, HEAD).unwrap().start();
        assert_eq!(request.method, Method::Post);
        assert_eq!(shown(&request), (url.to_owned(), body));
        for head in ["main", &HEAD.to_uppercase()] {
            let refused = repository.approve(5, head).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName);
        }
        let past = repository
            .approve(crate::MOST_NUMBER + 1, HEAD)
            .unwrap_err();
        assert_eq!(past.reason(), Kind::BadName);
    }
}

#[test]
fn an_approval_says_who_approved() {
    let github = Api::github().repository("a/b").unwrap();
    let review = r#"{"id": 1, "user": {"login": "me"}, "state": "APPROVED", "commit_id": "c"}"#;
    let approved = answered(github.approve(5, HEAD).unwrap(), 200, review).unwrap();
    let logins: Vec<_> = approved.approved_by().iter().map(Account::login).collect();
    assert_eq!(logins, ["me"]);
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let approvals = r#"{"approved_by": [{"user": {"username": "me"}}, {"user": null}]}"#;
    let approved = answered(gitlab.approve(5, HEAD).unwrap(), 201, approvals).unwrap();
    assert_eq!(approved.approved_by().len(), 1);
    let refused = answered(
        gitlab.approve(5, HEAD).unwrap(),
        401,
        r#"{"message": "401 Unauthorized"}"#,
    )
    .unwrap_err();
    assert_eq!(refused.reason(), Kind::Unauthorized);
    let unnamed = r#"{"id": 1, "user": null, "state": "APPROVED"}"#;
    let codeberg = Api::codeberg().repository("a/b").unwrap();
    let approved = answered(codeberg.approve(5, HEAD).unwrap(), 200, unnamed).unwrap();
    assert_eq!(approved.approved_by(), Vec::<Account>::new());
}
