use lunarlight_http::Flow;
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::{self, done, response};
use serde_json::json;

use super::*;
use crate::api::{Api, Limits};
use crate::testing::{answered, first, found, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("a/b").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

/// What GitHub and Forgejo answer for a file holding `content`.
fn content(sha: &str, content: &[u8]) -> String {
    let text = encoded(content);
    let (head, tail) = text.split_at(text.len() / 2);
    json!({ "type": "file", "sha": sha, "size": content.len(), "content": format!("{head}\n{tail}\n") })
        .to_string()
}

#[test]
fn a_file_is_asked_for_at_its_branch_each_forge_its_own_way() {
    let cases = [
        (
            github(),
            "https://api.github.com/repos/a/b/contents/dir/a%20b.json?ref=feature%2Fx",
        ),
        (
            forgejo(),
            "https://codeberg.org/api/v1/repos/a/b/contents/dir/a%20b.json?ref=feature%2Fx",
        ),
        (
            gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/files/dir%2Fa%20b.json?ref=feature%2Fx",
        ),
    ];
    for (repository, url) in cases {
        let request = first(repository.file("feature/x", "dir/a b.json").unwrap());
        assert_eq!(request.method, Method::Get);
        assert_eq!(shown(&request), (url.to_owned(), Value::Null));
    }
}

#[test]
fn a_file_is_read_with_its_sha_and_what_replaces_it() {
    let bytes = [0, 0xff, b'\n', 0x80, b'x'];
    for repository in [github(), forgejo()] {
        let read = repository.file("main", "a/b").unwrap();
        let file = answered(read, 200, &content("b1", &bytes))
            .unwrap()
            .unwrap();
        assert_eq!(file.path(), "a/b");
        assert_eq!(file.sha(), "b1");
        assert_eq!(file.revision(), &Revision::new("b1"));
        assert_eq!(file.content(), bytes);
        assert_eq!(file.into_content(), bytes);
        let empty = json!({ "type": "file", "sha": "e", "size": 0, "content": "" }).to_string();
        let read = repository.file("main", "a/b").unwrap();
        assert_eq!(
            answered(read, 200, &empty).unwrap().unwrap().into_content(),
            b""
        );
        let gone = answered(repository.file("main", "a/b").unwrap(), 404, "");
        assert_eq!(gone.unwrap(), None);
    }
    let lab = json!({
        "blob_id": "b2", "last_commit_id": "c2", "size": 2, "encoding": "base64",
        "content": encoded(b"hi"),
    });
    let file = answered(gitlab().file("main", "x").unwrap(), 200, &lab.to_string());
    let file = file.unwrap().unwrap();
    assert_eq!((file.sha(), file.revision().as_str()), ("b2", "c2"));
    assert_eq!(file.content(), b"hi");
    assert!(!format!("{file:?}").contains("hi"));
    assert!(format!("{file:?}").contains("2 bytes"));
}

#[test]
fn what_is_not_a_file_s_contents_is_refused() {
    let cases = [
        (github(), "[]", Kind::NotAFile),
        (
            github(),
            r#"{"type":"dir","sha":"d","size":0}"#,
            Kind::NotAFile,
        ),
        (
            forgejo(),
            r#"{"type":"symlink","sha":"l","size":3}"#,
            Kind::NotAFile,
        ),
        (github(), r#"{"type":"file","sha":"s"}"#, Kind::Malformed),
        (
            github(),
            r#"{"type":"file","sha":"s","size":9,"content":"aGk="}"#,
            Kind::Malformed,
        ),
        (
            forgejo(),
            r#"{"type":"file","sha":"s","size":2,"content":"!!"}"#,
            Kind::Malformed,
        ),
        (
            forgejo(),
            r#"{"type":"file","sha":"s","size":2,"content":null}"#,
            Kind::TooLong,
        ),
        (
            gitlab(),
            r#"{"blob_id":"b","last_commit_id":"c","size":2,"encoding":"text","content":"hi"}"#,
            Kind::Malformed,
        ),
        (gitlab(), "{}", Kind::Malformed),
    ];
    for (repository, body, kind) in cases {
        let read = repository.file("main", "x").unwrap();
        assert_eq!(
            answered(read, 200, body).unwrap_err().reason(),
            kind,
            "{body}"
        );
    }
    let refused = answered(github().file("main", "x").unwrap(), 401, "");
    assert_eq!(refused.unwrap_err().reason(), Kind::Unauthorized);
}

#[test]
fn github_s_file_past_what_its_answer_holds_is_read_from_its_blob() {
    let mut read = github().file("main", "big").unwrap();
    read.start();
    let without = r#"{"type":"file","sha":"b9","size":3,"content":"","encoding":"none"}"#;
    let Step::Send(blob) = read.answer(response(200, &[], without)).unwrap() else {
        panic!("the blob is not asked for");
    };
    assert_eq!(
        blob.url.expose().as_str(),
        "https://api.github.com/repos/a/b/git/blobs/b9"
    );
    assert_eq!(
        blob.headers
            .get("accept")
            .map(|value| value.expose().to_string()),
        Some(GITHUB_RAW.to_owned())
    );
    let file = done(read.answer(response(200, &[], "abc")).unwrap()).unwrap();
    let file = file.unwrap();
    assert_eq!(
        (file.path(), file.sha(), file.content()),
        ("big", "b9", &b"abc"[..])
    );
    // Started again, it reads the same file, at the same path.
    read.start();
    read.answer(response(200, &[], without)).unwrap();
    let again = done(read.answer(response(200, &[], "abc")).unwrap()).unwrap();
    assert_eq!(again.as_ref().map(File::path), Some("big"));
    assert_eq!(again, Some(file));

    let mut read = github().file("main", "big").unwrap();
    read.start();
    read.answer(response(200, &[], without)).unwrap();
    let short = read.answer(response(200, &[], "ab")).unwrap_err();
    assert_eq!(short.reason(), Kind::Malformed);
    let mut read = github().file("main", "big").unwrap();
    read.start();
    read.answer(response(200, &[], without)).unwrap();
    assert!(matches!(read.start().url.expose().as_str(), url if url.contains("/contents/")));
    let file = done(read.answer(response(200, &[], content("s", b"x"))).unwrap()).unwrap();
    assert_eq!(file.unwrap().content(), b"x");

    let small = Api::github()
        .limits(Limits::default().answer(2))
        .repository("a/b")
        .unwrap();
    let over = answered(small.file("main", "big").unwrap(), 200, without).unwrap_err();
    assert_eq!((over.reason(), over.most()), (Kind::TooLong, Some(2)));
}

#[test]
fn a_path_is_names_joined_by_slashes() {
    let longest = format!("a/{}", "b".repeat(MOST_FILE_PATH - 2));
    for path in ["a", "a/b.c", ".github/x", "a..b/c", longest.as_str()] {
        assert_eq!(checked_path(path).unwrap(), path);
    }
    let long = format!("a/{}", "b".repeat(MOST_FILE_PATH - 1));
    for path in [
        "",
        "/a",
        "a/",
        "a//b",
        "./a",
        "a/../b",
        "a/\0",
        long.as_str(),
    ] {
        assert_eq!(
            checked_path(path).unwrap_err().reason(),
            Kind::BadPath,
            "{path:?}"
        );
    }
    assert_eq!(path_segments("a b/c%d/é"), "a%20b/c%25d/%C3%A9");
    let refused = github().file("main", "a//b").unwrap_err();
    assert_eq!(refused.reason(), Kind::BadPath);
    assert_eq!(github().file("", "a").unwrap_err().reason(), Kind::BadName);
}

#[test]
fn a_change_is_refused_before_it_is_sent_where_it_names_nothing_to_write() {
    let one = || Change::new("Keep it").create("a", "1");
    let many = (0..=MOST_CHANGED).fold(Change::new("m"), |change, n| {
        change.create(&format!("f{n}"), "x")
    });
    let cases = [
        ("main", Change::new("Keep it"), Kind::Empty),
        ("main", Change::new(" \n").create("a", "1"), Kind::Empty),
        ("..", one(), Kind::BadName),
        ("main", one().create("a", "2"), Kind::TooMany),
        ("main", many, Kind::TooMany),
        ("main", one().create("b/", "2"), Kind::BadPath),
        ("main", one().delete("b", Revision::new("")), Kind::BadName),
        (
            "main",
            one().update("b", "2", Revision::new("r".repeat(MOST_NAME + 1))),
            Kind::BadName,
        ),
    ];
    for (branch, change, kind) in cases {
        let refused = github().commit_files(branch, &change).unwrap_err();
        assert_eq!(refused.reason(), kind, "{change:?}");
    }
    let most = (1..MOST_CHANGED).fold(one(), |change, n| change.create(&format!("f{n}"), "x"));
    assert_eq!(most.len(), MOST_CHANGED);
    assert!(github().commit_files("main", &most).is_ok());
    assert!(Change::new("m").is_empty());
    assert!(!one().is_empty());
    assert_eq!(one().message(), "Keep it");
    let named = Change::new("m")
        .create("b", "1")
        .update("a/c", "2", Revision::new("r"))
        .delete("d", Revision::new("s"));
    assert_eq!(named.paths().collect::<Vec<_>>(), ["b", "a/c", "d"]);
    assert_eq!(Change::new("m").paths().count(), 0);
}

#[test]
fn a_change_shows_no_file_s_content() {
    let change = Change::new("m")
        .create("a", "hunter2")
        .update("b", "hunter3", Revision::new("r1"))
        .delete("c", Revision::new("r2"));
    let shown = format!("{change:?}");
    assert!(!shown.contains("hunter"), "{shown}");
    for part in ["create", "update", "delete", "\"a\"", "7 bytes", "r1", "r2"] {
        assert!(shown.contains(part), "{part} in {shown}");
    }
}

/// What the first request of `change` on `repository` is sent as: its
/// method, its URL and its body.
fn sent(repository: &Repository, change: &Change) -> (Method, String, Value) {
    let request = first(repository.commit_files("main", change).unwrap());
    assert!(request.sealed || request.method == Method::Get);
    let (url, body) = shown(&request);
    (request.method, url, body)
}

#[test]
fn one_file_is_written_through_the_contents_api_on_github_and_forgejo() {
    let hi = encoded(b"hi");
    let made = Change::new("Add").create("d/a b", "hi");
    let replaced = Change::new("Change").update("x", "hi", Revision::new("s1"));
    let removed = Change::new("Drop").delete("x", Revision::new("s1"));
    let github_api = "https://api.github.com/repos/a/b/contents";
    let forgejo_api = "https://codeberg.org/api/v1/repos/a/b/contents";
    let cases = [
        (
            github(),
            &made,
            Method::Put,
            format!("{github_api}/d/a%20b"),
            json!({ "message": "Add", "branch": "main", "content": hi }),
        ),
        (
            github(),
            &replaced,
            Method::Put,
            format!("{github_api}/x"),
            json!({ "message": "Change", "branch": "main", "content": hi, "sha": "s1" }),
        ),
        (
            github(),
            &removed,
            Method::Delete,
            format!("{github_api}/x"),
            json!({ "message": "Drop", "branch": "main", "sha": "s1" }),
        ),
        (
            forgejo(),
            &made,
            Method::Post,
            format!("{forgejo_api}/d/a%20b"),
            json!({ "message": "Add", "branch": "main", "content": hi }),
        ),
        (
            forgejo(),
            &replaced,
            Method::Put,
            format!("{forgejo_api}/x"),
            json!({ "message": "Change", "branch": "main", "content": hi, "sha": "s1" }),
        ),
        (
            forgejo(),
            &removed,
            Method::Delete,
            format!("{forgejo_api}/x"),
            json!({ "message": "Drop", "branch": "main", "sha": "s1" }),
        ),
    ];
    for (repository, change, method, url, body) in cases {
        assert_eq!(sent(&repository, change), (method, url, body));
        let flow = repository.commit_files("main", change).unwrap();
        let wrote = answered(flow, 201, r#"{"content":null,"commit":{"sha":"c9"}}"#).unwrap();
        assert_eq!(wrote.commit(), "c9");
    }
}

#[test]
fn several_files_are_one_commit_on_gitlab_and_forgejo() {
    let change = Change::new("Sync")
        .create("a", "1")
        .update("b", "2", Revision::new("r1"))
        .delete("c", Revision::new("r2"));
    let (method, url, body) = sent(&gitlab(), &change);
    assert_eq!(method, Method::Post);
    assert_eq!(
        url,
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits"
    );
    assert_eq!(
        body,
        json!({ "branch": "main", "commit_message": "Sync", "actions": [
            { "action": "create", "file_path": "a", "content": encoded(b"1"), "encoding": "base64" },
            { "action": "update", "file_path": "b", "content": encoded(b"2"), "encoding": "base64", "last_commit_id": "r1" },
            { "action": "delete", "file_path": "c", "last_commit_id": "r2" },
        ] })
    );
    let wrote = answered(
        gitlab().commit_files("main", &change).unwrap(),
        201,
        r#"{"id":"c1"}"#,
    );
    assert_eq!(wrote.unwrap().commit(), "c1");
    let one = Change::new("One").delete("c", Revision::new("r2"));
    let (_, url, body) = sent(&gitlab(), &one);
    assert!(url.ends_with("/repository/commits"));
    assert_eq!(
        body["actions"],
        json!([{ "action": "delete", "file_path": "c", "last_commit_id": "r2" }])
    );

    let (method, url, body) = sent(&forgejo(), &change);
    assert_eq!(method, Method::Post);
    assert_eq!(url, "https://codeberg.org/api/v1/repos/a/b/contents");
    assert_eq!(
        body,
        json!({ "branch": "main", "message": "Sync", "files": [
            { "operation": "create", "path": "a", "content": encoded(b"1") },
            { "operation": "update", "path": "b", "content": encoded(b"2"), "sha": "r1" },
            { "operation": "delete", "path": "c", "sha": "r2" },
        ] })
    );
}

#[test]
fn a_write_the_branch_does_not_expect_is_a_conflict() {
    let change = Change::new("m").update("x", "2", Revision::new("r"));
    for (repository, status, kind) in [
        (github(), 409, Kind::Conflict),
        (github(), 422, Kind::Conflict),
        (forgejo(), 422, Kind::Conflict),
        (gitlab(), 400, Kind::Conflict),
        (gitlab(), 404, Kind::Missing),
        (forgejo(), 403, Kind::Forbidden),
    ] {
        let flow = repository.commit_files("main", &change).unwrap();
        let refused = answered(flow, status, r#"{"message":"no"}"#).unwrap_err();
        assert_eq!(refused.reason(), kind, "{status}");
    }
    let unread = answered(github().commit_files("main", &change).unwrap(), 201, "{}");
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
}

/// A request, as its method, its URL and its body.
type Asked = (Method, String, Value);

/// The method, the URL and the body of each request `flow` asks for, each
/// handed the next of `answers`, and what it found.
fn driven(mut flow: Committing, answers: &[(u16, &str)]) -> (Vec<Asked>, Result<Committed, Error>) {
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], body));
    let ran = exchange::driven(&mut flow, &mut given);
    let asked: Vec<Asked> = ran
        .sent
        .into_iter()
        .map(|request| {
            let (url, body) = shown(&request);
            (request.method, url, body)
        })
        .collect();
    match ran.came {
        Some(came) => (asked, came),
        None => panic!("the flow asked for more than was answered: {asked:?}"),
    }
}

const BRANCH: &str = r#"{"name":"main","commit":{"sha":"h1","commit":{"tree":{"sha":"t1"}}}}"#;

/// The answer to the read of the repository's node id, its branch at the
/// head, and the one that says the branch was moved from there.
const STANDS: &str = r#"{"data":{"repository":{"id":"R1","ref":{"target":{"oid":"h1"}}}}}"#;
const MOVED: &str = r#"{"data":{"updateRefs":{"clientMutationId":null}}}"#;

/// The answer to a move GitHub refused, and to a read of a branch another
/// moved.
const REFUSED: &str = r#"{"data":{"updateRefs":null},"errors":[{"message":"no such move"}]}"#;
const ELSEWHERE: &str = r#"{"data":{"repository":{"id":"R1","ref":{"target":{"oid":"h9"}}}}}"#;

fn several() -> Change {
    Change::new("Sync")
        .create("a", "1")
        .update("d/b", "2", Revision::new("r1"))
        .delete("c", Revision::new("r2"))
}

#[test]
fn several_files_on_github_are_compared_at_the_head_and_committed_from_it() {
    let flow = github().commit_files("main", &several()).unwrap();
    let (asked, found) = driven(
        flow,
        &[
            (200, BRANCH),
            (201, r#"{"sha":"b1"}"#),
            (404, ""),
            (200, r#"{"type":"file","sha":"r1"}"#),
            (200, r#"{"type":"file","sha":"r2"}"#),
            (201, r#"{"sha":"b2"}"#),
            (201, r#"{"sha":"t2"}"#),
            (201, r#"{"sha":"c2"}"#),
            (200, STANDS),
            (200, MOVED),
        ],
    );
    assert_eq!(found.unwrap().commit(), "c2");
    let api = "https://api.github.com/repos/a/b";
    let graphql = "https://api.github.com/graphql".to_owned();
    let expected = [
        (Method::Get, format!("{api}/branches/main"), Value::Null),
        (
            Method::Post,
            format!("{api}/git/blobs"),
            json!({ "content": encoded(b"1"), "encoding": "base64" }),
        ),
        (Method::Get, format!("{api}/contents/a?ref=h1"), Value::Null),
        (
            Method::Get,
            format!("{api}/contents/d/b?ref=h1"),
            Value::Null,
        ),
        (Method::Get, format!("{api}/contents/c?ref=h1"), Value::Null),
        (
            Method::Post,
            format!("{api}/git/blobs"),
            json!({ "content": encoded(b"2"), "encoding": "base64" }),
        ),
        (
            Method::Post,
            format!("{api}/git/trees"),
            json!({ "base_tree": "t1", "tree": [
            { "path": "a", "mode": "100644", "type": "blob", "sha": "b1" },
            { "path": "d/b", "mode": "100644", "type": "blob", "sha": "b2" },
            { "path": "c", "mode": "100644", "type": "blob", "sha": null },
        ] }),
        ),
        (
            Method::Post,
            format!("{api}/git/commits"),
            json!({ "message": "Sync", "tree": "t2", "parents": ["h1"] }),
        ),
        (
            Method::Post,
            graphql.clone(),
            json!({ "query": moving::READ, "variables": {
                "owner": "a", "name": "b", "ref": "refs/heads/main",
            } }),
        ),
        (
            Method::Post,
            graphql,
            json!({ "query": moving::MOVE, "variables": { "input": {
                "repositoryId": "R1",
                "refUpdates": [{
                    "name": "refs/heads/main",
                    "beforeOid": "h1",
                    "afterOid": "c2",
                    "force": false,
                }],
            } } }),
        ),
    ];
    assert_eq!(asked, expected);
}

/// The answer to the first blob, made before any file is compared.
const BLOB: (u16, &str) = (201, r#"{"sha":"b1"}"#);

#[test]
fn a_token_that_may_not_write_is_refused_before_a_file_is_compared() {
    // The first file with content is not the first of the change.
    let change = (0..90).fold(Change::new("Sync"), |change, at| {
        change.delete(&format!("old/{at}"), Revision::new("r"))
    });
    let change = change.create("new", "1");
    for (status, kind) in [(403, Kind::Forbidden), (404, Kind::Answered)] {
        let flow = github().commit_files("main", &change).unwrap();
        let (asked, found) = driven(flow, &[(200, BRANCH), (status, "")]);
        assert_eq!(found.unwrap_err().reason(), kind);
        assert_eq!(asked.len(), 2, "{status}");
        assert_eq!(
            asked[1].2,
            json!({ "content": encoded(b"1"), "encoding": "base64" })
        );
    }
}

#[test]
fn several_files_on_github_that_the_head_does_not_hold_as_expected_are_a_conflict() {
    let cases: [&[(u16, &str)]; 6] = [
        &[(200, BRANCH), BLOB, (200, r#"{"type":"file","sha":"new"}"#)],
        &[(200, BRANCH), BLOB, (404, ""), (404, "")],
        &[
            (200, BRANCH),
            BLOB,
            (404, ""),
            (200, r#"{"type":"file","sha":"r9"}"#),
        ],
        &[(200, BRANCH), BLOB, (404, ""), (200, "[]")],
        &[
            (200, BRANCH),
            BLOB,
            (404, ""),
            (200, r#"{"type":"dir","sha":"r1"}"#),
        ],
        &[
            (200, BRANCH),
            (201, r#"{"sha":"b1"}"#),
            (404, ""),
            (200, r#"{"type":"file","sha":"r1"}"#),
            (200, r#"{"type":"file","sha":"r2"}"#),
            (201, r#"{"sha":"b2"}"#),
            (201, r#"{"sha":"t2"}"#),
            (201, r#"{"sha":"c2"}"#),
            (200, STANDS),
            (200, REFUSED),
            (200, ELSEWHERE),
        ],
    ];
    for answers in cases {
        let flow = github().commit_files("main", &several()).unwrap();
        let (_, found) = driven(flow, answers);
        assert_eq!(found.unwrap_err().reason(), Kind::Conflict, "{answers:?}");
    }
    let flow = github().commit_files("main", &several()).unwrap();
    let (_, found) = driven(flow, &[(404, "")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Missing);
    let flow = github().commit_files("main", &several()).unwrap();
    let (_, found) = driven(flow, &[(200, BRANCH), BLOB, (403, "")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Forbidden);
    let flow = github().commit_files("main", &several()).unwrap();
    let (_, found) = driven(flow, &[(200, BRANCH), BLOB, (404, ""), (200, "{")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn several_files_on_github_that_write_no_blob_go_to_the_tree_at_once() {
    let change = Change::new("Drop")
        .delete("a", Revision::new("r1"))
        .delete("b", Revision::new("r2"));
    let mut flow = github().commit_files("main", &change).unwrap();
    let (asked, found) = driven(
        github().commit_files("main", &change).unwrap(),
        &[
            (200, BRANCH),
            (200, r#"{"type":"file","sha":"r1"}"#),
            (200, r#"{"type":"file","sha":"r2"}"#),
            (201, r#"{"sha":"t2"}"#),
            (201, r#"{"sha":"c2"}"#),
            (200, STANDS),
            (200, MOVED),
        ],
    );
    assert_eq!(found.unwrap().commit(), "c2");
    assert!(
        asked
            .get(3)
            .is_some_and(|(_, url, _)| url.ends_with("/git/trees"))
    );
    let shown = shown(&flow.start());
    assert!(shown.0.ends_with("/branches/main"));
}

/// What two files removed from `main` at `h1` come to where the requests after
/// the commit `c2` is made are answered `answers`: those requests, each by
/// its method and URL, and what was found.
fn from_the_commit(answers: &[(u16, &str)]) -> (Vec<String>, Result<Committed, Error>) {
    let change = Change::new("Drop")
        .delete("a", Revision::new("r1"))
        .delete("b", Revision::new("r2"));
    let mut given: Vec<(u16, &str)> = vec![
        (200, BRANCH),
        (200, r#"{"type":"file","sha":"r1"}"#),
        (200, r#"{"type":"file","sha":"r2"}"#),
        (201, r#"{"sha":"t2"}"#),
        (201, r#"{"sha":"c2"}"#),
    ];
    given.extend(answers);
    let (asked, found) = driven(github().commit_files("main", &change).unwrap(), &given);
    let after = asked
        .iter()
        .skip(5)
        .map(|(method, url, _)| format!("{} {url}", method.as_str()))
        .collect();
    (after, found)
}

const GRAPHQL: &str = "POST https://api.github.com/graphql";
const REST_MOVE: &str = "PATCH https://api.github.com/repos/a/b/git/refs/heads/main";

#[test]
fn a_branch_is_moved_through_the_git_data_api_where_graphql_refuses_the_token() {
    let gone =
        r#"{"data":{"repository":null},"errors":[{"type":"NOT_FOUND","path":["repository"]}]}"#;
    for read in [
        (401, r#"{"message":"Bad credentials"}"#),
        (
            403,
            r#"{"message":"Resource not accessible by integration"}"#,
        ),
        (404, r#"{"message":"Not Found"}"#),
        (200, r#"{"errors":[{"type":"FORBIDDEN","message":"no"}]}"#),
        (200, gone),
        (200, "<html>"),
    ] {
        let (asked, found) = from_the_commit(&[read, (200, "{}")]);
        assert_eq!(asked, [GRAPHQL, REST_MOVE], "{read:?}");
        assert_eq!(found.unwrap().commit(), "c2", "{read:?}");
        let behind = (422, r#"{"message":"Update is not a fast forward"}"#);
        let (_, found) = from_the_commit(&[read, behind]);
        assert_eq!(found.unwrap_err().reason(), Kind::Conflict, "{read:?}");
    }
}

#[test]
fn no_branch_is_moved_where_graphql_may_answer_later() {
    for (status, body, kind) in [
        (502, r#"{"message":"Bad Gateway"}"#, Kind::Answered),
        (429, "", Kind::RateLimited),
        (
            200,
            r#"{"errors":[{"type":"RATE_LIMITED"}]}"#,
            Kind::RateLimited,
        ),
    ] {
        let (asked, found) = from_the_commit(&[(status, body)]);
        assert_eq!(asked, [GRAPHQL], "{body}");
        assert_eq!(found.unwrap_err().reason(), kind, "{body}");
    }
}

#[test]
fn a_move_not_said_to_be_made_is_settled_by_where_the_branch_is() {
    let at_the_commit = r#"{"data":{"repository":{"id":"R1","ref":{"target":{"oid":"c2"}}}}}"#;
    let gone = r#"{"data":{"repository":{"id":"R1","ref":null}}}"#;
    let failed = (502, r#"{"message":"Bad Gateway"}"#);
    for (moved, read, kind) in [
        (failed, (200, STANDS), Kind::Answered),
        (failed, (200, ELSEWHERE), Kind::Conflict),
        (failed, (200, gone), Kind::Missing),
        (failed, (503, ""), Kind::Answered),
        // A move refused is one the branch did not hold still for, though
        // GitHub may read it as it was before another's write.
        ((200, REFUSED), (200, STANDS), Kind::Conflict),
        ((200, REFUSED), (503, ""), Kind::Conflict),
    ] {
        let (asked, found) = from_the_commit(&[(200, STANDS), moved, read]);
        assert_eq!(asked, [GRAPHQL, GRAPHQL, GRAPHQL], "{moved:?} {read:?}");
        assert_eq!(found.unwrap_err().reason(), kind, "{moved:?} {read:?}");
    }
    for moved in [failed, (200, REFUSED)] {
        let (_, found) = from_the_commit(&[(200, STANDS), moved, (200, at_the_commit)]);
        assert_eq!(found.unwrap().commit(), "c2", "{moved:?}");
    }
    let (_, found) = from_the_commit(&[(200, STANDS), (200, REFUSED), (200, STANDS)]);
    let refused = found.unwrap_err();
    assert_eq!(refused.status(), Some(200));
    assert_eq!(refused.said().map(Quoted::as_str), Some("no such move"));
}

#[test]
fn a_file_is_read_at_a_reference_or_on_the_default_branch() {
    let url = |read: ReadFile| first(read).url.expose().to_string();
    assert_eq!(
        url(github().file_at("a/b", None).unwrap()),
        "https://api.github.com/repos/a/b/contents/a/b"
    );
    assert_eq!(
        url(forgejo().file_at("a", Some("v1")).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/contents/a?ref=v1"
    );
    assert_eq!(
        url(gitlab().file_at("a/b", None).unwrap()),
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/files/a%2Fb?ref=HEAD"
    );
    assert_eq!(
        url(gitlab().file_at("a", Some("v1")).unwrap()),
        url(gitlab().file("v1", "a").unwrap())
    );
    let refused = github().file_at("a", Some("")).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadName);
    let refused = gitlab().file_at("a/", None).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadPath);
}

#[test]
fn a_file_carries_the_etag_it_was_answered_with() {
    let tagged = [("ETag", "W/\"e1\"")];
    let read = found(
        github().file_at("a", None).unwrap(),
        response(200, &tagged, content("s", b"x")),
    );
    let file = read.unwrap().unwrap();
    assert_eq!(file.etag(), Some("W/\"e1\""));
    assert!(format!("{file:?}").contains(r#"etag: Some("W/\"e1\"")"#));
    let untagged = answered(
        github().file_at("a", None).unwrap(),
        200,
        &content("s", b"x"),
    );
    assert_eq!(untagged.unwrap().unwrap().etag(), None);
    let lab = json!({
        "blob_id": "b2", "last_commit_id": "c2", "size": 2, "encoding": "base64",
        "content": encoded(b"hi"),
    });
    let read = found(
        gitlab().file_at("x", None).unwrap(),
        response(200, &tagged, lab.to_string()),
    );
    assert_eq!(read.unwrap().unwrap().etag(), Some("W/\"e1\""));
    let mut read = github().file("main", "big").unwrap();
    read.start();
    let without = r#"{"type":"file","sha":"b9","size":3,"content":"","encoding":"none"}"#;
    read.answer(response(200, &tagged, without)).unwrap();
    let file = done(
        read.answer(response(200, &[("ETag", "\"blob\"")], "abc"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(file.unwrap().etag(), Some("W/\"e1\""));
}

#[test]
fn several_files_on_github_are_committed_from_the_head_the_caller_names() {
    let flow = github()
        .commit_files_from("main", &several(), "h 1")
        .unwrap();
    let (asked, found) = driven(
        flow,
        &[
            (200, r#"{"sha":"h 1","tree":{"sha":"t1"}}"#),
            (201, r#"{"sha":"b1"}"#),
            (404, ""),
            (200, r#"{"type":"file","sha":"r1"}"#),
            (200, r#"{"type":"file","sha":"r2"}"#),
            (201, r#"{"sha":"b2"}"#),
            (201, r#"{"sha":"t2"}"#),
            (201, r#"{"sha":"c2"}"#),
            (200, STANDS),
            (200, MOVED),
        ],
    );
    assert_eq!(found.unwrap().commit(), "c2");
    let api = "https://api.github.com/repos/a/b";
    // The branch is never read: the commit named is, for its tree, and
    // each file is compared at it.
    let read: Vec<(Method, String)> = asked
        .iter()
        .take(5)
        .map(|(method, url, _)| (*method, url.clone()))
        .collect();
    assert_eq!(
        read,
        [
            (Method::Get, format!("{api}/git/commits/h%201")),
            (Method::Post, format!("{api}/git/blobs")),
            (Method::Get, format!("{api}/contents/a?ref=h%201")),
            (Method::Get, format!("{api}/contents/d/b?ref=h%201")),
            (Method::Get, format!("{api}/contents/c?ref=h%201")),
        ]
    );
    assert_eq!(asked[6].2["base_tree"], "t1");
    assert_eq!(asked[7].2["parents"], json!(["h 1"]));
    assert_eq!(
        asked[9].2["variables"]["input"]["refUpdates"][0]["beforeOid"],
        "h 1"
    );
    assert_eq!(asked.len(), 10);
}

#[test]
fn a_branch_that_moved_on_from_the_head_named_or_a_head_that_is_not_there_is_refused() {
    let named = || {
        github()
            .commit_files_from("main", &several(), "h1")
            .unwrap()
    };
    let ladder = [
        (200, r#"{"sha":"h1","tree":{"sha":"t1"}}"#),
        (201, r#"{"sha":"b1"}"#),
        (404, ""),
        (200, r#"{"type":"file","sha":"r1"}"#),
        (200, r#"{"type":"file","sha":"r2"}"#),
        (201, r#"{"sha":"b2"}"#),
        (201, r#"{"sha":"t2"}"#),
        (201, r#"{"sha":"c2"}"#),
        (200, STANDS),
        (200, REFUSED),
        (200, ELSEWHERE),
    ];
    let (_, moved) = driven(named(), &ladder);
    assert_eq!(moved.unwrap_err().reason(), Kind::Conflict);
    let (asked, gone) = driven(named(), &[(404, r#"{"message":"Not Found"}"#)]);
    assert_eq!(gone.unwrap_err().reason(), Kind::Missing);
    assert_eq!(asked.len(), 1);
    let (_, unread) = driven(named(), &[(200, r#"{"sha":"h1"}"#)]);
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
    let (_, differs) = driven(
        named(),
        &[ladder[0], BLOB, (200, r#"{"type":"file","sha":"r1"}"#)],
    );
    let differs = differs.unwrap_err();
    assert_eq!(
        (differs.reason(), differs.path()),
        (Kind::Conflict, Some("a"))
    );
}

#[test]
fn a_head_is_named_only_for_githubs_commit_of_several_files() {
    let one = Change::new("Sync").create("a", "1");
    let unnamed = |repository: &Repository, change: &Change| {
        shown(&first(repository.commit_files("main", change).unwrap()))
    };
    let named = |repository: &Repository, change: &Change| {
        shown(&first(
            repository.commit_files_from("main", change, "h1").unwrap(),
        ))
    };
    // One file on GitHub, and any change on GitLab and Forgejo, is compared
    // in the commit itself, and written as though no head were named.
    assert_eq!(named(&github(), &one), unnamed(&github(), &one));
    for repository in [gitlab(), forgejo()] {
        assert_eq!(
            named(&repository, &several()),
            unnamed(&repository, &several())
        );
        assert_eq!(named(&repository, &one), unnamed(&repository, &one));
    }
    assert_ne!(named(&github(), &several()), unnamed(&github(), &several()));
    // Started again, it reads the commit named again.
    let mut flow = github()
        .commit_files_from("main", &several(), "h1")
        .unwrap();
    let again = (shown(&flow.start()), shown(&flow.start()));
    assert_eq!(again.0, again.1);
    for head in ["", ".", ".."] {
        let refused = github().commit_files_from("main", &one, head).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName, "{head:?}");
    }
    let refused = github().commit_files_from("main", &Change::new("Sync"), "h1");
    assert_eq!(refused.unwrap_err().reason(), Kind::Empty);
}
