use lunarlight_forge::Api;

use super::*;

fn asked<'a>(files: &[(&'a str, &'a str)]) -> Vec<Asked<'a>> {
    files
        .iter()
        .map(|&(reference, path)| Asked { reference, path })
        .collect()
}

#[test]
fn github_reads_each_file_by_an_expression_under_an_alias() {
    let repository = Api::github().repository("acme/app").unwrap();
    let files = asked(&[("state", "a/value"), ("c0ffee", "b/value")]);
    let (query, variables) = query(&repository, &files).unwrap();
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
    let files = asked(&[("s", "a"); 8]);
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
    let read = read(Forge::GitHub, &data, &files);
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
    let files = asked(&[("state", "a/value"), ("state", "b/value")]);
    let (query, variables) = query(&repository, &files).unwrap();
    assert!(query.contains("project(fullPath: $path)"), "{query}");
    assert!(
        query.contains("blobs(ref: $ref, paths: $paths, first: 100)"),
        "{query}"
    );
    assert_eq!(
        variables,
        json!({ "path": "group/sub/app", "ref": "state", "paths": ["a/value", "b/value"] })
    );
    let files = asked(&[("s", "a"), ("s", "b"), ("s", "c"), ("s", "d"), ("s", "e")]);
    let data = json!({ "project": { "repository": { "blobs": { "nodes": [
        { "path": "b", "rawTextBlob": "two", "size": "3" },
        { "path": "a", "rawTextBlob": "one", "size": 3 },
        { "path": "c", "rawTextBlob": null, "size": "2" },
        { "path": "d", "rawTextBlob": "four", "size": "nine" },
    ] } } } });
    let read = read(Forge::GitLab, &data, &files);
    assert_eq!(read[0].as_deref(), Some(&b"one"[..]));
    assert_eq!(read[1].as_deref(), Some(&b"two"[..]));
    assert_eq!(read[2..], [None, None, None]);
    assert_eq!(read_none(Forge::GitLab, &json!({ "project": null }), 3), 3);
}

/// How many of `count` files `data` leaves to be read through REST.
fn read_none(forge: Forge, data: &Value, count: usize) -> usize {
    let files = vec![
        Asked {
            reference: "s",
            path: "a"
        };
        count
    ];
    read(forge, data, &files)
        .iter()
        .filter(|read| read.is_none())
        .count()
}

#[test]
fn no_query_is_asked_where_the_forge_reads_the_files_through_rest_alone() {
    let one = asked(&[("state", "a/value")]);
    let forgejo = Api::codeberg().repository("acme/app").unwrap();
    assert_eq!(query(&forgejo, &one), None);
    assert_eq!(read_none(Forge::Forgejo, &json!({}), 2), 2);
    let numbered = Api::gitlab().project(42).unwrap();
    assert_eq!(query(&numbered, &one), None);
    let gitlab = Api::gitlab().repository("acme/app").unwrap();
    let mixed = asked(&[("state", "a/value"), ("c0ffee", "b/value")]);
    assert_eq!(query(&gitlab, &mixed), None);
    let github = Api::github().repository("acme/app").unwrap();
    assert_eq!(query(&github, &[]), None);
    let many = vec![
        Asked {
            reference: "s",
            path: "a"
        };
        MOST_AT_ONCE + 1
    ];
    assert_eq!(query(&github, &many), None);
    assert!(query(&github, &many[1..]).is_some());
}
