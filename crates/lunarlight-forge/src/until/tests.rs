use std::cell::RefCell;

use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Api, Limits};
use crate::package::Package;
use crate::release::Release;
use crate::testing::github;

fn released(tags: &[&str]) -> String {
    let releases: Vec<String> = tags
        .iter()
        .map(|tag| {
            format!(r#"{{"tag_name":"{tag}","html_url":"https://github.com/a/b/releases/{tag}"}}"#)
        })
        .collect();
    format!("[{}]", releases.join(","))
}

/// A page of releases, linked to the page numbered `next` where there is
/// one.
fn page(tags: &[&str], next: Option<u8>) -> (u16, Option<String>, String) {
    let link = next.map(|number| {
        format!(r#"<https://api.github.com/repos/a/b/releases?page={number}>; rel="next""#)
    });
    (200, link, released(tags))
}

/// What a read found: the tags, whether they are whole, whether the rule
/// stopped it, and whether it was cut.
type Found = Option<(Vec<String>, bool, bool, bool)>;

/// What `flow` finds over `pages`, and the URL of each page it asked for.
fn read<F>(
    mut flow: Until<Release, F>,
    pages: &[(u16, Option<String>, String)],
) -> (Found, Vec<String>)
where
    F: FnMut(&[Release]) -> Go,
{
    let mut answers = pages.iter().map(|(status, link, body)| {
        let linked: Vec<_> = link.iter().map(|link| ("Link", link.as_str())).collect();
        response(*status, &linked, body)
    });
    let ran = driven(&mut flow, &mut answers);
    let asked: Vec<String> = ran
        .sent
        .iter()
        .map(|sent| sent.url.expose().to_string())
        .collect();
    let Some(came) = ran.came else {
        panic!("the read asked for more pages than were given: {asked:?}");
    };
    let found = came.unwrap().map(|sought| {
        let (whole, stopped, cut) = (sought.whole(), sought.stopped(), sought.cut());
        let tags = sought
            .into_items()
            .iter()
            .map(|r| r.tag().to_owned())
            .collect();
        (tags, whole, stopped, cut)
    });
    (found, asked)
}

fn tags(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|tag| (*tag).to_owned()).collect()
}

#[test]
fn the_rule_is_handed_each_page_s_items_in_turn_and_stops_the_read() {
    let handed = RefCell::new(Vec::new());
    let flow = github(Limits::default())
        .releases()
        .until(5, |items: &[Release]| {
            let page: Vec<String> = items.iter().map(|r| r.tag().to_owned()).collect();
            let stop = page.contains(&"v2".to_owned());
            handed.borrow_mut().push(page);
            if stop { Go::Stop } else { Go::On }
        });
    let (found, asked) = read(
        flow,
        &[
            page(&["v4", "v3"], Some(2)),
            page(&["v2"], Some(3)),
            page(&["v1"], None),
        ],
    );
    assert_eq!(found, Some((tags(&["v4", "v3", "v2"]), false, true, false)));
    assert_eq!(
        handed.into_inner(),
        vec![tags(&["v4", "v3"]), tags(&["v2"])]
    );
    assert_eq!(
        asked,
        [
            "https://api.github.com/repos/a/b/releases?per_page=100",
            "https://api.github.com/repos/a/b/releases?page=2",
        ]
    );
}

#[test]
fn a_rule_that_goes_on_reads_the_listing_whole() {
    let flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| Go::On);
    let (found, asked) = read(flow, &[page(&["v2"], Some(2)), page(&["v1"], None)]);
    assert_eq!(found, Some((tags(&["v2", "v1"]), true, false, false)));
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_rule_that_stops_at_the_last_page_has_read_it_whole() {
    let flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| Go::Stop);
    let (found, _) = read(flow, &[page(&["v1"], None)]);
    assert_eq!(found, Some((tags(&["v1"]), true, true, false)));
}

