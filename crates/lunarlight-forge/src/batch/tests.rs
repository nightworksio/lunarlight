use super::*;
use crate::testing::{answered, first, shown};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const TAG_SHA: &str = "7a90000000000000000000000000000000000002";

fn github() -> Api {
    Api::github()
}

fn gitlab() -> Api {
    Api::gitlab()
}

fn kind<T: std::fmt::Debug>(read: Result<T, Error>) -> Kind {
    read.unwrap_err().reason()
}

#[test]
fn a_batch_names_each_member_as_its_forge_s_batch_does() {
    let paths = [Member::Path("acme/app")];
    let projects = [Member::Project(9)];
    assert_eq!(kind(github().batch(&projects)), Kind::Unsupported);
    assert_eq!(kind(gitlab().batch(&paths)), Kind::Unsupported);
    assert_eq!(kind(Api::codeberg().batch(&paths)), Kind::Unsupported);
    assert_eq!(kind(github().batch(&[])), Kind::Empty);
    assert_eq!(
        kind(github().batch(&[Member::Path("acme")])),
        Kind::BadRepository
    );
    for id in [0, MOST_NUMBER + 1] {
        assert_eq!(kind(gitlab().batch(&[Member::Project(id)])), Kind::BadName);
    }
    let many = vec![Member::Project(1); 101];
    assert_eq!(kind(gitlab().batch(&many)), Kind::TooMany);
    assert!(gitlab().batch(&many[..100]).is_ok());
}

#[test]
fn a_batch_asks_no_more_than_github_answers() {
    let batch = github().batch(&[Member::Path("acme/app")]).unwrap();
    assert_eq!(kind(batch.clone().releases(101)), Kind::TooMany);
    assert_eq!(kind(batch.clone().tags(101)), Kind::TooMany);
    assert!(batch.releases(100).unwrap().tags(100).is_ok());
    let many = vec![Member::Path("acme/app"); 2500];
    let batch = github().batch(&many).unwrap().releases(100).unwrap();
    assert_eq!(kind(batch.clone().tags(100)), Kind::TooMany);
    // Each member and its 100 releases and 99 tags are as many nodes as
    // GitHub answers, and no more.
    assert!(batch.tags(99).is_ok());
    let gitlab = gitlab().batch(&[Member::Project(9)]).unwrap();
    assert_eq!(kind(gitlab.tags(1)), Kind::Unsupported);
}

#[test]
fn github_is_asked_each_member_under_its_alias() {
    let batch = github()
        .batch(&[Member::Path("acme/app"), Member::Path("acme/lib")])
        .unwrap()
        .releases(5)
        .unwrap()
        .tags(3)
        .unwrap();
    let (url, body) = shown(&first(batch.clone()));
    assert_eq!(url, "https://api.github.com/graphql");
    let query = body["query"].as_str().unwrap();
    assert!(query.starts_with("query($o0: String!, $n0: String!, $o1: String!, $n1: String!) {"));
    assert!(query.contains(" m1: repository(owner: $o1, name: $n1) { databaseId url releases(first: 5, orderBy: {field: CREATED_AT, direction: DESC}) { nodes { tagName url isDraft } } refs(refPrefix: \"refs/tags/\", first: 3, orderBy: {field: TAG_COMMIT_DATE, direction: DESC})"));
    assert_eq!(body["variables"]["n1"], "lib");
    let full = shown(&first(batch.fields(Fields::Full))).1;
    assert!(full["query"].as_str().unwrap().contains(HUB_RELEASE_FULL));
    assert!(full["query"].as_str().unwrap().contains(HUB_TAG_FULL));
    let bare = shown(&first(github().batch(&[Member::Path("a/b")]).unwrap())).1;
    assert_eq!(
        bare["query"],
        "query($o0: String!, $n0: String!) { m0: repository(owner: $o0, name: $n0) { databaseId url } }"
    );
    assert!(first(github().batch(&[Member::Path("a/b")]).unwrap()).repeatable);
}

#[test]
fn gitlab_is_asked_each_project_by_its_global_id() {
    let batch = gitlab()
        .batch(&[Member::Project(9), Member::Project(12)])
        .unwrap()
        .releases(2)
        .unwrap();
    let (url, body) = shown(&first(batch.clone()));
    assert_eq!(url, "https://gitlab.com/api/graphql");
    assert_eq!(
        body["query"],
        "query($ids: [ID!]) { projects(ids: $ids, first: 2) { nodes { id webUrl releases(first: 2, sort: RELEASED_AT_DESC) { nodes { tagName upcomingRelease links { selfUrl } } } } } }"
    );
    assert_eq!(
        body["variables"]["ids"],
        serde_json::json!(["gid://gitlab/Project/9", "gid://gitlab/Project/12"])
    );
    let full = shown(&first(batch.fields(Fields::Full))).1;
    assert!(full["query"].as_str().unwrap().contains(LAB_RELEASE_FULL));
    let bare = shown(&first(gitlab().batch(&[Member::Project(9)]).unwrap())).1;
    assert_eq!(
        bare["query"],
        "query($ids: [ID!]) { projects(ids: $ids, first: 1) { nodes { id webUrl } } }"
    );
}

fn hub_batch() -> Batch {
    github()
        .batch(&[Member::Path("acme/app"), Member::Path("acme/gone")])
        .unwrap()
}

