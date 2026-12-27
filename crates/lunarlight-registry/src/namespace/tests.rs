use lunarlight_secret::Secret;
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::{done, header, response, sent};
use serde_json::json;

use super::*;
use crate::conditional::Revisited;
use crate::limits::Limits;
use crate::registry::PACKAGIST_LISTING_API;

fn api(registry: Registry) -> Api {
    Api::public(registry).identified("bot")
}

fn names(found: Answered<Packages>) -> Vec<(String, Option<bool>)> {
    found
        .found()
        .unwrap()
        .packages()
        .iter()
        .map(|listed| (listed.name().to_owned(), listed.private()))
        .collect()
}

fn plain(names: &[&str]) -> Vec<(String, Option<bool>)> {
    names
        .iter()
        .map(|name| ((*name).to_owned(), None))
        .collect()
}

fn org() -> String {
    r#"{"@acme/a": "write", "@ACME/b": "read", "@other/c": "write", "plain": "write"}"#.to_owned()
}

#[test]
fn an_npm_scope_lists_its_organization_s_scoped_packages_with_its_token() {
    let api = api(Registry::Npm).token(Secret::new("t")).unwrap();
    let mut flow = api
        .namespace("@acme")
        .unwrap()
        .conditional(Some("\"e\""), None);
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://registry.npmjs.org/-/org/acme/package"
    );
    assert_eq!(header(&first, "Authorization").as_deref(), Some("Bearer t"));
    assert_eq!(header(&first, "If-None-Match").as_deref(), Some("\"e\""));
    let answer = response(200, &[("ETag", "\"f\"")], org());
    let Some(Revisited::Answered(found)) = done(flow.answer(answer).unwrap()) else {
        panic!("the listing changed");
    };
    let packages = found.clone().found().unwrap();
    assert_eq!(packages.etag(), Some("\"f\""));
    assert_eq!(packages.last_modified(), None);
    assert_eq!((packages.counted(), packages.whole()), (None, true));
    assert_eq!(names(found), plain(&["@acme/a", "@ACME/b"]));
    let mut unscoped = api.namespace("@acme").unwrap().unscoped();
    unscoped.start();
    let modified = [("Last-Modified", "Wed, 21 Oct 2026 07:28:00 GMT")];
    let found = done(unscoped.answer(response(200, &modified, org())).unwrap()).unwrap();
    assert_eq!(
        found.clone().found().unwrap().last_modified(),
        Some("Wed, 21 Oct 2026 07:28:00 GMT")
    );
    assert_eq!(names(found), plain(&["@acme/a", "@ACME/b", "plain"]));
    flow.start();
    assert_eq!(
        done(flow.answer(response(304, &[], "")).unwrap()),
        Some(Revisited::Unchanged)
    );
    flow.start();
    assert_eq!(
        done(flow.answer(response(404, &[], "{}")).unwrap()),
        Some(Revisited::Answered(Answered::Missing))
    );
    for (status, kind) in [(401, Kind::Unauthorized), (403, Kind::Forbidden)] {
        flow.start();
        assert_eq!(
            flow.answer(response(status, &[], "{}"))
                .unwrap_err()
                .reason(),
            kind
        );
    }
}

#[test]
fn a_304_that_answers_no_validator_is_refused() {
    let refused = |error: Error| {
        assert_eq!(error.reason(), Kind::Answered);
        assert_eq!(error.status(), Some(304));
    };
    let mut plain = api(Registry::Npm).namespace("@acme").unwrap();
    plain.start();
    refused(plain.answer(response(304, &[], "")).unwrap_err());
    // A listing of pages is asked for whole, whatever the caller holds.
    let mut paged = api(Registry::DockerHub)
        .namespace("acme")
        .unwrap()
        .conditional(Some("\"e\""), None);
    assert_eq!(header(&paged.start(), "If-None-Match"), None);
    refused(paged.answer(response(304, &[], "")).unwrap_err());
}

#[test]
fn a_packagist_vendor_is_listed_by_packagist_org_without_the_token() {
    let api = api(Registry::Packagist).token(Secret::new("t")).unwrap();
    let mut flow = api.namespace("acme").unwrap();
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://packagist.org/packages/list.json?vendor=acme"
    );
    assert_eq!(header(&first, "Authorization"), None);
    let body = json!({"packageNames": ["acme/a", "ACME/b"]}).to_string();
    let found = done(flow.answer(response(200, &[], body)).unwrap()).unwrap();
    assert_eq!(names(found), plain(&["acme/a", "ACME/b"]));
    flow.start();
    let foreign = json!({"packageNames": ["acme/a", "evil/b"]}).to_string();
    assert_eq!(
        flow.answer(response(200, &[], foreign))
            .unwrap_err()
            .reason(),
        Kind::Outside
    );
}

