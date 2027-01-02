//! A package registry asked for versions and the packages of a namespace.

use lunarlight_http::UnansweredKind;
use lunarlight_testkit::exchange::header;
use serde_json::json;

use super::*;

const CRATE: &str = "https://crates.io/api/v1/crates/app/versions?per_page=100&sort=date";
const NPM: &str = "https://registry.npmjs.org/app";
const SCOPE: &str = "https://registry.npmjs.org/-/org/acme/package";
const AGENT: [&str; 2] = ["--agent", "my-script (me@my-script.example)"];

/// A page of one version of a crate, and the query of the page after it.
fn page(version: &str, next: Option<&str>) -> String {
    json!({
        "versions": [{
            "num": version, "created_at": "2026-12-01T00:00:00Z", "yanked": false,
        }],
        "meta": { "next_page": next },
    })
    .to_string()
}

#[test]
fn every_page_of_versions_is_read_and_the_highest_named() {
    let next = "?per_page=100&sort=date&seek=2";
    let second = "https://crates.io/api/v1/crates/app/versions?per_page=100&sort=date&seek=2";
    for (options, highest) in [(&[][..], "1.9.0"), (&["--pre-releases"][..], "2.0.0-rc.1")] {
        let http = ScriptedHttp::default()
            .answering(Method::Get, CRATE, ok(&page("2.0.0-rc.1", Some(next))))
            .answering(Method::Get, second, ok(&page("1.9.0", None)));
        let question = [
            &["registry", "versions", "crates-io", "app"][..],
            &AGENT,
            options,
        ];
        assert_eq!(
            ran(&http, &question.concat()).answer(),
            json!({
                "registry": "crates-io",
                "package": "app",
                "scheme": "semver",
                "whole": true,
                "elsewhere": null,
                "newest": "2.0.0-rc.1",
                "highest": highest,
                "versions": [
                    {
                        "version": "2.0.0-rc.1",
                        "published": "2026-12-01T00:00:00Z",
                        "pre_release": true,
                    },
                    {
                        "version": "1.9.0",
                        "published": "2026-12-01T00:00:00Z",
                        "pre_release": false,
                    },
                ],
            })
        );
        assert_eq!(
            header(&http.sent()[0], "User-Agent").as_deref(),
            Some(AGENT[1])
        );
        http.finish().unwrap();
    }
}

/// `count` pages of a crate, each naming another after it.
fn pages(size: usize, count: usize) -> ScriptedHttp {
    (0..count).fold(ScriptedHttp::default(), |http, at| {
        let base = "https://crates.io/api/v1/crates/app/versions";
        let url = match at {
            0 => format!("{base}?per_page={size}&sort=date"),
            _ => format!("{base}?seek={at}"),
        };
        let next = format!("?seek={}", at.saturating_add(1));
        http.answering(
            Method::Get,
            url.as_str(),
            ok(&page(&format!("1.{at}.0"), Some(&next))),
        )
    })
}

#[test]
fn a_listing_that_stops_with_more_to_read_says_so() {
    for (options, size, count) in [
        (&[][..], 100, 10),
        (&["--most", "7"][..], 7, 1),
        (&["--most", "100"][..], 100, 1),
        (&["--most", "101"][..], 100, 2),
        (&["--page", "50"][..], 50, 20),
        (&["--page", "50", "--most", "101"][..], 50, 3),
        (&["--page", "50", "--most", "7"][..], 7, 1),
    ] {
        let http = pages(size, count);
        let question = [
            &["registry", "versions", "crates-io", "app"][..],
            &AGENT,
            options,
        ];
        let answer = ran(&http, &question.concat()).answer();
        assert_eq!(answer["whole"], false, "{options:?}");
        assert_eq!(answer["versions"].as_array().unwrap().len(), count);
        http.finish().unwrap();
    }
}

#[test]
fn a_registry_that_answers_all_at_once_takes_no_page() {
    let none = ScriptedHttp::default();
    let question = ["registry", "versions", "npm", "app", "--page", "50"];
    let problem = ran(&none, &question).problem("ASK_USAGE");
    assert_eq!(
        problem["detail"],
        "`--page` says nothing to a registry that answers a listing whole."
    );
    none.finish().unwrap();
}

#[test]
fn a_registry_that_answers_all_at_once_is_refused_past_the_most() {
    let body = json!({
        "name": "app",
        "versions": { "1.0.0": {}, "1.1.0": {} },
        "time": { "1.0.0": "2026-01-01T00:00:00Z", "1.1.0": "2026-02-01T00:00:00Z" },
    })
    .to_string();
    for (most, code) in [("2", ANSWERED), ("1", 9)] {
        let http = answering(NPM, &body);
        let question = ["registry", "versions", "npm", "app", "--most", most];
        assert_eq!(ran(&http, &question).code, code);
        http.finish().unwrap();
    }
}

