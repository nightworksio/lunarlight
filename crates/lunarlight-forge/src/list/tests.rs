use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Api, Limits};
use crate::issue::Issue;
use crate::release::Release;
use crate::state::Which;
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

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// The tags a listing found and whether they are all there.
type Found = Option<(Vec<String>, bool)>;

/// The tags `list` finds over `pages`, the URL of each page it asks for,
/// and whether it read them all.
fn read(
    mut list: List<Release>,
    pages: &[(u16, Option<&str>, String)],
) -> Result<(Found, Vec<String>), Error> {
    let mut answers = pages.iter().map(|(status, link, body)| {
        let linked: Vec<_> = link.iter().map(|link| ("Link", *link)).collect();
        response(*status, &linked, body)
    });
    let ran = driven(&mut list, &mut answers);
    let asked: Vec<String> = ran.sent.iter().map(url).collect();
    let Some(came) = ran.came else {
        panic!("the listing asked for more pages than were given: {asked:?}");
    };
    let found = came?.map(|listed| {
        let whole = listed.whole();
        let tags = listed
            .into_items()
            .iter()
            .map(|r| r.tag().to_owned())
            .collect();
        (tags, whole)
    });
    Ok((found, asked))
}

#[test]
fn the_next_page_is_the_one_its_link_names_wherever_among_its_links() {
    let link = r#"<https://api.github.com/repos/a/b/releases?per_page=2&page=1>; rel="prev first", <https://api.github.com/repos/a/b/releases?per_page=2&page=3>; REL="Next""#;
    let (found, asked) = read(
        github(Limits::default().page(2)).releases(),
        &[
            (200, Some(link), released(&["v3", "v2"])),
            (200, None, released(&["v1"])),
        ],
    )
    .unwrap();
    assert_eq!(
        found,
        Some((vec!["v3".into(), "v2".into(), "v1".into()], true))
    );
    assert_eq!(
        asked,
        [
            "https://api.github.com/repos/a/b/releases?per_page=2",
            "https://api.github.com/repos/a/b/releases?per_page=2&page=3"
        ]
    );
}

