use serde_json::json;

use super::*;
use crate::api::Api;
use crate::testing::{asked, shown};

fn files(asked: &[(&str, &str)]) -> Vec<FileAt> {
    asked
        .iter()
        .map(|&(reference, path)| FileAt::new(reference, path))
        .collect()
}

/// The query and the variables of the request `flow` asks.
fn queried_as(mut flow: ReadingTexts) -> (String, Value) {
    let (url, body) = shown(&flow.start());
    assert!(url.ends_with("/graphql"), "{url}");
    (
        body["query"].as_str().unwrap().to_owned(),
        body["variables"].clone(),
    )
}

#[test]
fn github_reads_each_file_by_an_expression_under_an_alias() {
    let repository = Api::github().repository("acme/app").unwrap();
    let asked_for = files(&[("state", "a/value"), ("c0ffee", "b/value")]);
    let (query, variables) = queried_as(repository.texts(&asked_for).unwrap());
    assert_eq!(
        query,
        "query($owner: String!, $name: String!, $f0: String!, $f1: String!) { \
         repository(owner: $owner, name: $name) { \
         f0: object(expression: $f0) { ... on Blob { text isBinary isTruncated byteSize } } \
         f1: object(expression: $f1) { ... on Blob { text isBinary isTruncated byteSize } } } }"
    );
    assert_eq!(
        variables,
        json!({ "owner": "acme", "name": "app", "f0": "state:a/value", "f1": "c0ffee:b/value" })
    );
    let blob = |text: Value, binary: bool, truncated: bool, size: Value| json!({ "text": text, "isBinary": binary, "isTruncated": truncated, "byteSize": size });
    let eight = files(&[("s", "a"); 8]);
    let data = json!({ "repository": {
        "f0": blob(json!("héllo"), false, false, json!(6)),
        "f1": blob(Value::Null, true, false, json!(2)),
        "f2": blob(json!("cut"), false, true, json!(9)),
        "f3": blob(json!("short"), false, false, json!(9)),
        "f4": {},
        "f5": null,
        // A blob that is binary, or cut, is not read whole, whatever its
        // text and size say.
        "f6": blob(json!("ab"), true, false, json!(2)),
        "f7": blob(json!("cut"), false, true, json!(3)),
    }});
    let read = read(Forge::GitHub, &data, &eight);
    assert_eq!(read[0].as_deref(), Some("héllo".as_bytes()));
    assert_eq!(read[1..], [None, None, None, None, None, None, None]);
    assert_eq!(
        read_none(Forge::GitHub, &json!({ "repository": null }), 2),
        2
    );
}

#[test]
fn gitlab_reads_the_blobs_of_many_paths_at_one_reference() {
    let repository = Api::gitlab().repository("group/sub/app").unwrap();
    let asked_for = files(&[("state", "a/value"), ("state", "b/value")]);
    let (query, variables) = queried_as(repository.texts(&asked_for).unwrap());
    assert_eq!(query, GITLAB);
    assert!(query.contains("project(fullPath: $path)"), "{query}");
    assert!(
        query.contains("blobs(ref: $ref, paths: $paths, first: 100)"),
        "{query}"
    );
    assert_eq!(
        variables,
        json!({ "path": "group/sub/app", "ref": "state", "paths": ["a/value", "b/value"] })
    );
    let five = files(&[("s", "a"), ("s", "b"), ("s", "c"), ("s", "d"), ("s", "e")]);
    let data = json!({ "project": { "repository": { "blobs": { "nodes": [
        { "path": "b", "rawTextBlob": "two", "size": "3" },
        { "path": "a", "rawTextBlob": "one", "size": 3 },
        { "path": "c", "rawTextBlob": null, "size": "2" },
        { "path": "d", "rawTextBlob": "four", "size": "nine" },
    ] } } } });
    let read = read(Forge::GitLab, &data, &five);
    assert_eq!(read[0].as_deref(), Some(&b"one"[..]));
    assert_eq!(read[1].as_deref(), Some(&b"two"[..]));
    assert_eq!(read[2..], [None, None, None]);
    assert_eq!(read_none(Forge::GitLab, &json!({ "project": null }), 3), 3);
}

