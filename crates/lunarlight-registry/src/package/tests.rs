use lunarlight_secret::Secret;
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::{done, header, response, sent};
use serde_json::json;

use super::*;
use crate::conditional::Revisited;
use crate::elsewhere::Elsewhere;
use crate::limits::Limits;

fn api(registry: Registry) -> Api {
    Api::public(registry).identified("bot")
}

fn package(registry: Registry, name: &str) -> Package {
    api(registry).package(name).unwrap()
}

fn versions_of(found: Answered<Releases>) -> Vec<String> {
    found
        .found()
        .unwrap()
        .releases()
        .iter()
        .map(|release| release.version().to_owned())
        .collect()
}

fn tags(names: &[(&str, &str)], next: Option<&str>) -> String {
    let results: Vec<_> = names
        .iter()
        .map(|(name, at)| json!({ "name": name, "tag_last_pushed": at, "last_updated": at }))
        .collect();
    json!({ "results": results, "next": next }).to_string()
}

#[test]
fn each_registry_is_asked_for_its_newest_versions_conditionally() {
    for (registry, name, url) in [
        (
            Registry::Packagist,
            "monolog/monolog",
            "https://repo.packagist.org/p2/monolog/monolog.json",
        ),
        (
            Registry::CratesIo,
            "jiff",
            "https://crates.io/api/v1/crates/jiff/versions?per_page=100&sort=date",
        ),
        (
            Registry::Npm,
            "@types/node",
            "https://registry.npmjs.org/@types%2Fnode",
        ),
        (
            Registry::DockerHub,
            "caddy",
            "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page_size=100&ordering=last_updated",
        ),
        (
            Registry::PyPi,
            "Python_Dateutil",
            "https://pypi.org/simple/python-dateutil/",
        ),
    ] {
        let mut flow = package(registry, name)
            .versions()
            .conditional(Some("\"a\""), Some("Tue, 29 Sep 2026 19:21:45 GMT"));
        let first = flow.start();
        assert_eq!(first.url.expose().as_str(), url);
        assert_eq!(first.method, lunarlight_http::Method::Get);
        let accepted = match registry {
            Registry::PyPi => pypi::ACCEPTED,
            _ => media::JSON,
        };
        for (name, value) in [
            ("Accept", accepted),
            ("User-Agent", "bot"),
            ("If-None-Match", "\"a\""),
            ("If-Modified-Since", "Tue, 29 Sep 2026 19:21:45 GMT"),
        ] {
            assert_eq!(header(&first, name).as_deref(), Some(value), "{name}");
        }
        assert_eq!(first.headers.iter().count(), 4);
        assert_eq!(first.most, Some(Limits::new().answer_on(registry)));
    }
}

#[test]
fn a_304_that_answers_no_validator_is_refused() {
    let refused = |error: Error| {
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Answered, Some(304))
        );
    };
    let mut plain = package(Registry::Npm, "left-pad").versions();
    plain.start();
    refused(plain.answer(response(304, &[], "")).unwrap_err());
    // One that no header can carry is none.
    let mut uncarried = package(Registry::Npm, "left-pad")
        .versions()
        .conditional(Some("\"é\""), None);
    uncarried.start();
    refused(uncarried.answer(response(304, &[], "")).unwrap_err());
    // A later page carries none.
    let mut paged = package(Registry::DockerHub, "caddy")
        .versions()
        .since("2020-01-01T00:00:00Z".parse().unwrap())
        .conditional(Some("\"a\""), None);
    paged.start();
    let next = "https://hub.docker.com/v2/namespaces/library/repositories/caddy/tags?page=2";
    let first = tags(&[("2", "2026-10-01T00:00:00Z")], Some(next));
    assert!(matches!(
        paged.answer(response(200, &[], first)).unwrap(),
        Step::Send(_)
    ));
    refused(paged.answer(response(304, &[], "")).unwrap_err());
}