#[test]
fn the_packages_of_a_namespace_are_listed() {
    let question = ["registry", "packages", "npm", "@acme"];
    let http = answering(SCOPE, r#"{"@acme/a":"write"}"#);
    assert_eq!(
        ran(&http, &question).answer(),
        json!({
            "registry": "npm",
            "whole": true,
            "elsewhere": null,
            "counted": null,
            "packages": [{ "name": "@acme/a", "private": null }],
        })
    );
    http.finish().unwrap();
}

/// A next page off the API is asked for by nobody, and its place is told.
#[test]
fn a_listing_that_leads_elsewhere_ends_there() {
    let body = json!({
        "count": 2,
        "next": "https://elsewhere.example/2",
        "results": [{ "name": "app", "namespace": "acme", "is_private": false }],
    });
    let url = "https://hub.docker.com/v2/namespaces/acme/repositories?page_size=100";
    let http = answering(url, &body.to_string());
    let answer = ran(&http, &["registry", "packages", "docker-hub", "acme"]).answer();
    http.finish().unwrap();
    assert_eq!(
        (&answer["whole"], &answer["counted"]),
        (&false.into(), &2.into())
    );
    assert_eq!(answer["elsewhere"], "https://elsewhere.example");
    assert_eq!(
        answer["packages"],
        json!([{ "name": "acme/app", "private": false }])
    );
}

#[test]
fn a_credential_goes_the_way_its_registry_takes_one() {
    let mirror = "https://npm.example/app";
    let http = answering(mirror, r#"{"name":"app","versions":{},"time":{}}"#);
    let question = [
        "registry",
        "versions",
        "npm",
        "app",
        "--api",
        "https://npm.example",
        "--token-stdin",
    ];
    ran_with(&http, &question, &[], "let-me-in").answer();
    assert_eq!(
        header(&http.sent()[0], "Authorization").as_deref(),
        Some("Bearer let-me-in")
    );
    http.finish().unwrap();

    let index = "http://pypi.internal/simple/app/";
    let http = ScriptedHttp::default().answering(
        Method::Get,
        index,
        response(
            200,
            &[("Content-Type", "application/vnd.pypi.simple.v1+json")],
            r#"{"meta":{"api-version":"1.1"},"name":"app","files":[]}"#,
        ),
    );
    let question = [
        "registry",
        "versions",
        "pypi",
        "app",
        "--api",
        "http://pypi.internal/simple",
        "--inside",
        "pypi.internal",
        "--token-stdin",
        "--user",
        "robot",
    ];
    ran_with(&http, &question, &[], "let-me-in").answer();
    let sent = header(&http.sent()[0], "Authorization").unwrap();
    assert!(sent.starts_with("Basic "), "{sent}");
    http.finish().unwrap();
}

#[test]
fn a_registry_that_refuses_is_told_by_why() {
    for (status, headers, code) in [
        (404, &[][..], "ASK_MISSING"),
        (401, &[][..], "ASK_REFUSED"),
        (403, &[][..], "ASK_REFUSED"),
        (429, &[("Retry-After", "30")][..], "ASK_LIMITED"),
        (500, &[][..], "ASK_UNREACHED"),
        (418, &[][..], "ASK_UNREADABLE"),
    ] {
        let http =
            ScriptedHttp::default().answering(Method::Get, NPM, response(status, headers, "{}"));
        let problem = ran(&http, &["registry", "versions", "npm", "app"]).problem(code);
        let wait = (status == 429).then_some(30);
        assert_eq!(problem.get("retry_after").and_then(Value::as_u64), wait);
        http.finish().unwrap();
    }
    let http = ScriptedHttp::default().answering(Method::Get, SCOPE, response(404, &[], "{}"));
    ran(&http, &["registry", "packages", "npm", "@acme"]).problem("ASK_MISSING");
    http.finish().unwrap();
    let http = answering(NPM, "[]");
    let problem = ran(&http, &["registry", "versions", "npm", "app"]).problem("ASK_UNREADABLE");
    assert_eq!(problem["kind"], "malformed");
    http.finish().unwrap();
}

#[test]
fn what_is_not_written_as_a_registry_reads_it_is_asked_of_nobody() {
    let http = ScriptedHttp::default();
    for (question, kind) in [
        (&["versions", "maven", "app"][..], None),
        (&["versions", "crates-io", "app"][..], Some("no_agent")),
        (&["versions", "npm", "@acme"][..], Some("bad_name")),
        (&["packages", "npm", "acme/"][..], Some("bad_namespace")),
        (
            &["versions", "npm", "app", "--api", "http://a.example"][..],
            Some("bad_url"),
        ),
        (
            &["versions", "crates-io", "app", "--token-stdin"][..],
            Some("unsupported"),
        ),
        (
            &["versions", "npm", "app", "--token-stdin", "--user", "robot"][..],
            Some("unsupported"),
        ),
        (&["versions", "npm", "app", "--most", "0"][..], None),
        (&["versions", "npm", "app", "--most", "10001"][..], None),
    ] {
        let question = [&["registry"][..], question].concat();
        let problem = ran_with(&http, &question, &[], "let-me-in").problem("ASK_USAGE");
        assert_eq!(
            problem.get("kind").and_then(Value::as_str),
            kind,
            "{question:?}"
        );
    }
    http.finish().unwrap();
}

#[test]
fn a_registry_that_does_not_answer_is_told_by_how_far_it_got() {
    for (unanswered, code) in [
        (UnansweredKind::Unconnected, "ASK_UNREACHED"),
        (UnansweredKind::TimedOut, "ASK_LATE"),
    ] {
        let http = ScriptedHttp::default().failing(Method::Get, NPM, unanswered);
        let problem = ran(&http, &["registry", "versions", "npm", "app"]).problem(code);
        assert_eq!(problem["kind"], "unanswered");
        http.finish().unwrap();
    }
}
