use lunarlight_secret::withheld::Quoted;

use super::*;
use crate::api::Api;
use crate::testing::{answered, shown};
use serde_json::Value as Json;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

fn repository(api: &Api) -> Repository {
    api.repository("a/b").unwrap()
}

#[test]
fn each_method_and_update_is_named_as_each_language_writes_it() {
    let names: Vec<_> = MergeMethod::ALL
        .iter()
        .map(|method| method.name())
        .collect();
    assert_eq!(names, ["merge", "squash", "rebase", "fast_forward"]);
    let names: Vec<_> = Update::ALL.iter().map(|update| update.name()).collect();
    assert_eq!(names, ["merge", "rebase"]);
}

#[test]
fn a_merge_is_sent_as_each_forge_takes_one() {
    let merge = Merge::new(MergeMethod::Squash, HEAD)
        .title("Add a thing (#5)")
        .message("Body");
    let cases = [
        (
            Api::github(),
            Method::Put,
            "https://api.github.com/repos/a/b/pulls/5/merge",
            json!({ "sha": HEAD, "merge_method": "squash",
                "commit_title": "Add a thing (#5)", "commit_message": "Body" }),
        ),
        (
            Api::codeberg(),
            Method::Post,
            "https://codeberg.org/api/v1/repos/a/b/pulls/5/merge",
            json!({ "head_commit_id": HEAD, "Do": "squash",
                "MergeTitleField": "Add a thing (#5)", "MergeMessageField": "Body" }),
        ),
        (
            Api::gitlab(),
            Method::Put,
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/merge",
            json!({ "sha": HEAD, "squash": true,
                "squash_commit_message": "Add a thing (#5)\n\nBody" }),
        ),
    ];
    for (api, method, url, body) in cases {
        let request = repository(&api).merge(5, &merge).unwrap().start();
        assert_eq!(request.method, method);
        assert_eq!(shown(&request), (url.to_owned(), body));
    }
}

#[test]
fn gitlab_takes_a_merge_s_title_or_message_alone_as_its_message() {
    let gitlab = repository(&Api::gitlab());
    let body = |merge: Merge| shown(&gitlab.merge(5, &merge).unwrap().start()).1;
    assert_eq!(
        body(Merge::new(MergeMethod::Merge, HEAD).title("T")),
        json!({ "sha": HEAD, "squash": false, "merge_commit_message": "T" })
    );
    assert_eq!(
        body(Merge::new(MergeMethod::Merge, HEAD).message("M")),
        json!({ "sha": HEAD, "squash": false, "merge_commit_message": "M" })
    );
    assert_eq!(
        body(Merge::new(MergeMethod::Merge, HEAD)),
        json!({ "sha": HEAD, "squash": false })
    );
    let github = repository(&Api::github());
    assert_eq!(
        shown(
            &github
                .merge(5, &Merge::new(MergeMethod::Rebase, HEAD).message("M"))
                .unwrap()
                .start()
        )
        .1,
        json!({ "sha": HEAD, "merge_method": "rebase", "commit_message": "M" })
    );
    let forgejo = repository(&Api::codeberg());
    assert_eq!(
        shown(
            &forgejo
                .merge(5, &Merge::new(MergeMethod::FastForward, HEAD))
                .unwrap()
                .start()
        )
        .1,
        json!({ "head_commit_id": HEAD, "Do": "fast-forward-only" })
    );
}