#[test]
fn an_unchanged_or_missing_package_is_said_so() {
    let mut flow = package(Registry::Npm, "left-pad")
        .versions()
        .conditional(Some("\"a\""), None);
    flow.start();
    assert_eq!(
        done(flow.answer(response(304, &[], "")).unwrap()),
        Some(Revisited::Unchanged)
    );
    flow.start();
    assert_eq!(
        done(
            flow.answer(response(404, &[], r#"{"error":"Not found"}"#))
                .unwrap()
        ),
        Some(Revisited::Answered(Answered::Missing))
    );
    flow.start();
    let refused = flow.answer(response(500, &[], "")).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Answered, Some(500))
    );
}

#[test]
fn a_registry_that_answers_at_once_is_read_whole_with_its_validators() {
    let mut flow = package(Registry::Npm, "left-pad").versions();
    flow.start();
    let body = r#"{"versions": {"1.0.0": {}}, "time": {"1.0.0": "2026-01-01T00:00:00Z"}}"#;
    let answer = response(200, &[("ETag", "\"e\""), ("Last-Modified", "then")], body);
    let found = done(flow.answer(answer).unwrap()).unwrap().found().unwrap();
    assert!(found.whole());
    assert!(!found.reached());
    assert_eq!(
        (found.etag(), found.last_modified()),
        (Some("\"e\""), Some("then"))
    );
    assert_eq!(found.newest().map(Release::version), Some("1.0.0"));
}

#[test]
fn without_a_moment_the_first_page_alone_is_read() {
    let mut flow = package(Registry::DockerHub, "acme/app").versions();
    flow.start();
    let next = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2";
    let page = tags(&[("1.0", "2026-02-01T00:00:00Z")], Some(next));
    let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    let releases = found.found().unwrap();
    assert!(!releases.whole());
    assert!(!releases.reached());
}