#[test]
fn the_read_is_cut_at_the_most_pages_before_the_rule_stops_it() {
    let flow = github(Limits::default())
        .releases()
        .until(2, |_: &[Release]| Go::On);
    let (found, asked) = read(flow, &[page(&["v3"], Some(2)), page(&["v2"], Some(3))]);
    assert_eq!(found, Some((tags(&["v3", "v2"]), false, false, true)));
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_rule_that_stops_at_the_most_pages_is_not_cut() {
    let flow = github(Limits::default())
        .releases()
        .until(1, |_: &[Release]| Go::Stop);
    let (found, _) = read(flow, &[page(&["v3"], Some(2))]);
    assert_eq!(found, Some((tags(&["v3"]), false, true, false)));
}

#[test]
fn none_of_most_pages_reads_the_first() {
    let flow = github(Limits::default())
        .releases()
        .until(0, |_: &[Release]| Go::On);
    let (found, asked) = read(flow, &[page(&["v3"], Some(2))]);
    assert_eq!(found, Some((tags(&["v3"]), false, false, true)));
    assert_eq!(asked.len(), 1);
}

#[test]
fn the_api_s_most_items_and_pages_do_not_bound_it() {
    let limits = Limits::default().items(1).pages(1);
    let flow = github(limits).releases().until(3, |_: &[Release]| Go::On);
    let (found, _) = read(flow, &[page(&["v3", "v2"], Some(2)), page(&["v1"], None)]);
    assert_eq!(found, Some((tags(&["v3", "v2", "v1"]), true, false, false)));
}

#[test]
fn a_next_page_outside_the_api_where_the_limits_stop_there_cuts_it() {
    let outside = r#"<https://elsewhere.example/releases?page=2>; rel="next""#.to_owned();
    let limits = Limits::default().stop_outside();
    let flow = github(limits).releases().until(5, |_: &[Release]| Go::On);
    let (found, _) = read(flow, &[(200, Some(outside.clone()), released(&["v2"]))]);
    assert_eq!(found, Some((tags(&["v2"]), false, false, true)));
    let flow = github(limits).releases().until(5, |_: &[Release]| Go::Stop);
    let (found, _) = read(flow, &[(200, Some(outside), released(&["v2"]))]);
    assert_eq!(found, Some((tags(&["v2"]), false, true, false)));
}

#[test]
fn a_next_page_outside_the_api_is_refused_whatever_the_rule_answered() {
    let outside = r#"<https://elsewhere.example/releases?page=2>; rel="next""#;
    let mut flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| Go::Stop);
    flow.start();
    let refused = flow.answer(response(200, &[("Link", outside)], released(&["v2"])));
    assert_eq!(refused.unwrap_err().kind(), "elsewhere");
}

#[test]
fn a_repository_not_there_finds_nothing_and_hands_the_rule_nothing() {
    let handed = RefCell::new(0);
    let flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| {
            *handed.borrow_mut() += 1;
            Go::On
        });
    let (found, _) = read(flow, &[(404, None, "{}".to_owned())]);
    assert_eq!(found, None);
    assert_eq!(handed.into_inner(), 0);
}

#[test]
fn a_page_the_forge_refuses_is_refused() {
    let mut flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| Go::On);
    flow.start();
    assert!(flow.answer(response(500, &[], "{}")).is_err());
}

#[test]
fn a_read_begun_again_holds_nothing_of_the_one_before() {
    let mut flow = github(Limits::default())
        .releases()
        .until(5, |_: &[Release]| Go::On);
    flow.start();
    let next = r#"<https://api.github.com/repos/a/b/releases?page=2>; rel="next""#;
    let first = flow.answer(response(200, &[("Link", next)], released(&["v1"])));
    assert!(matches!(first, Ok(Step::Send(_))));
    assert!(flow.answer(response(500, &[], "{}")).is_err());
    flow.start();
    let Step::Done(Some(again)) = flow.answer(response(200, &[], released(&["v2"]))).unwrap()
    else {
        panic!("the read asks for more");
    };
    assert_eq!(again.items().len(), 1);
    assert_eq!(again.items()[0].tag(), "v2");
    assert!(again.whole());
}

#[test]
fn a_stamped_listing_hands_its_items_and_keeps_the_count_its_first_page_says() {
    let version = |id: u64| {
        format!(
            r#"{{"id": {id}, "type": "cargo", "name": "app", "version": "0.{id}.0", "created_at": "2026-01-0{id}T00:00:00Z", "repository": {{"full_name": "acme/app"}}, "owner": {{"login": "acme"}}}}"#
        )
    };
    let owner = Api::codeberg().organization("acme").unwrap();
    let handed = RefCell::new(Vec::new());
    let mut flow = owner.packages(None).unwrap().until(4, |items: &[Package]| {
        handed.borrow_mut().extend(items.iter().map(Package::id));
        Go::On
    });
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://codeberg.org/api/v1/packages/acme?limit=50"
    );
    let body = format!("[{},{}]", version(2), version(1));
    let Step::Send(second) = flow
        .answer(response(200, &[("X-Total-Count", "2")], &body))
        .unwrap()
    else {
        panic!("Forgejo is asked for the page after any page that lists anything");
    };
    assert_eq!(
        second.url.expose().as_str(),
        "https://codeberg.org/api/v1/packages/acme?limit=50&page=2"
    );
    let Step::Done(Some(sought)) = flow.answer(response(200, &[], "[]")).unwrap() else {
        panic!("an empty page ends the listing");
    };
    assert_eq!(handed.into_inner(), vec![2, 1]);
    assert_eq!(sought.items().len(), 2);
    assert_eq!(sought.total(), Some(2));
    assert!(sought.whole());
}

#[test]
fn its_debug_shows_the_listing_and_not_the_rule() {
    let flow = github(Limits::default())
        .releases()
        .until(3, |_: &[Release]| Go::On);
    let shown = format!("{flow:?}");
    assert!(shown.starts_with("Until { list: List {"), "{shown}");
    assert!(
        shown.contains("most: 3, pages: 0, found: [], .."),
        "{shown}"
    );
}
