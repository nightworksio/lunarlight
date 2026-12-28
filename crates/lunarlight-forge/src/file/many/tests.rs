use super::*;
use crate::api::Api;
use lunarlight_testkit::exchange::response;
use serde_json::json;

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

/// GitHub's answer that holds the file `f0`, a plain one of `one`, changed
/// as `change` changes it.
fn answering(change: impl Fn(&mut Value)) -> String {
    let mut entry = json!({ "type": "blob", "mode": 0o100_644, "object": {
        "oid": "s", "text": "one", "isBinary": false, "isTruncated": false, "byteSize": 3,
    } });
    change(&mut entry);
    json!({ "data": { "repository": { "object": { "f0": entry } } } }).to_string()
}

/// What the flow of one file finds after the query answers `body`, or the
/// URL it asks next.
fn after(body: &str) -> Result<Vec<FileRead>, String> {
    let mut flow = github().read_files("main", &["a"]).unwrap();
    flow.start();
    match flow.answer(response(200, &[], body)).unwrap() {
        Step::Done(found) => Ok(found),
        Step::Send(request) => Err(request.url.expose().to_string()),
    }
}

#[test]
fn a_plain_file_the_query_holds_whole_is_taken_and_any_other_is_read_by_itself() {
    let found = after(&answering(|_| {})).unwrap();
    let [read] = found.as_slice() else {
        panic!("one file is found: {found:?}");
    };
    let file = read.clone().into_file().unwrap();
    assert_eq!((file.path(), file.sha()), ("a", "s"));
    assert_eq!((file.revision().as_str(), file.etag()), ("s", None));
    assert_eq!(file.content(), b"one");
    let changes: [fn(&mut Value); 8] = [
        |entry| entry["type"] = json!("tree"),
        |entry| entry["mode"] = json!(LINK),
        |entry| entry["mode"] = Value::Null,
        |entry| entry["object"]["isBinary"] = json!(true),
        |entry| entry["object"]["isTruncated"] = json!(true),
        |entry| entry["object"]["byteSize"] = json!(4),
        |entry| entry["object"]["oid"] = Value::Null,
        |entry| entry["object"] = Value::Null,
    ];
    for change in changes {
        let body = answering(change);
        assert_eq!(
            after(&body).unwrap_err(),
            "https://api.github.com/repos/a/b/contents/a?ref=main",
            "{body}"
        );
    }
}

#[test]
fn a_query_reads_as_many_files_as_one_may_and_no_more() {
    let paths: Vec<String> = (0..=MOST_TEXTS).map(|at| format!("p/{at}")).collect();
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut flow = github().read_files("main", &paths[1..]).unwrap();
    let request = flow.start();
    assert_eq!(
        request.url.expose().as_str(),
        "https://api.github.com/graphql"
    );
    assert!(request.repeatable);
    let refused = github().read_files("main", &paths).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooMany);
}

#[test]
fn a_flow_started_again_reads_every_file_again() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let mut flow = gitlab.read_files("main", &["a", "b"]).unwrap();
    for _ in 0..2 {
        let first = flow.start();
        assert!(first.url.expose().contains("/files/a?"));
        let step = flow.answer(response(404, &[], "")).unwrap();
        assert!(matches!(step, Step::Send(next) if next.url.expose().contains("/files/b?")));
    }
    let step = flow.answer(response(404, &[], "")).unwrap();
    let Step::Done(found) = step else {
        panic!("a file is asked again");
    };
    assert_eq!(found, [FileRead::Nothing, FileRead::Nothing]);
}

#[test]
fn what_was_read_is_named_and_shows_no_content() {
    let file = after(&answering(|_| {})).unwrap().remove(0);
    let shown = format!("{file:?}");
    assert!(shown.contains("3 bytes"), "{shown}");
    assert!(!shown.contains("\"one\""), "{shown}");
    for (read, name) in [
        (file, "file"),
        (FileRead::Nothing, "nothing"),
        (FileRead::NotAFile, "not_a_file"),
        (FileRead::TooLong, "too_long"),
    ] {
        assert_eq!(read.name(), name);
        assert_eq!(read.into_file().is_some(), name == "file");
    }
}