#[test]
fn a_relative_link_is_read_against_the_page_it_is_on() {
    let (_, asked) = read(
        github(Limits::default().page(1)).releases(),
        &[
            (
                200,
                Some(r#"</repos/a/b/releases?page=2>; rel="next""#),
                released(&["v2"]),
            ),
            (
                200,
                Some(r#"<https://api.github.com/repos/a/b/releases?page=1>; rel="prev""#),
                released(&["v1"]),
            ),
        ],
    )
    .unwrap();
    assert_eq!(asked[1], "https://api.github.com/repos/a/b/releases?page=2");
}

#[test]
fn a_next_page_the_forge_led_to_is_held_as_a_secret_but_its_origin() {
    let mut list = github(Limits::default().page(1)).releases();
    let first = list.start();
    assert_eq!(
        first.url.redacted(),
        url(&first),
        "a URL written here is plain"
    );
    let link = r#"</repos/a/b/releases?page=2&sig=s3cr3t>; rel="next""#;
    let Ok(Step::Send(next)) = list.answer(response(200, &[("Link", link)], released(&["v2"])))
    else {
        panic!("the next page was not asked for");
    };
    assert_eq!(
        url(&next),
        "https://api.github.com/repos/a/b/releases?page=2&sig=s3cr3t"
    );
    assert_eq!(
        next.url.redacted(),
        "https://api.github.com[REDACTED:a URL the service led to]"
    );
    for shown in [format!("{next:?}"), format!("{next}"), format!("{list:?}")] {
        assert!(!shown.contains("s3cr3t"), "{shown}");
    }
}

#[test]
fn a_page_with_links_but_no_next_is_the_last() {
    let (found, asked) = read(
        github(Limits::default().page(1)).releases(),
        &[(
            200,
            Some(r#"<https://api.github.com/x>; rel="prev""#),
            released(&["v1"]),
        )],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v1".into()], true)));
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_page_with_no_link_is_followed_by_its_number_where_it_is_full() {
    let (found, asked) = read(
        github(Limits::default().page(2)).releases(),
        &[
            (200, None, released(&["v4", "v3"])),
            (200, None, released(&["v2"])),
        ],
    )
    .unwrap();
    assert_eq!(found.unwrap().0.len(), 3);
    assert_eq!(
        asked[1],
        "https://api.github.com/repos/a/b/releases?per_page=2&page=2"
    );
}

#[test]
fn forgejo_is_followed_by_number_until_a_page_lists_nothing() {
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let (found, asked) = read(
        forgejo.releases(),
        &[
            (200, None, released(&["v3", "v2"])),
            (200, None, released(&["v1"])),
            (200, None, "[]".to_owned()),
        ],
    )
    .unwrap();
    assert_eq!(
        found,
        Some((vec!["v3".into(), "v2".into(), "v1".into()], true))
    );
    assert_eq!(
        asked,
        [
            "https://codeberg.org/api/v1/repos/a/b/releases?limit=50",
            "https://codeberg.org/api/v1/repos/a/b/releases?limit=50&page=2",
            "https://codeberg.org/api/v1/repos/a/b/releases?limit=50&page=3"
        ]
    );
}

#[test]
fn an_empty_page_ends_the_listing_whatever_its_link_says() {
    let (found, _) = read(
        github(Limits::default()).releases(),
        &[(
            200,
            Some(r#"<https://api.github.com/repos/a/b/releases?page=2>; rel="next""#),
            "[]".to_owned(),
        )],
    )
    .unwrap();
    assert_eq!(found, Some((vec![], true)));
}

#[test]
fn a_listing_stops_at_the_most_items_and_says_it_is_not_whole() {
    let next = r#"<https://api.github.com/repos/a/b/releases?page=2>; rel="next""#;
    let (found, asked) = read(
        github(Limits::default().items(2)).releases(),
        &[(200, Some(next), released(&["v3", "v2", "v1"]))],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v3".into(), "v2".into()], false)));
    assert_eq!(asked.len(), 1);
    // Every item, read to the last page, when that is as many as are read.
    let (found, _) = read(
        github(Limits::default().items(2)).releases(),
        &[(200, None, released(&["v2", "v1"]))],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v2".into(), "v1".into()], true)));
    // More than are read on the last page.
    let (found, _) = read(
        github(Limits::default().items(2)).releases(),
        &[(200, None, released(&["v3", "v2", "v1"]))],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v3".into(), "v2".into()], false)));
}

#[test]
fn a_listing_stops_at_the_most_pages() {
    let next = r#"<https://api.github.com/repos/a/b/releases?page=9>; rel="next""#;
    let (found, asked) = read(
        github(Limits::default().pages(2)).releases(),
        &[
            (200, Some(next), released(&["v3"])),
            (200, Some(next), released(&["v2"])),
        ],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v3".into(), "v2".into()], false)));
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_repository_that_is_not_there_lists_nothing_and_a_later_404_is_refused() {
    let (found, _) = read(
        github(Limits::default()).releases(),
        &[(404, None, String::new())],
    )
    .unwrap();
    assert_eq!(found, None);
    let next = r#"<https://api.github.com/repos/a/b/releases?page=2>; rel="next""#;
    let error = read(
        github(Limits::default()).releases(),
        &[
            (200, Some(next), released(&["v2"])),
            (404, None, String::new()),
        ],
    )
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (Kind::Answered, Some(404))
    );
}

#[test]
fn a_next_page_outside_the_api_is_refused_with_its_origin() {
    for (base, link) in [
        (
            "https://api.github.com",
            "<https://evil.example/repos/a/b/releases?page=2>; rel=next",
        ),
        (
            "https://api.github.com",
            "<https://api.github.com.evil.example/x>; rel=next",
        ),
        (
            "https://ghe.example/api/v3",
            "<https://ghe.example/other/x>; rel=next",
        ),
        (
            "https://ghe.example/api/v3",
            "<http://ghe.example/api/v3/x>; rel=next",
        ),
        // A client reads `%2e%2e` as `..`, and the path it sends climbs out
        // of the API.
        (
            "https://ghe.example/api/v3",
            "</api/v3/repos/%2e%2e/%2E%2E/%2e%2e/admin>; rel=next",
        ),
    ] {
        let repository = Api::at(Forge::GitHub, base)
            .unwrap()
            .repository("a/b")
            .unwrap();
        let error = read(
            repository.releases(),
            &[(200, Some(link), released(&["v1"]))],
        )
        .unwrap_err();
        assert_eq!(error.reason(), Kind::Elsewhere, "{link}");
        assert!(error.origin().is_some());
    }
}

#[test]
fn a_next_page_outside_the_api_ends_a_listing_that_stops_there() {
    let stopping = Limits::default().stop_outside();
    for link in [
        "<https://evil.example/repos/a/b/releases?page=2>; rel=next",
        "<https://api.github.com.evil.example/x>; rel=next",
        r#"<http://[>; rel="next""#,
    ] {
        let (found, asked) = read(
            github(stopping).releases(),
            &[(200, Some(link), released(&["v2", "v1"]))],
        )
        .unwrap();
        assert_eq!(
            found,
            Some((vec!["v2".into(), "v1".into()], false)),
            "{link}"
        );
        assert_eq!(asked.len(), 1, "{link}");
    }
    // A link below the API is followed as any listing's is.
    let below = "<https://api.github.com/repos/a/b/releases?page=2>; rel=next";
    let (found, asked) = read(
        github(stopping).releases(),
        &[
            (200, Some(below), released(&["v2"])),
            (200, None, released(&["v1"])),
        ],
    )
    .unwrap();
    assert_eq!(found, Some((vec!["v2".into(), "v1".into()], true)));
    assert_eq!(asked.len(), 2);
    // A `Link` that cannot be read says nothing of where the next page is.
    let error = read(
        github(stopping).releases(),
        &[(200, Some("next"), released(&["v1"]))],
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::BadLink);
}

#[test]
fn a_link_that_cannot_be_read_is_refused() {
    let error = read(
        github(Limits::default()).releases(),
        &[(200, Some("next"), released(&["v1"]))],
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::BadLink);
    // A next page at no origin is at none that is the API's.
    let error = read(
        github(Limits::default()).releases(),
        &[(200, Some(r#"<http://[>; rel="next""#), released(&["v1"]))],
    )
    .unwrap_err();
    assert_eq!((error.reason(), error.origin()), (Kind::Elsewhere, None));
}

#[test]
fn a_page_that_is_no_listing_is_refused() {
    let error = read(
        github(Limits::default()).releases(),
        &[(200, None, "{}".to_owned())],
    )
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Malformed);
}

#[test]
fn starting_again_reads_from_the_first_page() {
    let mut list = github(Limits::default().page(1)).releases();
    list.start();
    let next = r#"<https://api.github.com/repos/a/b/releases?page=2>; rel="next""#;
    assert!(matches!(
        list.answer(response(200, &[("Link", next)], released(&["v2"]))),
        Ok(Step::Send(_))
    ));
    let again = list.start();
    assert_eq!(
        url(&again),
        "https://api.github.com/repos/a/b/releases?per_page=1"
    );
    let first = r#"<https://api.github.com/repos/a/b/releases?page=1>; rel="first""#;
    let Ok(Step::Done(Some(found))) =
        list.answer(response(200, &[("Link", first)], released(&["v1"])))
    else {
        panic!("not done");
    };
    assert_eq!(found.items().len(), 1);
}

#[test]
fn issues_filtered_out_still_count_toward_a_full_page() {
    let repository = Api::github()
        .limits(Limits::default().page(1))
        .repository("a/b")
        .unwrap();
    let mut list = repository.issues(Which::All);
    list.start();
    let pull = r#"[{"number":2,"title":"t","html_url":"u","state":"open","created_at":"2026-01-01T00:00:00Z","pull_request":{}}]"#;
    let Ok(Step::Send(next)) = list.answer(response(200, &[], pull)) else {
        panic!("a page of a pull request alone is still a full page");
    };
    assert!(url(&next).ends_with("&page=2"));
    let Ok(Step::Done(Some(found))) = list.answer(response(200, &[], "[]")) else {
        panic!("not done");
    };
    let found: &[Issue] = found.items();
    assert_eq!(found, []);
}

/// A page of a listing GitHub counts, as its search answers one: the
/// numbers it lists.
fn counted_page(_: Forge, body: &[u8]) -> Result<(Vec<u64>, usize), Error> {
    let page: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| Error::new(Kind::Malformed))?;
    let items: Vec<u64> = page["items"]
        .as_array()
        .map(|items| items.iter().filter_map(serde_json::Value::as_u64).collect())
        .unwrap_or_default();
    let listed = items.len();
    Ok((items, listed))
}

/// What the listing of `tail` finds over `bodies`, or none where it asks
/// for more.
fn counted_over(tail: &str, bodies: &[&str]) -> Option<Listed<u64>> {
    let mut list = List::new(&github(Limits::default()), tail, counted_page);
    let mut answers = bodies.iter().map(|body| response(200, &[], *body));
    let came = driven(&mut list, &mut answers).came?;
    came.unwrap()
}

#[test]
fn a_full_page_is_told_by_the_size_the_listing_asked_for() {
    let two = r#"{"items": [2, 1]}"#;
    // Fewer than the limits ask of a page, and as many as this one asks.
    assert_eq!(counted_over("/x?q=a&per_page=2&s=b", &[two]), None);
    let short = counted_over("/x?q=a&per_page=3&s=b", &[two]).unwrap();
    assert!(short.whole());
    // One that names no size may be cut at any.
    for bare in ["/x?q=a", "/x"] {
        assert_eq!(counted_over(bare, &[two]), None);
    }
    let asks = |tail: &str| List::new(&github(Limits::default()), tail, counted_page).page_size();
    assert_eq!((asks("/x?per_page=30"), asks("/x?limit=30")), (30, 100));
}

#[test]
fn a_listing_says_how_many_it_holds_where_its_first_page_says() {
    let pages = |first: &str| {
        let found = counted_over(
            "/x?per_page=2",
            &[first, r#"{"total_count": 9, "items": [1]}"#],
        );
        let found = found.unwrap();
        assert_eq!(found.items(), [3, 2, 1]);
        (found.total(), found.whole())
    };
    let first = |total: &str| pages(&format!(r#" {{"total_count": {total}, "items": [3, 2]}}"#));
    assert_eq!(first("3"), (Some(3), true));
    // It ends at a page with no `Link`, and the forge counts one more.
    assert_eq!(first("4"), (Some(4), false));
    // Fewer than were listed, where one was made between two pages.
    assert_eq!(first("2"), (Some(2), true));
    for unread in ["null", "\"3\"", "-1", "9007199254740992"] {
        assert_eq!(first(unread), (None, true), "{unread}");
    }
    assert_eq!(pages(r#"{"items": [3, 2]}"#), (None, true));
}

#[test]
fn a_listing_read_again_counts_its_items_from_the_first() {
    let mut list = List::new(&github(Limits::default()), "/x?per_page=2", counted_page);
    for _ in 0..2 {
        let answer = response(200, &[], r#"{"total_count": 2, "items": [1]}"#);
        let Some(Ok(Some(found))) = driven(&mut list, &mut [answer].into_iter()).came else {
            panic!("a short page ends the listing");
        };
        assert!(!found.whole());
    }
}

#[test]
fn a_listing_paged_by_number_is_counted_by_its_forge_s_header() {
    let releases = |api: Api, header: &str, total: &str| {
        let mut list = api.repository("a/b").unwrap().releases();
        list.start();
        let answer = response(200, &[(header, total)], "[]");
        match list.answer(answer) {
            Ok(Step::Done(Some(found))) => (found.total(), found.whole()),
            _ => panic!("an empty page ends the listing"),
        }
    };
    let gitlab = |total| releases(Api::gitlab(), "X-Total", total);
    assert_eq!(gitlab("42"), (Some(42), false));
    assert_eq!(gitlab("0"), (Some(0), true));
    assert_eq!(
        gitlab("9007199254740991"),
        (Some(crate::MOST_NUMBER), false)
    );
    for unread in ["", "+1", "1e3", " 4", "9007199254740992"] {
        assert_eq!(gitlab(unread), (None, true), "{unread:?}");
    }
    let forgejo = releases(Api::codeberg(), "X-Total-Count", "4");
    assert_eq!(forgejo, (Some(4), false));
    // Each forge's own alone: GitHub writes none, and one it wrote would
    // say nothing.
    for (api, header) in [
        (Api::github(), "X-Total"),
        (Api::github(), "X-Total-Count"),
        (Api::gitlab(), "X-Total-Count"),
        (Api::codeberg(), "X-Total"),
    ] {
        assert_eq!(releases(api, header, "4"), (None, true), "{header}");
    }
}

#[test]
fn a_listing_shows_where_it_is_and_not_the_query_it_asks() {
    let list = github(Limits::default().page(2)).releases();
    let shown = format!("{list:?}");
    assert!(shown.starts_with("List { "), "{shown}");
    let url = "https://api.github.com/repos/a/b/releases?[REDACTED]";
    assert_eq!(shown.matches(url).count(), 2, "{shown}");
    assert!(!shown.contains("per_page"), "{shown}");
}

#[test]
fn the_next_page_is_shown_without_its_query() {
    let next = Next::At(SecretText::plain(
        "https://forge.example/api?page=2&token=given",
    ));
    assert_eq!(
        format!("{next:?}"),
        r#"At("https://forge.example/api?[REDACTED]")"#
    );
    assert_eq!(
        format!("{:?}", Next::After("c2".to_owned())),
        r#"After("c2")"#
    );
}
