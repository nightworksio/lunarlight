use lunarlight_http::Request;

use super::*;
use crate::api::Api;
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
    for api in [Api::gitlab(), Api::codeberg()] {
        let other = api.repository("a/b").unwrap();
        let refused = other.found_branch("pages", &one()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    assert!(
        first(github().found_branch("pages", &one()).unwrap())
            .url
            .expose()
            .ends_with("/git/trees")
    );
}