#[test]
fn a_composer_repository_lists_a_vendor_s_available_packages_with_its_token() {
    let api = Api::at(Registry::Packagist, "https://repo.packagist.com/acme")
        .unwrap()
        .token(Secret::new("t"))
        .unwrap();
    let mut flow = api.namespace("acme").unwrap();
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://repo.packagist.com/acme/packages.json"
    );
    assert!(header(&first, "Authorization").is_some());
    let body = json!({"available-packages": ["Acme/A", "other/b"]}).to_string();
    let found = done(flow.answer(response(200, &[], body)).unwrap()).unwrap();
    assert_eq!(names(found), plain(&["Acme/A"]));
    flow.start();
    assert_eq!(
        flow.answer(response(200, &[], r#"{"packages": {}}"#))
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_vendor_is_listed_where_and_as_the_caller_says() {
    let mirror = |base: &str| Api::at(Registry::Packagist, base).unwrap();
    let first = |api: Api| {
        let request = api
            .token(Secret::new("t"))
            .unwrap()
            .namespace("acme")
            .unwrap()
            .start();
        let signed = header(&request, "Authorization").is_some();
        (request.url.expose().to_string(), signed)
    };
    // A mirror's caller has packagist.org list the vendor, with no token.
    let listed = mirror("https://mirror.example")
        .vendors_listed_at(PACKAGIST_LISTING_API, VendorListing::Packagist)
        .unwrap();
    assert_eq!(
        first(listed.clone()),
        (
            "https://packagist.org/packages/list.json?vendor=acme".to_owned(),
            false
        )
    );
    let mut flow = listed.namespace("acme").unwrap();
    flow.start();
    let foreign = json!({"packageNames": ["evil/b"]}).to_string();
    let refused = flow.answer(response(200, &[], foreign)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Outside);
    // The public API's vendors, listed by a repository of the caller's.
    let repository = api(Registry::Packagist)
        .vendors_listed_at("https://satis.example/", VendorListing::Repository)
        .unwrap();
    assert_eq!(
        first(repository.clone()),
        ("https://satis.example/packages.json".to_owned(), false)
    );
    let mut flow = repository.namespace("acme").unwrap();
    flow.start();
    let body = json!({"available-packages": ["acme/a", "other/b"]}).to_string();
    let found = done(flow.answer(response(200, &[], body)).unwrap()).unwrap();
    assert_eq!(names(found), plain(&["acme/a"]));
    // Below the API's own base, the token goes with it.
    let own = mirror("https://mirror.example")
        .vendors_listed_at("https://mirror.example", VendorListing::Packagist)
        .unwrap();
    assert_eq!(
        first(own),
        (
            "https://mirror.example/packages/list.json?vendor=acme".to_owned(),
            true
        )
    );
    // Said to be at a base, even Packagist's, nothing leaves it.
    assert_eq!(
        first(mirror("https://repo.packagist.org")),
        ("https://repo.packagist.org/packages.json".to_owned(), true)
    );
}

#[test]
fn a_crates_io_owner_is_found_then_its_crates_listed_page_by_page() {
    let mut flow = api(Registry::CratesIo)
        .namespace("user:BurntSushi")
        .unwrap();
    assert_eq!(
        flow.start().url.expose().as_str(),
        "https://crates.io/api/v1/users/BurntSushi"
    );
    let owner = response(200, &[], r#"{"user": {"id": 189}}"#);
    let listed = sent(flow.answer(owner).unwrap()).unwrap();
    assert_eq!(
        listed.url.expose().as_str(),
        "https://crates.io/api/v1/crates?user_id=189&per_page=100"
    );
    let page = json!({"crates": [{"name": "jiff"}], "meta": {"next_page": "?user_id=189&page=2"}});
    let next = sent(flow.answer(response(200, &[], page.to_string())).unwrap()).unwrap();
    assert_eq!(
        next.url.expose().as_str(),
        "https://crates.io/api/v1/crates?user_id=189&page=2"
    );
    let last =
        json!({"crates": [{"name": "regex"}, {"name": "jiff"}], "meta": {"next_page": null}});
    let found = done(flow.answer(response(200, &[], last.to_string())).unwrap()).unwrap();
    assert_eq!(names(found), plain(&["jiff", "regex"]));

    let mut team = api(Registry::CratesIo)
        .namespace("team:github:serde-rs:publish")
        .unwrap();
    assert_eq!(
        team.start().url.expose().as_str(),
        "https://crates.io/api/v1/teams/github%3Aserde-rs%3Apublish"
    );
    let listed = sent(
        team.answer(response(200, &[], r#"{"team": {"id": 11}}"#))
            .unwrap(),
    )
    .unwrap();
    assert!(listed.url.expose().contains("team_id=11"));
    let empty = json!({"crates": [], "meta": {"next_page": "?page=9"}});
    assert_eq!(
        names(done(team.answer(response(200, &[], empty.to_string())).unwrap()).unwrap()),
        Vec::new()
    );
    team.start();
    assert_eq!(
        done(team.answer(response(404, &[], "{}")).unwrap()),
        Some(Answered::Missing)
    );
    team.start();
    assert_eq!(
        team.answer(response(200, &[], "{}")).unwrap_err().reason(),
        Kind::Malformed
    );
}

fn repositories(names: &[(&str, bool)], next: Option<&str>) -> String {
    let results: Vec<_> = names
        .iter()
        .map(|(name, private)| {
            let (namespace, name) = name.split_once('/').unwrap();
            json!({"name": name, "namespace": namespace, "is_private": private})
        })
        .collect();
    json!({"results": results, "next": next}).to_string()
}

#[test]
fn a_docker_hub_namespace_is_listed_with_its_exchanged_token_and_whether_each_is_private() {
    let api = Api::public(Registry::DockerHub)
        .account("ci", Secret::new("dckr_pat_1"))
        .unwrap()
        .limits(Limits::new().page(2));
    let mut flow = api.namespace("acme").unwrap();
    assert_eq!(flow.start().method, lunarlight_http::Method::Post);
    let first = sent(
        flow.answer(response(200, &[], r#"{"access_token":"short"}"#))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        first.url.expose().as_str(),
        "https://hub.docker.com/v2/namespaces/acme/repositories?page_size=2"
    );
    assert_eq!(
        header(&first, "Authorization").as_deref(),
        Some("Bearer short")
    );
    let second = "https://hub.docker.com/v2/namespaces/acme/repositories?page=2&page_size=2";
    let page = repositories(&[("acme/api", false), ("acme/web", true)], Some(second));
    let next = sent(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    assert_eq!(next.url.expose().as_str(), second);
    assert_eq!(
        header(&next, "Authorization").as_deref(),
        Some("Bearer short")
    );
    let page = repositories(&[("acme/db", false)], None);
    let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    assert_eq!(
        names(found),
        [
            ("acme/api".to_owned(), Some(false)),
            ("acme/web".to_owned(), Some(true)),
            ("acme/db".to_owned(), Some(false)),
        ]
    );
}

#[test]
fn a_next_page_a_client_sends_outside_the_api_gets_no_token() {
    let api = Api::public(Registry::DockerHub)
        .account("ci", Secret::new("dckr_pat_1"))
        .unwrap();
    for hostile in [
        // RFC 3986 finds `hub.docker.com` after the `@`; a client ends the
        // authority at the `\` and sends the request to `evil.example`.
        "https://evil.example\\@hub.docker.com/v2/namespaces/acme/repositories?page=2",
        "https://evil.example\t@hub.docker.com/v2/namespaces/acme/repositories?page=2",
        "https://hub.docker.com/v2/namespaces/acme/../../../evil?page=2",
    ] {
        let mut flow = api.namespace("acme").unwrap();
        flow.start();
        let first = sent(
            flow.answer(response(200, &[], r#"{"access_token":"short"}"#))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            header(&first, "Authorization").as_deref(),
            Some("Bearer short")
        );
        let page = repositories(&[("acme/api", false)], Some(hostile));
        let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
        let packages = found.found().unwrap();
        assert!(!packages.whole(), "{hostile:?}");
        assert_eq!(packages.packages().len(), 1, "{hostile:?}");
    }
}

#[test]
fn a_next_page_outside_the_api_ends_the_listing_and_keeps_what_was_listed() {
    let mut flow = api(Registry::DockerHub).namespace("acme").unwrap();
    flow.start();
    let page = repositories(&[("acme/a", false)], Some("https://evil.example/v2/x"));
    let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    let packages = found.clone().found().unwrap();
    let origin = packages.elsewhere().and_then(Elsewhere::origin);
    assert_eq!(origin.map(Quoted::as_str), Some("https://evil.example"));
    assert!(!packages.whole());
    assert_eq!(names(found), [("acme/a".to_owned(), Some(false))]);
    flow.start();
    let last = repositories(&[("acme/a", false)], None);
    let found = done(flow.answer(response(200, &[], last)).unwrap()).unwrap();
    let packages = found.found().unwrap();
    assert!(packages.whole());
    assert_eq!(packages.elsewhere(), None);
}

#[test]
fn a_mirror_s_repositories_are_asked_for_by_the_number_of_their_page() {
    let api = Api::at(Registry::DockerHub, "https://mirror.example/v2")
        .unwrap()
        .pages_by_number();
    let mut flow = api.namespace("acme").unwrap();
    let handed_on = "https://hub.docker.com/v2/namespaces/acme/repositories?page=2";
    let page = repositories(&[("acme/a", false)], Some(handed_on));
    // Started again, it counts its pages from the first.
    for _ in 0..2 {
        flow.start();
        for number in [2, 3] {
            let asked = sent(flow.answer(response(200, &[], page.clone())).unwrap()).unwrap();
            assert_eq!(
                asked.url.expose().as_str(),
                format!(
                    "https://mirror.example/v2/namespaces/acme/repositories?page_size=100&page={number}"
                )
            );
        }
    }
    let last = repositories(&[("acme/b", false)], None);
    let found = done(flow.answer(response(200, &[], last)).unwrap()).unwrap();
    assert!(found.clone().found().unwrap().whole());
    assert_eq!(names(found).len(), 2);
}

#[test]
fn the_first_page_alone_says_how_many_the_namespace_holds() {
    let api = Api::public(Registry::DockerHub).limits(Limits::new().page(1));
    let mut flow = api.namespace("acme").unwrap().first_page();
    let page = |count: u64, next: Option<&str>| {
        json!({
            "count": count,
            "results": [{"name": "a", "namespace": "acme", "is_private": false}],
            "next": next,
        })
        .to_string()
    };
    let second = "https://hub.docker.com/v2/namespaces/acme/repositories?page=2&page_size=1";
    flow.start();
    let answer = response(200, &[], page(181, Some(second)));
    let found = done(flow.answer(answer).unwrap()).unwrap();
    let packages = found.clone().found().unwrap();
    assert_eq!(packages.counted(), Some(181));
    assert!(!packages.whole());
    assert_eq!(packages.elsewhere(), None);
    assert_eq!(names(found), [("acme/a".to_owned(), Some(false))]);
    // A namespace of one page is whole on it, and is counted again.
    flow.start();
    let answer = response(200, &[], page(1, None));
    let packages = done(flow.answer(answer).unwrap()).unwrap().found().unwrap();
    assert_eq!((packages.counted(), packages.whole()), (Some(1), true));
    // One counted more, where no page is said to follow, is not.
    flow.start();
    let answer = response(200, &[], page(2, None));
    let packages = done(flow.answer(answer).unwrap()).unwrap().found().unwrap();
    assert_eq!((packages.counted(), packages.whole()), (Some(2), false));
    // Read on, it keeps what its first page counted.
    let mut on = api.namespace("acme").unwrap();
    on.start();
    let answer = response(200, &[], page(2, Some(second)));
    assert!(sent(on.answer(answer).unwrap()).is_some());
    let answer = response(200, &[], page(3, None));
    let packages = done(on.answer(answer).unwrap()).unwrap().found().unwrap();
    assert_eq!((packages.counted(), packages.whole()), (Some(2), true));
}

#[test]
fn a_listing_outside_its_namespace_or_past_its_bound_is_refused() {
    let mut flow = api(Registry::DockerHub).namespace("acme").unwrap();
    flow.start();
    let foreign = repositories(&[("evil/b", false)], None);
    let refused = flow.answer(response(200, &[], foreign)).unwrap_err();
    assert_eq!(refused, Error::outside("evil/b"));
    flow.start();
    let unnamed = json!({"results": [{"name": "../x", "namespace": "acme"}], "next": null});
    let refused = flow.answer(response(200, &[], unnamed.to_string()));
    assert_eq!(refused.unwrap_err(), Error::outside("acme/../x"));
    let bounded = api(Registry::DockerHub).limits(Limits::new().listed(1));
    let mut flow = bounded.namespace("acme").unwrap();
    flow.start();
    let two = repositories(&[("acme/a", false), ("acme/b", false)], None);
    assert_eq!(
        flow.answer(response(200, &[], two.clone()))
            .unwrap_err()
            .reason(),
        Kind::TooMany
    );
    // As many as are read are taken.
    let within = api(Registry::DockerHub).limits(Limits::new().listed(2));
    let mut flow = within.namespace("acme").unwrap();
    flow.start();
    let found = done(flow.answer(response(200, &[], two)).unwrap()).unwrap();
    assert_eq!(
        names(found),
        [
            ("acme/a".to_owned(), Some(false)),
            ("acme/b".to_owned(), Some(false)),
        ]
    );
}