#[test]
fn github_answers_each_member_at_its_alias_and_one_not_there_is_none() {
    let body = format!(
        r#"{{"data": {{"m0": {{"databaseId": 1, "url": "https://github.com/acme/app",
            "releases": {{"nodes": [{{"tagName": "v2", "url": "https://github.com/acme/app/releases/tag/v2", "isDraft": false, "isPrerelease": true, "publishedAt": "2026-01-02T00:00:00Z"}}]}},
            "refs": {{"nodes": [
                {{"name": "v2", "target": {{"__typename": "Tag", "oid": "{TAG_SHA}", "message": "Two", "tagger": {{"date": "2026-01-02T00:00:00Z"}}, "target": {{"__typename": "Commit", "oid": "{SHA}", "committedDate": "2026-01-01T00:00:00Z"}}}}}},
                {{"name": "v1", "target": {{"__typename": "Commit", "oid": "{SHA}"}}}},
                {{"name": "tree", "target": {{"__typename": "Tree", "oid": "{SHA}"}}}},
                {{"name": "deep", "target": {{"__typename": "Tag", "oid": "{TAG_SHA}", "target": {{"__typename": "Tag", "oid": "{SHA}"}}}}}},
                {{"name": "bare", "target": null}}]}}}},
          "m1": null}},
          "errors": [{{"type": "NOT_FOUND", "path": ["m1"], "message": "Could not resolve to a Repository."}}]}}"#
    );
    let found = answered(hub_batch(), 200, &body).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1], None);
    let watched = found[0].as_ref().unwrap();
    assert_eq!(
        (watched.id(), watched.url()),
        (1, Some("https://github.com/acme/app"))
    );
    let release = &watched.releases()[0];
    assert_eq!((release.tag(), release.prerelease()), ("v2", Some(true)));
    assert_eq!(release.upcoming(), None);
    let tags: Vec<&str> = watched.tags().iter().map(Tag::name).collect();
    assert_eq!(tags, ["v2", "v1"]);
    let annotated = &watched.tags()[0];
    assert_eq!(
        (annotated.commit(), annotated.object(), annotated.message()),
        (SHA, Some(TAG_SHA), Some("Two"))
    );
    assert!(annotated.created().is_some() && annotated.committed().is_some());
    let light = &watched.tags()[1];
    assert_eq!(
        (light.object(), light.created(), light.committed()),
        (None, None, None)
    );
}

#[test]
fn github_s_answer_that_is_none_of_the_batch_is_refused() {
    for body in [
        r#"{"data": {"m0": null}}"#,
        r#"{"data": {"m0": {"databaseId": 9007199254740992, "url": null}, "m1": null}}"#,
        r#"{"data": {"m0": {"databaseId": 1, "url": null, "releases": {"nodes": [{"tagName": "v1", "url": "u", "isDraft": false, "publishedAt": "then"}]}}, "m1": null}}"#,
        r#"{"data": {"m0": null, "m0": null, "m1": null}}"#,
    ] {
        assert_eq!(
            kind(answered(hub_batch(), 200, body)),
            Kind::Malformed,
            "{body}"
        );
    }
    let refused = r#"{"data": {"m0": null, "m1": null}, "errors": [{"type": "FORBIDDEN", "path": ["m1"], "message": "no"}]}"#;
    assert_eq!(kind(answered(hub_batch(), 200, refused)), Kind::Declined);
    let gone = r#"{"data": {"m0": null, "m1": null}, "errors": [{"type": "NOT_FOUND", "path": ["m0"]}, {"type": "NOT_FOUND", "path": ["m1"]}]}"#;
    assert_eq!(answered(hub_batch(), 200, gone).unwrap(), [None, None]);
    let none = r#"{"data": null, "errors": [{"type": "NOT_FOUND", "path": ["m0"]}]}"#;
    assert_eq!(kind(answered(hub_batch(), 200, none)), Kind::Malformed);
    assert_eq!(kind(answered(hub_batch(), 401, "{}")), Kind::Unauthorized);
}

#[test]
fn gitlab_answers_each_project_it_shows_by_its_id() {
    let batch = gitlab()
        .batch(&[Member::Project(9), Member::Project(12), Member::Project(9)])
        .unwrap()
        .releases(1)
        .unwrap();
    let body = r#"{"data": {"projects": {"nodes": [{"id": "gid://gitlab/Project/9", "webUrl": "https://gitlab.com/acme/app",
        "releases": {"nodes": [{"tagName": "v1", "name": "One", "description": "d", "createdAt": "2026-01-01T00:00:00Z", "releasedAt": "2026-02-01T00:00:00Z", "upcomingRelease": true, "links": {"selfUrl": "https://gitlab.com/acme/app/-/releases/v1"}}]}}]}}}"#;
    let found = answered(batch.clone(), 200, body).unwrap();
    assert_eq!(found[1], None);
    assert_eq!(found[0], found[2]);
    let watched = found[0].as_ref().unwrap();
    assert_eq!((watched.id(), watched.tags()), (9, &[][..]));
    let release = &watched.releases()[0];
    assert_eq!(
        (release.upcoming(), release.draft(), release.body()),
        (Some(true), false, Some("d"))
    );
    assert_eq!(release.url(), "https://gitlab.com/acme/app/-/releases/v1");
    for body in [
        r#"{"data": {"projects": {"nodes": [{"id": "gid://gitlab/Group/9", "webUrl": null}]}}}"#,
        r#"{"data": null}"#,
        r#"{"data": {"projects": {"nodes": [{"id": "gid://gitlab/Project/9", "releases": {"nodes": [{"tagName": "v1", "releasedAt": "then", "links": {"selfUrl": "u"}}]}}]}}}"#,
    ] {
        assert_eq!(
            kind(answered(batch.clone(), 200, body)),
            Kind::Malformed,
            "{body}"
        );
    }
    let refused = r#"{"errors": [{"message": "no"}]}"#;
    assert_eq!(kind(answered(batch, 200, refused)), Kind::Declined);
}