/// How many of `count` files `data` leaves to be read through REST.
fn read_none(forge: Forge, data: &Value, count: usize) -> usize {
    read(forge, data, &vec![FileAt::new("s", "a"); count])
        .iter()
        .filter(|read| read.is_none())
        .count()
}

#[test]
fn no_query_is_asked_where_the_forge_has_none_that_reads_the_files() {
    let one = files(&[("state", "a/value")]);
    let refused = |repository: &Repository, asked_for: &[FileAt]| {
        repository.texts(asked_for).unwrap_err().reason()
    };
    let forgejo = Api::codeberg().repository("acme/app").unwrap();
    assert_eq!(refused(&forgejo, &one), Kind::Unsupported);
    let numbered = Api::gitlab().project(42).unwrap();
    assert_eq!(refused(&numbered, &one), Kind::Unsupported);
    let gitlab = Api::gitlab().repository("acme/app").unwrap();
    let mixed = files(&[("state", "a/value"), ("c0ffee", "b/value")]);
    assert_eq!(refused(&gitlab, &mixed), Kind::Unsupported);
    assert!(gitlab.texts(&mixed[..1]).is_ok());
    let github = Api::github().repository("acme/app").unwrap();
    assert_eq!(refused(&github, &[]), Kind::Empty);
    let many = vec![FileAt::new("s", "a"); MOST_TEXTS + 1];
    assert_eq!(refused(&github, &many), Kind::TooMany);
    assert!(github.texts(&many[1..]).is_ok());
    assert!(gitlab.texts(&many[1..]).is_ok());
    for (reference, path, kind) in [
        ("", "a", Kind::BadName),
        (&*"r".repeat(crate::MOST_NAME + 1), "a", Kind::BadName),
        ("s", "", Kind::BadPath),
        ("s", "a/../b", Kind::BadPath),
    ] {
        let one = [FileAt::new("s", "a"), FileAt::new(reference, path)];
        assert_eq!(refused(&github, &one), kind, "{reference:?} {path:?}");
    }
}

#[test]
fn the_flow_finds_what_the_answer_holds_of_each_file_and_is_refused_as_a_query_is() {
    let github = Api::github().repository("acme/app").unwrap();
    let two = files(&[("state", "a"), ("state", "b")]);
    let data = r#"{"data":{"repository":{"f0":{"text":"one","isBinary":false,"isTruncated":false,"byteSize":3},"f1":null}}}"#;
    let (sent, found) = asked(github.texts(&two).unwrap(), &[(200, data)]);
    assert_eq!(sent, ["POST https://api.github.com/graphql"]);
    assert_eq!(found.unwrap(), [Some(b"one".to_vec()), None]);
    let (_, refused) = asked(github.texts(&two).unwrap(), &[(403, "")]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    let declined = r#"{"data":null,"errors":[{"message":"no"}]}"#;
    let (_, refused) = asked(github.texts(&two).unwrap(), &[(200, declined)]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Declined);
    let mut flow = github.texts(&two).unwrap();
    assert!(flow.start().repeatable);
    let gitlab = Api::gitlab().repository("acme/app").unwrap();
    let blobs = r#"{"data":{"project":{"repository":{"blobs":{"nodes":[{"path":"b","rawTextBlob":"two","size":"3"}]}}}}}"#;
    let (sent, found) = asked(gitlab.texts(&two).unwrap(), &[(200, blobs)]);
    assert_eq!(sent, ["POST https://gitlab.com/api/graphql"]);
    assert_eq!(found.unwrap(), [None, Some(b"two".to_vec())]);
    let file = FileAt::new("state", "a/b");
    assert_eq!((file.reference(), file.path()), ("state", "a/b"));
}
