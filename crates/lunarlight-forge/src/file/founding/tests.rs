use lunarlight_encoding::encode_base64;
use lunarlight_http::Request;
use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::file::{MOST_INLINE_TEXT, MOST_TREE_ENTRIES, MOST_TREE_TEXT};
use crate::testing::{asked, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

#[test]
fn a_branch_is_made_of_more_files_than_a_change_writes_in_three_requests() {
    let files = (0..250).fold(Files::new("Publish"), |files, at| {
        files.hold(&format!("p/{at}"), at.to_string())
    });
    let flow = github().found_branch("pages", &files).unwrap();
    let (sent, found) = asked(
        flow,
        &[
            (201, r#"{"sha":"t1"}"#),
            (201, r#"{"sha":"c1"}"#),
            (201, "{}"),
        ],
    );
    assert_eq!(found.unwrap().commit(), "c1");
    let api = "POST https://api.github.com/repos/a/b/git";
    assert_eq!(
        sent,
        [
            format!("{api}/trees"),
            format!("{api}/commits"),
            format!("{api}/refs"),
        ]
    );
}

#[test]
fn what_a_file_holds_is_shown_nowhere() {
    let files = Files::new("Publish").hold("a", "hunter2");
    let mut flow = github().found_branch("pages", &files).unwrap();
    let tree: Request = flow.start();
    assert!(!format!("{tree:?}").contains("hunter2"));
    assert!(!format!("{flow:?}").contains("hunter2"));
    assert_eq!(shown(&tree).1["tree"][0]["content"], "hunter2");
}

#[test]
fn a_flow_started_again_makes_every_blob_again() {
    let files = Files::new("Publish").hold("a", vec![0xff]).hold("b", "1");
    let mut flow = github().found_branch("pages", &files).unwrap();
    let blob = shown(&flow.start());
    assert!(blob.0.ends_with("/git/blobs"));
    assert_eq!(shown(&flow.start()), blob);
}

#[test]
fn files_that_make_no_first_commit_are_refused() {
    let one = || Files::new("Publish").hold("a", "1");
    let refused = |name: &str, files: &Files| {
        let refused = github().found_branch(name, files).unwrap_err();
        refused.reason()
    };
    assert_eq!(refused("a..b", &one()), Kind::BadName);
    assert_eq!(refused("", &one()), Kind::BadName);
    assert_eq!(refused("pages", &Files::new("Publish")), Kind::Empty);
    assert_eq!(
        refused("pages", &Files::new(" ").hold("a", "1")),
        Kind::Empty
    );
    assert_eq!(refused("pages", &one().hold("a", "2")), Kind::TooMany);
    assert_eq!(refused("pages", &one().hold("/b", "2")), Kind::BadPath);
    let gone = Files::new("Publish").remove("a");
    assert_eq!(refused("pages", &gone), Kind::Empty);
    assert!(github().found_branch("pages", &one().remove("b")).is_ok());
    assert!(
        first(github().found_branch("pages", &one()).unwrap())
            .url
            .expose()
            .ends_with("/git/trees")
    );
}

#[test]
fn a_tree_past_what_one_request_takes_is_made_on_the_one_before() {
    let files = (0..MOST_TREE_ENTRIES.saturating_add(1))
        .fold(Files::new("Publish"), |files, at| {
            files.hold(&format!("p/{at}"), "x")
        });
    let long = "y".repeat(MOST_INLINE_TEXT.saturating_add(1));
    let files = files.hold("long", long.as_str());
    let flow = github().found_branch("pages", &files).unwrap();
    let mut flow = flow;
    let blob = shown(&flow.start());
    assert!(blob.0.ends_with("/git/blobs"));
    assert_eq!(blob.1["content"], encode_base64(long.as_bytes()));
    let answer = |body: &str| response(201, &[], body.to_owned());
    let Ok(Step::Send(first)) = flow.answer(answer(r#"{"sha":"b1"}"#)) else {
        panic!("the tree is asked for");
    };
    let (url, body) = shown(&first);
    assert!(url.ends_with("/git/trees"));
    assert!(body.get("base_tree").is_none());
    assert_eq!(body["tree"].as_array().unwrap().len(), MOST_TREE_ENTRIES);
    let Ok(Step::Send(second)) = flow.answer(answer(r#"{"sha":"t1"}"#)) else {
        panic!("the rest of the tree is asked for");
    };
    let (url, body) = shown(&second);
    assert!(url.ends_with("/git/trees"));
    assert_eq!(body["base_tree"], "t1");
    assert_eq!(
        body["tree"],
        json!([
            {
                "path": format!("p/{MOST_TREE_ENTRIES}"), "mode": "100644", "type": "blob",
                "content": "x",
            },
            { "path": "long", "mode": "100644", "type": "blob", "sha": "b1" },
        ])
    );
    let Ok(Step::Send(commit)) = flow.answer(answer(r#"{"sha":"t2"}"#)) else {
        panic!("the commit is asked for");
    };
    assert_eq!(shown(&commit).1["tree"], "t2");
}

#[test]
fn a_tree_is_cut_where_its_text_would_pass_what_one_request_takes() {
    let piece = "z".repeat(MOST_INLINE_TEXT);
    let files = (0..5).fold(Files::new("Publish"), |files, at| {
        files.hold(&format!("p/{at}"), piece.as_str())
    });
    let mut flow = github().found_branch("pages", &files).unwrap();
    let (_, body) = shown(&flow.start());
    let held = MOST_TREE_TEXT.div_ceil(MOST_INLINE_TEXT);
    assert_eq!(body["tree"].as_array().unwrap().len(), held);
}

#[test]
fn gitlab_and_forgejo_make_it_in_one_commit_of_an_empty_repository() {
    let files = (0..150).fold(Files::new("Publish"), |files, at| {
        files.hold(&format!("p/{at}"), at.to_string())
    });
    for (api, read, made, path) in [
        (
            Api::gitlab(),
            r#"{"id":1,"empty_repo":true}"#,
            r#"{"id":"c1"}"#,
            "/repository/commits",
        ),
        (
            Api::codeberg(),
            r#"{"empty":true}"#,
            r#"{"commit":{"sha":"c1"}}"#,
            "/contents",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let flow = repository.found_branch("pages", &files).unwrap();
        let (sent, found) = asked(flow, &[(200, read), (201, made)]);
        assert_eq!(found.unwrap().commit(), "c1");
        assert_eq!(sent.len(), 2);
        assert!(sent[0].starts_with("GET "));
        assert!(
            sent[1].starts_with("POST ") && sent[1].ends_with(path),
            "{sent:?}"
        );
        let mut flow = repository.found_branch("pages", &files).unwrap();
        flow.start();
        let Ok(Step::Send(whole)) = flow.answer(response(200, &[], read.to_owned())) else {
            panic!("the commit is asked for");
        };
        let (_, body) = shown(&whole);
        let listed = body.get("actions").or_else(|| body.get("files")).unwrap();
        assert_eq!(listed.as_array().unwrap().len(), 150);
        assert_eq!(body["branch"], "pages");
        assert!(!format!("{whole:?}").contains("p/149"));

        let refused = asked(
            repository.found_branch("pages", &files).unwrap(),
            &[(200, read.replace("true", "false").as_str())],
        );
        assert_eq!(refused.1.unwrap_err().reason(), Kind::Unsupported);
        let missing = asked(
            repository.found_branch("pages", &files).unwrap(),
            &[(404, "{}")],
        );
        assert_eq!(missing.1.unwrap_err().reason(), Kind::Missing);
    }
}
