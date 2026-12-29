use lunarlight_http::{Flow, Step};
use lunarlight_testkit::exchange::response;

use super::*;
use crate::api::{Api, Limits};
use crate::error::Kind;
use crate::testing::asked;

const TREES: &str = "GET https://codeberg.org/api/v1/repos/a/b/git/trees/main";
const COMMIT: &str = "GET https://codeberg.org/api/v1/repos/a/b/git/commits/main";
const UNREAD: (u16, &str) = (400, r#"{"message":"sha not found"}"#);

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

/// A tree that lists `path` alone, of git's `kind`.
fn tree(path: &str, kind: &str) -> String {
    format!(
        r#"{{"sha":"t","truncated":false,"tree":[{{"path":"{path}","mode":"040000","type":"{kind}","sha":"1"}}]}}"#
    )
}

/// The first page of a tree of two entries, which lists `path` alone, of
/// git's `kind`: Forgejo says it is `truncated` and counts both.
fn longer(path: &str, kind: &str) -> String {
    format!(
        r#"{{"sha":"t","truncated":true,"total_count":2,"tree":[{{"path":"{path}","mode":"040000","type":"{kind}","sha":"1"}}]}}"#
    )
}

/// What a tree that lists nothing is written as.
const NONE: &str = r#"{"sha":"t","truncated":false,"tree":[]}"#;

/// The paths of the entries found, or nothing where none were.
fn paths(found: Option<Listed<Entry>>) -> Option<Vec<String>> {
    let paths = |listed: Listed<Entry>| {
        let entries = listed.items().iter();
        entries.map(|entry| entry.path().to_owned()).collect()
    };
    found.map(paths)
}

#[test]
fn what_a_forge_reads_or_says_is_not_there_is_asked_for_alone() {
    let on = [
        (Api::github(), "/git/trees/main:d", [404, 422]),
        (
            Api::gitlab(),
            "/repository/tree?path=d&ref=main&per_page=100",
            [404, 404],
        ),
        (Api::codeberg(), "/git/trees/main:d?per_page=50", [404, 404]),
    ];
    for (api, tail, absent) in on {
        let repository = api.repository("a/b").unwrap();
        for status in absent {
            let flow = repository.confirmed_directory("main", Some("d")).unwrap();
            let (sent, came) = asked(flow, &[(status, "{}")]);
            assert_eq!(came.unwrap(), None, "{status}");
            assert_eq!(sent.len(), 1);
            assert!(sent[0].ends_with(tail), "{sent:?}");
        }
    }
    // Another forge's `400` is its refusal.
    for api in [Api::github(), Api::gitlab()] {
        let repository = api.repository("a/b").unwrap();
        let flow = repository.confirmed_directory("main", Some("d")).unwrap();
        let (sent, came) = asked(flow, &[UNREAD]);
        assert_eq!(came.unwrap_err().status(), Some(400));
        assert_eq!(sent.len(), 1);
    }
    let page = tree("x", "tree");
    let deep = forgejo().confirmed_tree("main", Some("d")).unwrap();
    let (sent, came) = asked(deep, &[(200, &page)]);
    assert_eq!(paths(came.unwrap()), Some(vec!["d/x".to_owned()]));
    assert_eq!(sent, [format!("{TREES}:d?recursive=true&per_page=50")]);
}

#[test]
fn a_tree_forgejo_does_not_read_is_nothing_where_the_directory_above_names_none() {
    // Something else, and a file at its name: neither is a directory there.
    for listed in [tree("c", "tree"), tree("b", "blob"), tree("b", "commit")] {
        let flow = forgejo().confirmed_tree("main", Some("a/b")).unwrap();
        let (sent, came) = asked(flow, &[UNREAD, (200, &listed)]);
        assert_eq!(came.unwrap(), None, "{listed}");
        assert_eq!(
            sent,
            [
                format!("{TREES}:a/b?recursive=true&per_page=50"),
                format!("{TREES}:a?per_page=50"),
            ]
        );
    }
    // The one above it is not read either, and the root names none.
    let flow = forgejo().confirmed_tree("main", Some("a/b")).unwrap();
    let listed = tree("b", "tree");
    let (sent, came) = asked(flow, &[UNREAD, UNREAD, (200, &listed)]);
    assert_eq!(came.unwrap(), None);
    assert_eq!(sent[2], format!("{TREES}?per_page=50"));
    // Three deep, each directory is asked for by its whole path.
    let flow = forgejo().confirmed_tree("main", Some("a/b/c")).unwrap();
    let listed = tree("x", "tree");
    let (sent, came) = asked(flow, &[UNREAD, UNREAD, (200, &listed)]);
    assert_eq!(came.unwrap(), None);
    assert_eq!(
        sent,
        [
            format!("{TREES}:a/b/c?recursive=true&per_page=50"),
            format!("{TREES}:a/b?per_page=50"),
            format!("{TREES}:a?per_page=50"),
        ]
    );
    // The one above it is not there, as another status says.
    let flow = forgejo().confirmed_tree("main", Some("a/b")).unwrap();
    let (sent, came) = asked(flow, &[UNREAD, (404, "{}")]);
    assert_eq!(came.unwrap(), None);
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_tree_forgejo_does_not_read_is_refused_where_a_directory_above_names_it() {
    let refused = |path: &str, answers: &[(u16, &str)]| {
        let flow = forgejo().confirmed_tree("main", Some(path)).unwrap();
        let (sent, came) = asked(flow, answers);
        assert_eq!(sent.len(), answers.len(), "{sent:?}");
        let error = came.unwrap_err();
        assert_eq!(error.reason(), Kind::Answered);
        assert_eq!(error.status(), Some(400));
        assert!(error.to_string().contains("sha not found"), "{error}");
    };
    let other = (400, r#"{"message":"another refusal"}"#);
    let named = tree("b", "tree");
    refused("a/b", &[UNREAD, (200, &named)]);
    // On a later page of the directory above, and by the one above that.
    let first = longer("c", "tree");
    let later = r#"{"sha":"t","truncated":true,"total_count":2,"tree":[{"path":"b","mode":"040000","type":"tree","sha":"1"}]}"#;
    refused("a/b", &[UNREAD, (200, &first), (200, later)]);
    let above = tree("a", "tree");
    refused("a/b", &[UNREAD, other, (200, &above)]);
}

#[test]
fn a_directory_above_that_is_longer_than_is_read_confirms_nothing() {
    let limited = Api::codeberg().limits(Limits::default().items(1));
    let repository = limited.repository("a/b").unwrap();
    let refusal = |listed: &str| {
        let flow = repository.confirmed_directory("main", Some("d")).unwrap();
        let (sent, came) = asked(flow, &[UNREAD, (200, listed)]);
        assert_eq!(sent.len(), 2);
        came
    };
    assert_eq!(
        refusal(&longer("c", "tree")).unwrap_err().status(),
        Some(400)
    );
    // What it names is said, whatever follows it.
    assert_eq!(refusal(&longer("d", "blob")).unwrap(), None);
}

#[test]
fn a_root_forgejo_does_not_read_is_nothing_only_where_the_commit_is_not_there() {
    let root = || forgejo().confirmed_tree("main", None).unwrap();
    let (sent, came) = asked(root(), &[UNREAD, (404, "{}")]);
    assert_eq!(came.unwrap(), None);
    assert_eq!(
        sent,
        [
            format!("{TREES}?recursive=true&per_page=50"),
            COMMIT.to_owned()
        ]
    );
    // The commit is there, so its tree was not read.
    let (_, came) = asked(root(), &[UNREAD, (200, "{}")]);
    assert_eq!(came.unwrap_err().status(), Some(400));
    // Nothing is known of the commit.
    let (_, came) = asked(root(), &[UNREAD, (503, "{}")]);
    let error = came.unwrap_err();
    assert_eq!(error.status(), Some(503));
    assert!(error.transient());
    // From a directory, through each above it.
    let flow = forgejo().confirmed_tree("main", Some("a/b")).unwrap();
    let (sent, came) = asked(flow, &[UNREAD, UNREAD, UNREAD, (404, "{}")]);
    assert_eq!(came.unwrap(), None);
    assert_eq!(sent[3], COMMIT);
}

#[test]
fn what_is_refused_of_a_directory_above_is_the_refusal() {
    let flow = forgejo().confirmed_tree("main", Some("a/b")).unwrap();
    let (_, came) = asked(flow, &[UNREAD, (503, "{}")]);
    assert_eq!(came.unwrap_err().status(), Some(503));
    let named = forgejo().confirmed_tree("", None).unwrap_err();
    assert_eq!(named.reason(), Kind::BadName);
    let placed = forgejo().confirmed_directory("main", Some("/d"));
    assert_eq!(placed.unwrap_err().reason(), Kind::BadPath);
}

#[test]
fn a_flow_started_again_asks_for_the_tree_first() {
    let mut flow = forgejo().confirmed_directory("main", Some("d")).unwrap();
    flow.start();
    let step = flow.answer(response(400, &[], "{}")).unwrap();
    assert!(matches!(step, Step::Send(_)));
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://codeberg.org/api/v1/repos/a/b/git/trees/main:d?per_page=50"
    );
    let step = flow.answer(response(200, &[], NONE)).unwrap();
    let Step::Done(Some(listed)) = step else {
        panic!("a tree of no entry was listed: {step:?}");
    };
    assert_eq!(listed.items(), []);
}