#[test]
fn a_merge_a_forge_has_no_call_for_is_refused_before_it_is_sent() {
    for (api, method) in [
        (Api::github(), MergeMethod::FastForward),
        (Api::gitlab(), MergeMethod::FastForward),
        (Api::gitlab(), MergeMethod::Rebase),
    ] {
        let refused = repository(&api).merge(5, &Merge::new(method, HEAD));
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    let github = repository(&Api::github());
    for head in ["main", &HEAD.to_uppercase()] {
        let refused = github.merge(5, &Merge::new(MergeMethod::Merge, head));
        assert_eq!(refused.unwrap_err().reason(), Kind::BadName);
    }
    let past = github.merge(
        crate::MOST_NUMBER + 1,
        &Merge::new(MergeMethod::Merge, HEAD),
    );
    assert_eq!(past.unwrap_err().reason(), Kind::BadName);
}

fn merged(api: &Api, status: u16, body: &str) -> Result<Merged, Error> {
    let merging = repository(api)
        .merge(5, &Merge::new(MergeMethod::Merge, HEAD))
        .unwrap();
    answered(merging, status, body)
}

#[test]
fn a_merge_says_the_commit_it_made_where_the_forge_says() {
    let github = merged(&Api::github(), 200, r#"{"sha": "m1", "merged": true}"#).unwrap();
    assert_eq!(github.sha(), Some("m1"));
    let gitlab = r#"{"iid": 5, "merge_commit_sha": null, "squash_commit_sha": "s1"}"#;
    assert_eq!(
        merged(&Api::gitlab(), 200, gitlab).unwrap().sha(),
        Some("s1")
    );
    let both = r#"{"merge_commit_sha": "m2", "squash_commit_sha": "s2"}"#;
    assert_eq!(merged(&Api::gitlab(), 200, both).unwrap().sha(), Some("m2"));
    assert_eq!(merged(&Api::gitlab(), 200, "{}").unwrap().sha(), None);
    assert_eq!(merged(&Api::codeberg(), 200, "").unwrap().sha(), None);
    assert_eq!(
        merged(&Api::github(), 200, "[]").unwrap_err().reason(),
        Kind::Malformed
    );
}

#[test]
fn a_merge_refused_says_why_by_each_forge_s_statuses() {
    for (api, status, kind) in [
        (Api::github(), 409, Kind::Conflict),
        (Api::gitlab(), 409, Kind::Conflict),
        (Api::codeberg(), 409, Kind::Conflict),
        (Api::github(), 405, Kind::Declined),
        (Api::gitlab(), 405, Kind::Declined),
        (Api::gitlab(), 406, Kind::Declined),
        (Api::codeberg(), 405, Kind::Declined),
        (Api::github(), 406, Kind::Answered),
        (Api::github(), 404, Kind::Missing),
        (Api::github(), 403, Kind::Forbidden),
    ] {
        let error = merged(
            &api,
            status,
            r#"{"message": "Pull Request is not mergeable"}"#,
        )
        .unwrap_err();
        assert_eq!(error.reason(), kind, "{status}");
        assert_eq!(error.status(), Some(status));
        assert_eq!(
            error.said().map(Quoted::as_str),
            Some("Pull Request is not mergeable")
        );
    }
    let unsaid = merged(&Api::github(), 405, "").unwrap_err();
    assert_eq!((unsaid.reason(), unsaid.said()), (Kind::Declined, None));
}

#[test]
fn a_branch_is_brought_up_to_date_as_each_forge_takes_it() {
    for (api, update, method, url, body) in [
        (
            Api::github(),
            Update::Merge,
            Method::Put,
            "https://api.github.com/repos/a/b/pulls/5/update-branch",
            json!({ "expected_head_sha": HEAD }),
        ),
        (
            Api::gitlab(),
            Update::Rebase,
            Method::Put,
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/rebase",
            Json::Null,
        ),
        (
            Api::codeberg(),
            Update::Merge,
            Method::Post,
            "https://codeberg.org/api/v1/repos/a/b/pulls/5/update?style=merge",
            Json::Null,
        ),
        (
            Api::codeberg(),
            Update::Rebase,
            Method::Post,
            "https://codeberg.org/api/v1/repos/a/b/pulls/5/update?style=rebase",
            Json::Null,
        ),
    ] {
        let request = repository(&api)
            .update_branch(5, update, HEAD)
            .unwrap()
            .start();
        assert_eq!(request.method, method);
        assert_eq!(shown(&request), (url.to_owned(), body));
    }
    for (api, update) in [
        (Api::github(), Update::Rebase),
        (Api::gitlab(), Update::Merge),
    ] {
        let refused = repository(&api).update_branch(5, update, HEAD).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    let github = repository(&Api::github());
    assert_eq!(
        github
            .update_branch(5, Update::Merge, "main")
            .unwrap_err()
            .reason(),
        Kind::BadName
    );
    let past = github.update_branch(crate::MOST_NUMBER + 1, Update::Merge, HEAD);
    assert_eq!(past.unwrap_err().reason(), Kind::BadName);
}

fn updated(api: &Api, update: Update, status: u16, body: &str) -> Result<(), Error> {
    let updating = repository(api).update_branch(5, update, HEAD).unwrap();
    answered(updating, status, body)
}

#[test]
fn an_update_that_conflicts_is_told_by_each_forge_s_answer() {
    assert_eq!(
        updated(
            &Api::github(),
            Update::Merge,
            202,
            r#"{"message": "Updating"}"#
        ),
        Ok(())
    );
    assert_eq!(updated(&Api::codeberg(), Update::Rebase, 200, ""), Ok(()));
    for (api, update, status, body, kind) in [
        (
            Api::github(),
            Update::Merge,
            422,
            r#"{"message": "merge conflict between base and head"}"#,
            Kind::Conflict,
        ),
        (
            Api::github(),
            Update::Merge,
            422,
            r#"{"message": "Merge Conflict"}"#,
            Kind::Conflict,
        ),
        (
            Api::github(),
            Update::Merge,
            422,
            r#"{"message": "expected head sha didn't match current head ref"}"#,
            Kind::Answered,
        ),
        (Api::github(), Update::Merge, 422, "", Kind::Answered),
        (Api::codeberg(), Update::Merge, 409, "", Kind::Conflict),
        (Api::gitlab(), Update::Rebase, 409, "", Kind::Answered),
        (Api::gitlab(), Update::Rebase, 404, "", Kind::Missing),
        (Api::gitlab(), Update::Rebase, 403, "", Kind::Forbidden),
    ] {
        let error = updated(&api, update, status, body).unwrap_err();
        assert_eq!(error.reason(), kind, "{status} {body}");
        assert_eq!(error.status(), Some(status));
    }
}
