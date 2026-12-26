use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::error::Kind;
use crate::listing::{MOST_PASSED_OVER, PassedOver};
use crate::reference::MOST_NAME;
use crate::registry::{Limits, PageBy};
use crate::testing::driven;

/// The repositories `found` lists, where the registry serves a catalog.
fn names(found: Result<Option<Listing<String>>, Kind>) -> Result<Option<Vec<String>>, Kind> {
    found.map(|listing| listing.map(Listing::into_entries))
}

fn registry(limits: Limits) -> Registry {
    Registry::at("https://registry.example")
        .unwrap()
        .limits(limits)
}

fn catalog(repositories: &[&str]) -> Vec<u8> {
    serde_json::json!({ "repositories": repositories })
        .to_string()
        .into_bytes()
}

#[test]
fn the_catalog_is_paged_by_link_and_by_the_last_of_a_full_page() {
    let (found, asked) = driven(
        registry(Limits::default().page(2)).catalog(),
        vec![
            response(
                200,
                &[("Link", r#"</v2/_catalog?n=2&last=acme%2Fb>; rel="next""#)],
                catalog(&["acme/a", "acme/b"]),
            ),
            response(200, &[], catalog(&["acme/c", "library/d"])),
            response(200, &[], catalog(&["z"])),
        ],
    );
    assert_eq!(
        names(found),
        Ok(Some(vec![
            "acme/a".to_owned(),
            "acme/b".to_owned(),
            "acme/c".to_owned(),
            "library/d".to_owned(),
            "z".to_owned(),
        ]))
    );
    assert_eq!(
        asked,
        [
            "https://registry.example/v2/_catalog?n=2",
            "https://registry.example/v2/_catalog?n=2&last=acme%2Fb",
            "https://registry.example/v2/_catalog?n=2&last=library%2Fd",
        ]
    );
}

#[test]
fn a_catalog_ends_at_an_empty_or_short_page_and_none_served_is_none() {
    let registry = registry(Limits::default());
    for body in [catalog(&[]), b"{}".to_vec(), catalog(&["a"])] {
        let (found, asked) = driven(registry.catalog(), vec![response(200, &[], body)]);
        assert!(matches!(found, Ok(Some(_))));
        assert_eq!(asked.len(), 1);
    }
    let (found, _) = driven(registry.catalog(), vec![response(404, &[], "")]);
    assert_eq!(found, Ok(None));
}

#[test]
fn a_catalog_that_cannot_be_read_is_refused() {
    let registry = registry(Limits::default().page(2).repositories(3));
    for (answers, kind) in [
        // A name passed over is listed once as any other, and counts to
        // the most that are read.
        (
            vec![
                response(200, &[], catalog(&["a", "Acme/App"])),
                response(200, &[], catalog(&["Acme/App"])),
            ],
            Kind::Repeated,
        ),
        (
            vec![
                response(200, &[], catalog(&["a", "B"])),
                response(200, &[], catalog(&["C", "d"])),
            ],
            Kind::TooMany,
        ),
        (vec![response(200, &[], "[]")], Kind::Malformed),
        (vec![response(500, &[], "")], Kind::Answered),
        (
            vec![
                response(200, &[], catalog(&["a", "b"])),
                response(200, &[], catalog(&["b", "c"])),
            ],
            Kind::Repeated,
        ),
        (
            vec![
                response(200, &[], catalog(&["a", "b"])),
                response(200, &[], catalog(&["c", "d"])),
            ],
            Kind::TooMany,
        ),
        (
            vec![response(
                200,
                &[("Link", r#"<https://evil.example/v2/_catalog>; rel="next""#)],
                catalog(&["a"]),
            )],
            Kind::Elsewhere,
        ),
    ] {
        let (found, _) = driven(registry.catalog(), answers);
        assert_eq!(found.map(|_| ()), Err(kind));
    }
}

#[test]
fn a_name_that_is_no_repository_is_passed_over_and_told() {
    let (found, asked) = driven(
        registry(Limits::default().page(2)).catalog(),
        vec![
            response(200, &[], catalog(&["acme/a", "Acme/App"])),
            response(200, &[], catalog(&["", "acme\n/b"])),
            response(200, &[], catalog(&["z"])),
        ],
    );
    let listing = found.unwrap().unwrap();
    assert_eq!(listing.entries(), ["acme/a", "z"]);
    assert_eq!(listing.passed_over().names(), ["Acme/App", "", "acme\n/b"]);
    assert_eq!(listing.passed_over().count(), 3);
    assert!(!listing.more());
    // The page after one passed over is asked for by it.
    assert_eq!(
        asked,
        [
            "https://registry.example/v2/_catalog?n=2",
            "https://registry.example/v2/_catalog?n=2&last=Acme%2FApp",
            "https://registry.example/v2/_catalog?n=2&last=acme%0A%2Fb",
        ]
    );
}

#[test]
fn the_names_passed_over_are_kept_within_bounds() {
    let whole = "A".repeat(MOST_NAME);
    // The first `é` ends a byte past the bound, so the name is cut before it.
    let long = format!("{}éé", "B".repeat(MOST_NAME - 1));
    let mut names = vec![whole.clone(), long];
    names.extend((0..MOST_PASSED_OVER).map(|name| format!("C{name}")));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (found, _) = driven(
        registry(Limits::default()).catalog(),
        vec![response(200, &[], catalog(&names))],
    );
    let listing = found.unwrap().unwrap();
    let passed_over = listing.passed_over();
    assert_eq!(passed_over.count(), MOST_PASSED_OVER + 2);
    assert_eq!(passed_over.names().len(), MOST_PASSED_OVER);
    assert_eq!(passed_over.names()[0], whole);
    assert_eq!(
        passed_over.names()[1],
        format!("{}…", "B".repeat(MOST_NAME - 1))
    );
    assert_eq!(passed_over.names()[2], "C0");
    assert_eq!(MOST_PASSED_OVER, 100);
}

#[test]
fn a_catalog_of_as_many_repositories_as_are_read_is_read_whole() {
    let registry = registry(Limits::default().page(2).repositories(3));
    let (found, _) = driven(
        registry.catalog(),
        vec![
            response(200, &[], catalog(&["a", "b"])),
            response(200, &[], catalog(&["c"])),
        ],
    );
    let read = ["a", "b", "c"].map(str::to_owned).to_vec();
    assert_eq!(names(found), Ok(Some(read)));
}

#[test]
fn a_catalog_under_a_path_is_asked_below_it_and_paged_at_its_origin() {
    let under = Registry::under("https://proxy.example/registry").unwrap();
    let (found, asked) = driven(
        under.catalog(),
        vec![
            response(
                200,
                &[(
                    "Link",
                    r#"</registry/v2/_catalog?n=1000&last=a>; rel="next""#,
                )],
                catalog(&["a"]),
            ),
            response(200, &[], catalog(&[])),
        ],
    );
    assert_eq!(names(found), Ok(Some(vec!["a".to_owned()])));
    assert_eq!(
        asked,
        [
            "https://proxy.example/registry/v2/_catalog?n=1000",
            "https://proxy.example/registry/v2/_catalog?n=1000&last=a",
        ]
    );
}

#[test]
fn a_catalog_keeps_its_first_page_s_date() {
    let (found, _) = driven(
        registry(Limits::default().page(1)).catalog(),
        vec![
            response(
                200,
                &[("Date", "Sun, 06 Nov 1994 08:49:37 GMT")],
                catalog(&["a"]),
            ),
            response(
                200,
                &[("Date", "Mon, 07 Nov 1994 08:49:37 GMT")],
                catalog(&[]),
            ),
        ],
    );
    let listing = found.unwrap().unwrap();
    assert_eq!(
        listing.date(),
        Some("1994-11-06T08:49:37Z".parse().unwrap())
    );
    assert!(!listing.more());
    assert_eq!(listing.entries(), ["a"]);
    assert_eq!(listing.passed_over(), &PassedOver::default());
}

#[test]
fn a_catalog_s_first_page_is_read_alone_with_the_number_asked() {
    let registry = registry(Limits::default());
    let (found, asked) = driven(
        registry.catalog().first_page(2),
        vec![response(200, &[], catalog(&["a", "b"]))],
    );
    let listing = found.unwrap().unwrap();
    assert_eq!(listing.entries(), ["a", "b"]);
    assert!(listing.more(), "a full page says there may be more");
    assert_eq!(asked, ["https://registry.example/v2/_catalog?n=2"]);
    let (found, _) = driven(
        registry.catalog().first_page(0),
        vec![response(200, &[], catalog(&[]))],
    );
    assert!(!found.unwrap().unwrap().more());
    // Paged by `last` alone, a Link that cannot be read may name a page.
    let by_last = registry.page_by(PageBy::Last);
    let (found, asked) = driven(
        by_last.catalog().first_page(5),
        vec![response(200, &[("Link", "next")], catalog(&["a"]))],
    );
    assert!(found.unwrap().unwrap().more());
    assert_eq!(asked, ["https://registry.example/v2/_catalog?n=5"]);
}

#[test]
fn a_catalog_asks_its_token_for_the_catalog_s_scope() {
    let registry = registry(Limits::default());
    let mut flow = registry.catalog();
    flow.start();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="registry:catalog:*""#;
    let asked = flow
        .answer(response(401, &[("WWW-Authenticate", challenge)], ""))
        .unwrap();
    let Step::Send(token) = asked else {
        panic!("a token is asked for");
    };
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?service=registry.example&scope=registry%3Acatalog%3A*"
    );
    let Step::Send(again) = flow.answer(response(200, &[], r#"{"token":"t"}"#)).unwrap() else {
        panic!("the catalog is asked for again");
    };
    assert_eq!(header(&again, "Authorization").as_deref(), Some("Bearer t"));
}

#[test]
fn a_catalog_led_to_a_signed_page_prints_no_signature() {
    let registry = registry(Limits::default());
    let mut flow = registry.catalog();
    flow.start();
    let led = response(
        200,
        &[("Link", r#"</v2/_catalog?n=1&sig=s3cr3t>; rel="next""#)],
        catalog(&["a"]),
    );
    assert!(matches!(flow.answer(led), Ok(Step::Send(_))));
    for shown in [format!("{flow:?}"), format!("{flow:#?}")] {
        assert!(shown.starts_with("Catalog {"), "{shown}");
        assert!(shown.contains("first: false"), "{shown}");
        assert!(!shown.contains("s3cr3t"), "{shown}");
    }
}

#[test]
#[should_panic(expected = "asked for more than was answered")]
fn a_test_that_answers_less_than_the_flow_asks_fails() {
    let _ = driven(registry(Limits::default()).catalog(), Vec::new());
}
