use super::*;
use crate::testing::{asked, shown};

fn github() -> Repository {
    Api::github().repository("acme/app").unwrap()
}

#[test]
fn whether_a_pull_request_waits_in_the_queue_is_asked_of_github_s_graphql_api() {
    let mut flow = github().in_merge_queue(5).unwrap();
    let request = flow.start();
    assert_eq!(
        shown(&request),
        (
            "https://api.github.com/graphql".to_owned(),
            json!({ "query": IN_QUEUE, "variables": { "owner": "acme", "name": "app", "number": 5 } })
        )
    );
    let waits = r#"{"data": {"repository": {"pullRequest": {"isInMergeQueue": true}}}}"#;
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(200, waits)]);
    assert_eq!(found.unwrap(), Some(true));
    let free = r#"{"data": {"repository": {"pullRequest": {"isInMergeQueue": false}}}}"#;
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(200, free)]);
    assert_eq!(found.unwrap(), Some(false));
    for gone in [
        r#"{"data": {"repository": {"pullRequest": null}}, "errors": [{"type": "NOT_FOUND", "path": ["repository", "pullRequest"]}]}"#,
        r#"{"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"]}]}"#,
        r#"{"data": {"repository": null}}"#,
    ] {
        let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(200, gone)]);
        assert_eq!(found.unwrap(), None, "{gone}");
    }
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(404, "{}")]);
    assert_eq!(found.unwrap(), None);
    let refused = r#"{"data": null, "errors": [{"type": "FORBIDDEN", "message": "no"}, {"type": "NOT_FOUND"}]}"#;
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(200, refused)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Declined);
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(401, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Unauthorized);
    let (_, found) = asked(github().in_merge_queue(5).unwrap(), &[(200, "[]")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn whether_a_pull_request_waits_is_github_s_alone() {
    for api in [Api::gitlab(), Api::codeberg()] {
        let repository = api.repository("acme/app").unwrap();
        let refused = repository.in_merge_queue(5).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    let past = github().in_merge_queue(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
}

#[test]
fn whether_the_api_takes_a_mutation_is_read_from_its_schema() {
    let mut flow = Api::github().graphql_takes("enqueuePullRequest").unwrap();
    assert_eq!(
        shown(&flow.start()),
        (
            "https://api.github.com/graphql".to_owned(),
            json!({ "query": MUTATIONS, "variables": {} })
        )
    );
    let schema = r#"{"data": {"__type": {"fields": [{"name": "addComment"}, {"name": "enqueuePullRequest"}]}}}"#;
    let (_, found) = asked(
        Api::github().graphql_takes("enqueuePullRequest").unwrap(),
        &[(200, schema)],
    );
    assert_eq!(found.unwrap(), Some(true));
    let (_, found) = asked(
        Api::gitlab().graphql_takes("enqueuePullRequest").unwrap(),
        &[(
            200,
            schema
                .replace("enqueuePullRequest", "mergeRequestAccept")
                .as_str(),
        )],
    );
    assert_eq!(found.unwrap(), Some(false));
    for none in [
        r#"{"data": {"__type": null}}"#,
        r#"{"data": {"__type": {"fields": null}}}"#,
    ] {
        let (_, found) = asked(Api::github().graphql_takes("x").unwrap(), &[(200, none)]);
        assert_eq!(found.unwrap(), Some(false), "{none}");
    }
    let (_, found) = asked(
        Api::github().graphql_takes("x").unwrap(),
        &[(200, r#"{"data": null}"#)],
    );
    assert_eq!(found.unwrap(), None);
    assert_eq!(
        Api::codeberg().graphql_takes("x").unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        Api::github().graphql_takes(" ").unwrap_err().reason(),
        Kind::BadName
    );
}