#[test]
fn a_reading_back_follows_each_page_until_it_reaches_its_moment() {
    let since: Timestamp = "2026-01-15T00:00:00Z".parse().unwrap();
    let mut flow = package(Registry::DockerHub, "acme/app")
        .versions()
        .since(since);
    flow.start();
    let second = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2";
    let page = tags(&[("1.1", "2026-03-01T00:00:00Z")], Some(second));
    let asked = sent(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    assert_eq!(asked.url.expose().as_str(), second);
    let third = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=3";
    let page = tags(
        &[
            ("1.0", "2026-02-01T00:00:00Z"),
            ("0.9", "2026-01-01T00:00:00Z"),
        ],
        Some(third),
    );
    let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    let releases = found.found().unwrap();
    assert!(releases.reached());
    assert!(!releases.whole());
    let read: Vec<&str> = releases.releases().iter().map(Release::version).collect();
    assert_eq!(read, ["1.1", "1.0", "0.9"]);
}

#[test]
fn a_tag_pushed_long_ago_and_updated_since_ends_no_reading_back() {
    let since: Timestamp = "2026-01-15T00:00:00Z".parse().unwrap();
    let second = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2";
    let page = |updated: &str| {
        json!({
            "results": [{
                "name": "1.0",
                "tag_last_pushed": "2020-01-01T00:00:00Z",
                "last_updated": updated,
            }],
            "next": second,
        })
        .to_string()
    };
    let mut flow = package(Registry::DockerHub, "acme/app")
        .versions()
        .since(since);
    flow.start();
    let updated = page("2026-01-15T00:00:01Z");
    let asked = sent(flow.answer(response(200, &[], updated)).unwrap()).unwrap();
    assert_eq!(asked.url.expose().as_str(), second);
    // One updated at the moment itself is as far back as is asked.
    let at_since = page("2026-01-15T00:00:00Z");
    let found = done(flow.answer(response(200, &[], at_since)).unwrap()).unwrap();
    assert!(found.found().unwrap().reached());
}

#[test]
fn tags_asked_for_by_name_are_read_to_their_end_or_their_bound() {
    let since: Timestamp = "2026-01-15T00:00:00Z".parse().unwrap();
    let named = |pages| {
        api(Registry::DockerHub)
            .limits(Limits::new().pages(pages))
            .package("acme/app")
            .unwrap()
            .versions()
            .tags_by(TagOrder::Name)
            .since(since)
    };
    let second = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2";
    let old = tags(&[("1.0", "2020-01-01T00:00:00Z")], Some(second));
    let mut flow = named(2);
    assert_eq!(
        flow.start().url.expose().as_str(),
        "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page_size=100&ordering=name"
    );
    // A tag older than the moment ends no listing that is not by time.
    assert!(sent(flow.answer(response(200, &[], old.clone())).unwrap()).is_some());
    let last = tags(&[("0.9", "2020-01-01T00:00:00Z")], None);
    let found = done(flow.answer(response(200, &[], last)).unwrap()).unwrap();
    let releases = found.found().unwrap();
    assert!(releases.whole());
    assert!(!releases.reached());
    let mut bounded = named(1);
    bounded.start();
    let found = done(bounded.answer(response(200, &[], old)).unwrap()).unwrap();
    assert!(!found.found().unwrap().whole());
}

#[test]
fn versions_the_registry_counts_more_of_than_its_pages_list_are_not_whole() {
    let version = |yanked: bool| json!({ "num": "1.0.0", "created_at": "2026-01-01T00:00:00Z", "yanked": yanked });
    let crates = |total: u64| {
        json!({ "versions": [version(false), version(true)], "meta": { "total": total } })
            .to_string()
    };
    let hub = |count: u64| {
        let tag = |name: &str| json!({ "name": name });
        json!({ "count": count, "next": null, "results": [tag("1"), tag("2")] }).to_string()
    };
    for (registry, page) in [
        (Registry::CratesIo, &crates as &dyn Fn(u64) -> String),
        (Registry::DockerHub, &hub),
    ] {
        // Each reading of the one flow counts from its own first page.
        let mut flow = package(registry, "caddy").versions();
        for (counted, whole) in [(3, false), (2, true), (1, true), (3, false)] {
            flow.start();
            let found = done(flow.answer(response(200, &[], page(counted))).unwrap());
            let releases = found.unwrap().found().unwrap();
            assert_eq!(releases.whole(), whole, "{registry:?} {counted}");
        }
    }
}

#[test]
fn a_registry_that_answers_at_once_reaches_back_by_its_versions() {
    let body = r#"{"versions": {"1.0.0": {}, "2.0.0": {}},
        "time": {"1.0.0": "2026-01-01T00:00:00Z", "2.0.0": "2026-02-01T00:00:00Z"}}"#;
    for (since, reached) in [
        ("2026-01-01T00:00:00Z", true),
        ("2025-12-31T23:59:59Z", false),
    ] {
        let mut flow = package(Registry::Npm, "left-pad")
            .versions()
            .since(since.parse().unwrap());
        flow.start();
        let found = done(flow.answer(response(200, &[], body)).unwrap()).unwrap();
        let releases = found.found().unwrap();
        assert_eq!(releases.reached(), reached, "{since}");
        assert!(releases.whole());
    }
}

#[test]
fn a_reading_back_stops_at_its_pages_or_at_the_end() {
    let since: Timestamp = "2020-01-01T00:00:00Z".parse().unwrap();
    // crates.io's next page is asked for as it names it, by number or not.
    let api = api(Registry::CratesIo)
        .limits(Limits::new().pages(2))
        .pages_by_number();
    let mut flow = api.package("jiff").unwrap().versions().since(since);
    flow.start();
    let page = |num: &str, next: Option<&str>| {
        json!({
            "versions": [{ "num": num, "created_at": "2026-01-01T00:00:00Z", "yanked": false }],
            "meta": { "next_page": next },
        })
        .to_string()
    };
    let asked = sent(
        flow.answer(response(200, &[], page("2.0.0", Some("?seek=a"))))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        asked.url.expose().as_str(),
        "https://crates.io/api/v1/crates/jiff/versions?seek=a"
    );
    let found = done(
        flow.answer(response(200, &[], page("1.0.0", Some("?seek=b"))))
            .unwrap(),
    );
    let releases = found.unwrap().found().unwrap();
    assert!(!releases.whole());
    assert!(!releases.reached());
    let mut flow = api.package("jiff").unwrap().versions().since(since);
    flow.start();
    let found = done(
        flow.answer(response(200, &[], page("2.0.0", None)))
            .unwrap(),
    );
    assert!(found.unwrap().found().unwrap().whole());
}

