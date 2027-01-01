use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Api, Limits};
use crate::release::Release;
use crate::testing::github;

fn released(tags: &[&str]) -> String {
    let releases: Vec<String> = tags
        .iter()
        .map(|tag| format!(r#"{{"tag_name":"{tag}","html_url":"https://example/{tag}"}}"#))
        .collect();
    format!("[{}]", releases.join(","))
}

fn etag(tag: &str) -> Validators {
    Validators::given(Some(tag), None)
}

fn page(tag: &str, body: String) -> Response {
    response(200, &[("ETag", tag)], body)
}

fn unchanged() -> Response {
    response(304, &[], "")
}

/// What a relisting found, written as the tags of what it lists.
type Found = Result<Option<Relisted<String>>, Error>;

/// A request a relisting asked: its URL and its `If-None-Match`.
type Asked = (String, Option<String>);

/// What `relisting` finds over `answers`, written as the tags of what it
/// lists, and each request it asked: its URL and its `If-None-Match`.
fn read(mut relisting: Relisting<Release>, answers: Vec<Response>) -> (Found, Vec<Asked>) {
    let ran = driven(&mut relisting, &mut answers.into_iter());
    let asked = ran
        .sent
        .iter()
        .map(|request| {
            let condition = request.headers.get("If-None-Match");
            (
                request.url.expose().to_string(),
                condition.map(|value| value.expose().to_string()),
            )
        })
        .collect();
    let Some(came) = ran.came else {
        panic!("the relisting asked for more pages than were given: {asked:?}");
    };
    let found = came.map(|found| {
        found.map(|relisted| match relisted {
            Relisted::Unchanged => Relisted::Unchanged,
            Relisted::Listed { listed, validators } => {
                let whole = listed.whole();
                let tags = listed
                    .into_items()
                    .iter()
                    .map(|release| release.tag().to_owned())
                    .collect();
                Relisted::Listed {
                    listed: Listed::new(tags, whole),
                    validators,
                }
            }
        })
    });
    (found, asked)
}

const FIRST: &str = "https://api.github.com/repos/a/b/releases?per_page=2";

fn at(number: usize) -> String {
    format!("{FIRST}&page={number}")
}

fn listed(tags: &[&str], whole: bool, validators: &[&str]) -> Relisted<String> {
    Relisted::Listed {
        listed: Listed::new(tags.iter().map(|tag| (*tag).to_owned()).collect(), whole),
        validators: validators.iter().map(|tag| etag(tag)).collect(),
    }
}

#[test]
fn pages_that_did_not_change_and_none_added_are_unchanged() {
    let releases = github(Limits::default().page(2)).releases();
    let relisting = releases
        .relisted(vec![etag("\"1\""), etag("\"2\"")])
        .unwrap();
    let (found, asked) = read(
        relisting,
        vec![unchanged(), unchanged(), page("\"3\"", released(&[]))],
    );
    assert_eq!(found.unwrap(), Some(Relisted::Unchanged));
    assert_eq!(
        asked,
        [
            (FIRST.to_owned(), Some("\"1\"".to_owned())),
            (at(2), Some("\"2\"".to_owned())),
            (at(3), None),
        ]
    );
}

#[test]
fn a_listing_that_ended_with_the_pages_named_asks_for_none_past_them() {
    let relisting = |validators| {
        let releases = github(Limits::default().page(2)).releases();
        releases.relisted(validators).unwrap().ended()
    };
    let known = || vec![etag("\"1\""), etag("\"2\"")];
    let (found, asked) = read(relisting(known()), vec![unchanged(), unchanged()]);
    assert_eq!(found.unwrap(), Some(Relisted::Unchanged));
    assert_eq!(asked.len(), 2);
    // The last page named changed: it is read, and what is past it.
    let (found, asked) = read(
        relisting(known()),
        vec![
            unchanged(),
            page("\"3\"", released(&["v2", "v1"])),
            page("\"4\"", released(&["v4", "v3"])),
            page("\"5\"", released(&["v0"])),
        ],
    );
    let all = ["v4", "v3", "v2", "v1", "v0"];
    let tags = ["\"4\"", "\"3\"", "\"5\""];
    assert_eq!(found.unwrap(), Some(listed(&all, true, &tags)));
    assert_eq!(asked.len(), 4);
    // Given no validators there is no page it ended with.
    let (found, _) = read(
        relisting(Vec::new()),
        vec![page("\"1\"", released(&["v1"]))],
    );
    assert_eq!(found.unwrap(), Some(listed(&["v1"], true, &["\"1\""])));
}

#[test]
fn the_pages_before_one_that_changed_are_asked_again_and_the_rest_whatever_they_hold() {
    let releases = github(Limits::default().page(2)).releases();
    let relisting = releases
        .relisted(vec![etag("\"1\""), etag("\"2\"")])
        .unwrap();
    let (found, asked) = read(
        relisting,
        vec![
            unchanged(),
            page("\"5\"", released(&["v3", "v2"])),
            page("\"4\"", released(&["v5", "v4"])),
            page("\"6\"", released(&["v1"])),
        ],
    );
    assert_eq!(
        found.unwrap(),
        Some(listed(
            &["v5", "v4", "v3", "v2", "v1"],
            true,
            &["\"4\"", "\"5\"", "\"6\""]
        ))
    );
    assert_eq!(
        asked,
        [
            (FIRST.to_owned(), Some("\"1\"".to_owned())),
            (at(2), Some("\"2\"".to_owned())),
            (FIRST.to_owned(), None),
            (at(3), None),
        ]
    );
}

#[test]
fn a_page_added_past_those_named_reads_them_again() {
    let releases = github(Limits::default().page(2)).releases();
    let relisting = releases.relisted(vec![etag("\"1\"")]).unwrap();
    let (found, asked) = read(
        relisting,
        vec![
            unchanged(),
            page("\"2\"", released(&["v1"])),
            page("\"1\"", released(&["v3", "v2"])),
        ],
    );
    assert_eq!(
        found.unwrap(),
        Some(listed(&["v3", "v2", "v1"], true, &["\"1\"", "\"2\""]))
    );
    assert_eq!(
        asked,
        [
            (FIRST.to_owned(), Some("\"1\"".to_owned())),
            (at(2), None),
            (FIRST.to_owned(), None),
        ]
    );
}

#[test]
fn given_no_validators_it_is_listed_whole() {
    let releases = github(Limits::default().page(2)).releases();
    let (found, asked) = read(
        releases.relisted(Vec::new()).unwrap(),
        vec![
            page("\"1\"", released(&["v2", "v1"])),
            page("\"2\"", released(&[])),
        ],
    );
    assert_eq!(
        found.unwrap(),
        Some(listed(&["v2", "v1"], true, &["\"1\"", "\"2\""]))
    );
    assert_eq!(asked, [(FIRST.to_owned(), None), (at(2), None)]);
}

#[test]
fn a_page_that_did_not_change_since_nothing_is_refused() {
    let releases = github(Limits::default().page(2)).releases();
    // The first page was answered with no validators, and the second with one.
    let known = vec![Validators::none(), etag("\"2\"")];
    let (found, asked) = read(releases.relisted(known).unwrap(), vec![unchanged()]);
    let refused = found.unwrap_err();
    assert_eq!(refused.reason(), Kind::Answered);
    assert_eq!(refused.status(), Some(304));
    assert_eq!(asked, [(FIRST.to_owned(), None)]);
}

#[test]
fn forgejo_reads_on_past_any_page_that_lists_something() {
    let releases = Api::codeberg().repository("a/b").unwrap().releases();
    let (found, asked) = read(
        releases.relisted(vec![etag("\"1\"")]).unwrap(),
        vec![
            page("\"2\"", released(&["v1"])),
            page("\"3\"", released(&[])),
        ],
    );
    assert_eq!(
        found.unwrap(),
        Some(listed(&["v1"], true, &["\"2\"", "\"3\""]))
    );
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_listing_not_there_finds_nothing_and_its_limits_stop_it() {
    let releases = github(Limits::default().page(2)).releases();
    let (found, _) = read(
        releases.relisted(vec![etag("\"1\"")]).unwrap(),
        vec![response(404, &[], "{}")],
    );
    assert_eq!(found.unwrap(), None);
    let releases = github(Limits::default().page(2).pages(1)).releases();
    let (found, asked) = read(
        releases.relisted(vec![etag("\"1\"")]).unwrap(),
        vec![page("\"2\"", released(&["v2", "v1"]))],
    );
    assert_eq!(
        found.unwrap(),
        Some(listed(&["v2", "v1"], false, &["\"2\""]))
    );
    assert_eq!(asked.len(), 1);
    // The pages the limits read did not change, and none past them is read.
    let releases = github(Limits::default().page(2).pages(1)).releases();
    let (found, asked) = read(
        releases.relisted(vec![etag("\"1\"")]).unwrap(),
        vec![unchanged()],
    );
    assert_eq!(found.unwrap(), Some(Relisted::Unchanged));
    assert_eq!(asked.len(), 1);
    let releases = github(Limits::default().page(2).items(1)).releases();
    let (found, _) = read(
        releases.relisted(Vec::new()).unwrap(),
        vec![page("\"2\"", released(&["v2", "v1"]))],
    );
    assert_eq!(found.unwrap(), Some(listed(&["v2"], false, &["\"2\""])));
}

#[test]
fn a_page_asked_whatever_it_holds_that_did_not_change_is_refused() {
    let releases = github(Limits::default().page(2)).releases();
    let (found, _) = read(
        releases.relisted(vec![etag("\"1\"")]).unwrap(),
        vec![page("\"2\"", released(&["v2", "v1"])), unchanged()],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn a_graphql_listing_is_not_relisted_and_starting_again_starts_afresh() {
    let owned = Api::github().organization("acme").unwrap().repositories();
    assert_eq!(
        owned.relisted(Vec::new()).unwrap_err().reason(),
        Kind::Unsupported
    );
    let releases = github(Limits::default().page(2)).releases();
    let mut relisting = releases.relisted(vec![etag("\"1\"")]).unwrap();
    let _ = relisting.start();
    let again = relisting.start();
    assert_eq!(again.url.expose().as_str(), FIRST);
}

#[test]
fn a_tree_github_answers_in_one_page_is_relisted_whole_or_cut_as_it_says() {
    for (truncated, whole) in [(false, true), (true, false)] {
        let tree = github(Limits::default()).tree("main", None).unwrap();
        let mut relisting = tree.relisted(vec![etag("\"1\"")]).unwrap();
        let body = format!(
            r#"{{"sha":"t","truncated":{truncated},"tree":[{{"path":"a","mode":"100644","type":"blob","sha":"1"}}]}}"#
        );
        let ran = driven(&mut relisting, &mut vec![page("\"2\"", body)].into_iter());
        assert_eq!(ran.sent.len(), 1, "one page is all GitHub lists");
        let found = ran.came.unwrap().unwrap().map(|relisted| match relisted {
            Relisted::Unchanged => Relisted::Unchanged,
            Relisted::Listed { listed, validators } => Relisted::Listed {
                listed: Listed::new(
                    listed
                        .items()
                        .iter()
                        .map(|entry| entry.path().to_owned())
                        .collect(),
                    listed.whole(),
                ),
                validators,
            },
        });
        assert_eq!(
            found,
            Some(listed(&["a"], whole, &["\"2\""])),
            "{truncated}"
        );
    }
}

#[test]
fn a_tree_forgejo_pages_is_relisted_to_the_page_at_which_its_pages_list_all_it_holds() {
    let entries = |paths: &[&str]| {
        let entries: Vec<String> = paths
            .iter()
            .map(|path| format!(r#"{{"path":"{path}","mode":"100644","type":"blob","sha":"1"}}"#))
            .collect();
        entries.join(",")
    };
    // Each page is `truncated` and counts the whole tree; the last is full
    // in the second case, and no page past it is asked for in either.
    for (total, last) in [(3, vec!["c"]), (4, vec!["c", "d"])] {
        let tree = Api::codeberg()
            .repository("a/b")
            .unwrap()
            .tree("main", None);
        let mut relisting = tree.unwrap().relisted(vec![etag("\"1\"")]).unwrap();
        let answers = [vec!["a", "b"], last.clone()].map(|paths| {
            format!(
                r#"{{"sha":"t","truncated":true,"total_count":{total},"tree":[{}]}}"#,
                entries(&paths)
            )
        });
        let [first, second] = answers;
        let given = vec![page("\"2\"", first), page("\"3\"", second)];
        let ran = driven(&mut relisting, &mut given.into_iter());
        assert_eq!(ran.sent.len(), 2, "{total}");
        let Some(Ok(Some(Relisted::Listed { listed, .. }))) = ran.came else {
            panic!("the relisting asked past its last page: {total}");
        };
        assert_eq!(listed.items().len(), 2 + last.len());
        assert!(listed.whole(), "{total}");
    }
}

#[test]
fn a_listing_read_again_says_how_many_it_holds_as_its_first_page_says() {
    let releases = Api::gitlab().repository("a/b").unwrap().releases();
    let body =
        r#"[{"tag_name": "v2", "_links": {"self": "https://gitlab.com/a/b/-/releases/v2"}}]"#;
    let mut relisting = releases.relisted(Vec::new()).unwrap();
    let answer = response(200, &[("ETag", "\"1\""), ("X-Total", "7")], body);
    let ran = driven(&mut relisting, &mut vec![answer].into_iter());
    let Some(Ok(Some(Relisted::Listed { listed, .. }))) = ran.came else {
        panic!("a short page ends the listing");
    };
    assert_eq!((listed.items().len(), listed.total()), (1, Some(7)));
    assert!(!listed.whole());
}