#[test]
fn a_next_page_outside_the_api_ends_the_reading_and_keeps_what_was_read() {
    let since: Timestamp = "2020-01-01T00:00:00Z".parse().unwrap();
    let mut flow = package(Registry::DockerHub, "acme/app")
        .versions()
        .since(since);
    flow.start();
    let page = tags(
        &[("1.0", "2026-02-01T00:00:00Z")],
        Some("https://evil.example/v2/x"),
    );
    let found = done(flow.answer(response(200, &[], page)).unwrap()).unwrap();
    let releases = found.clone().found().unwrap();
    assert!(!releases.whole());
    assert!(!releases.reached());
    let origin = releases.elsewhere().and_then(Elsewhere::origin);
    assert_eq!(origin.map(Quoted::as_str), Some("https://evil.example"));
    assert_eq!(versions_of(found), ["1.0"]);
    // Read again, it says nothing of the reading before.
    flow.start();
    let last = tags(&[("1.0", "2026-02-01T00:00:00Z")], None);
    let found = done(flow.answer(response(200, &[], last)).unwrap()).unwrap();
    let releases = found.found().unwrap();
    assert_eq!(releases.elsewhere(), None);
    assert!(releases.whole());
}

#[test]
fn a_mirror_s_tags_are_asked_for_by_the_number_of_their_page() {
    let since: Timestamp = "2020-01-01T00:00:00Z".parse().unwrap();
    let mirror = Api::at(Registry::DockerHub, "https://mirror.example/v2").unwrap();
    let read = |api: Api| {
        let mut flow = api.package("acme/app").unwrap().versions().since(since);
        flow.start();
        flow
    };
    let handed_on = "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2";
    let page = tags(&[("1.0", "2026-02-01T00:00:00Z")], Some(handed_on));
    let mut flow = read(mirror.clone().pages_by_number());
    for number in [2, 3] {
        let asked = sent(flow.answer(response(200, &[], page.clone())).unwrap()).unwrap();
        assert_eq!(
            asked.url.expose().as_str(),
            format!(
                "https://mirror.example/v2/namespaces/acme/repositories/app/tags?page_size=100&ordering=last_updated&page={number}"
            )
        );
    }
    // Asked for where the registry says, it is nowhere the mirror answers.
    let mut led = read(mirror);
    let found = done(led.answer(response(200, &[], page)).unwrap()).unwrap();
    assert!(found.found().unwrap().elsewhere().is_some());
}

#[test]
fn more_versions_than_are_read_are_refused() {
    let api = api(Registry::Npm).limits(Limits::new().versions(1));
    let mut flow = api.package("left-pad").unwrap().versions();
    flow.start();
    let body = r#"{"versions": {"1.0.0": {}, "2.0.0": {}}}"#;
    assert_eq!(
        flow.answer(response(200, &[], body)).unwrap_err().reason(),
        Kind::TooMany
    );
    // As many as are read are taken.
    let within = api.limits(Limits::new().versions(2));
    let mut flow = within.package("left-pad").unwrap().versions();
    flow.start();
    let found = done(flow.answer(response(200, &[], body)).unwrap()).unwrap();
    assert_eq!(versions_of(found), ["2.0.0", "1.0.0"]);
}

#[test]
fn a_docker_hub_account_is_exchanged_before_the_first_request() {
    let api = Api::public(Registry::DockerHub)
        .account("ci", Secret::named("HUB", "dckr_pat_1"))
        .unwrap();
    let mut flow = api.package("acme/app").unwrap().versions();
    let exchange = flow.start();
    assert_eq!(
        exchange.url.expose().as_str(),
        "https://hub.docker.com/v2/auth/token"
    );
    let first = sent(
        flow.answer(response(200, &[], r#"{"access_token":"jwt-1"}"#))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        header(&first, "Authorization").as_deref(),
        Some("Bearer jwt-1")
    );
    assert!(!format!("{flow:?}").contains("jwt-1"));
    let found = done(flow.answer(response(200, &[], tags(&[], None))).unwrap()).unwrap();
    assert_eq!(versions_of(found), Vec::<String>::new());
    let again = flow.start();
    assert_eq!(again.method, lunarlight_http::Method::Post);
    let refused = flow.answer(response(401, &[], "{}")).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unauthorized);
    flow.start();
    let none = flow.answer(response(200, &[], "{}")).unwrap_err();
    assert_eq!(none.reason(), Kind::NoToken);
    // A token no header carries as it is is none to send.
    flow.start();
    let unwritten = r#"{"access_token":"jwt-1\r\nX-Other: 1"}"#;
    let refused = flow.answer(response(200, &[], unwritten)).unwrap_err();
    assert_eq!(refused.reason(), Kind::NoToken);
}

#[test]
fn packagist_s_branches_are_read_apart_and_nowhere_else() {
    let psr = package(Registry::Packagist, "psr/log");
    let mut flow = psr.dev_versions().unwrap();
    assert_eq!(
        flow.start().url.expose().as_str(),
        "https://repo.packagist.org/p2/psr/log~dev.json"
    );
    let body = json!({ "minified": "composer/2.0", "packages": { "psr/log": [
        { "version": "dev-master", "time": "2024-09-11T13:17:53+00:00" },
        { "version": "1.x-dev" },
    ]}});
    let found = done(flow.answer(response(200, &[], body.to_string())).unwrap()).unwrap();
    assert_eq!(versions_of(found), ["dev-master", "1.x-dev"]);
    for registry in [
        Registry::Npm,
        Registry::CratesIo,
        Registry::PyPi,
        Registry::DockerHub,
    ] {
        let name = if registry == Registry::DockerHub {
            "a/b"
        } else {
            "ab"
        };
        assert_eq!(
            package(registry, name).dev_versions().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_public_registry_names_each_version_s_page_and_a_mirror_none() {
    for (registry, name, version, url) in [
        (
            Registry::Npm,
            "left-pad",
            "1.3.0",
            "https://www.npmjs.com/package/left-pad/v/1.3.0",
        ),
        (
            Registry::CratesIo,
            "jiff",
            "0.2.38",
            "https://crates.io/crates/jiff/0.2.38",
        ),
        (
            Registry::Packagist,
            "monolog/monolog",
            "3.12.1",
            "https://packagist.org/packages/monolog/monolog#3.12.1",
        ),
        (
            Registry::PyPi,
            "Python_Dateutil",
            "2.8.2",
            "https://pypi.org/project/python-dateutil/2.8.2/",
        ),
        (
            Registry::DockerHub,
            "caddy",
            "2.11.7",
            "https://hub.docker.com/_/caddy/tags?name=2.11.7",
        ),
    ] {
        let public = package(registry, name);
        assert_eq!(public.page(version).as_deref(), Some(url));
        assert_eq!(public.registry(), registry);
        assert!(public.api().is_public());
        let mirror = Api::at(registry, "https://mirror.example")
            .unwrap()
            .identified("bot");
        assert_eq!(mirror.package(name).unwrap().page(version), None);
    }
    assert_eq!(
        package(Registry::DockerHub, "caddy").name(),
        "library/caddy"
    );
}

#[test]
fn a_python_index_is_read_as_its_answer_says() {
    let mut flow = package(Registry::PyPi, "six").versions();
    flow.start();
    let html = r#"<a href="six-1.0.tar.gz">six-1.0.tar.gz</a>"#;
    let answer = response(200, &[("Content-Type", "text/html")], html);
    let found = done(flow.answer(answer).unwrap()).unwrap();
    assert_eq!(versions_of(found), ["1.0"]);
}
