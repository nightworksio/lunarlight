use http::{Method, Request, StatusCode};
use lunarlight_http::{Csp, Listening, SecurityPart};
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::testing::{answered, get, listening, reading};
use crate::{Admission, App, Group, Refusal, Response, Stage, mark_admitted};

/// The value of the header `name` of `answer`.
fn said<'a>(answer: &'a Response, name: &str) -> Option<&'a str> {
    answer
        .headers()
        .get(name)
        .map(|value| value.to_str().unwrap())
}

/// The headers of a page framed by pages of its own alone.
fn framed() -> SecurityHeaders {
    SecurityHeaders::strict()
        .csp(Csp::new())
        .framed_by_own_pages()
}

/// The policy the strict headers write for an answer with no nonce.
const STRICT: &str = "default-src 'self'; script-src 'self'; style-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

#[test]
fn every_answer_carries_the_strict_headers_a_refusal_among_them() {
    let app = App::new(()).get("/", || async { "notes" }).unwrap();
    for (path, status) in [("/", StatusCode::OK), ("/nowhere", StatusCode::NOT_FOUND)] {
        let answer = answered(&app, get(path));
        assert_eq!(answer.status(), status);
        assert_eq!(said(&answer, "content-security-policy"), Some(STRICT));
        assert_eq!(said(&answer, "x-content-type-options"), Some("nosniff"));
        assert_eq!(said(&answer, "referrer-policy"), Some("same-origin"));
        assert_eq!(said(&answer, "x-frame-options"), Some("DENY"));
        assert_eq!(said(&answer, "strict-transport-security"), None);
        assert_eq!(said(&answer, "cache-control"), None);
    }
}

#[test]
fn a_browser_is_held_to_tls_only_where_the_application_says_it_is_served_over_it() {
    let strict = "strict-transport-security";
    let asked = |listening: Listening, host: &str| {
        let app = App::new(()).listening(listening);
        let request = Request::get("/").header("host", host);
        let answer = answered(&app, request.body(Vec::new()).unwrap());
        said(&answer, strict).map(str::to_owned)
    };
    assert_eq!(
        asked(listening(), "notes.example").as_deref(),
        Some("max-age=31536000")
    );
    assert_eq!(asked(Listening::here(443), "localhost:443"), None);
}

#[test]
fn a_header_the_handler_wrote_is_left_as_it_is() {
    let app = App::new(())
        .get("/", || async {
            let mut response = Response::new(Vec::new());
            let own = HeaderValue::from_static("origin");
            response.headers_mut().insert("referrer-policy", own);
            response
        })
        .unwrap();
    let answer = answered(&app, get("/"));
    let written: Vec<_> = answer.headers().get_all("referrer-policy").iter().collect();
    assert_eq!(written, ["origin"]);
    assert_eq!(said(&answer, "x-frame-options"), Some("DENY"));
}

#[test]
fn an_application_s_own_headers_replace_the_strict_ones_and_the_stage_writes_none_taken_out() {
    let app = App::new(())
        .security_headers(SecurityHeaders::strict().without(SecurityPart::Nosniff))
        .group(Group::new("/framed").security_headers(framed()), |app| {
            app.get("", || async { "framed" })
        })
        .unwrap();
    let answer = answered(&app, get("/nowhere"));
    assert_eq!(said(&answer, "x-content-type-options"), None);
    assert_eq!(said(&answer, "x-frame-options"), Some("DENY"));
    let without = app.without(Stage::SecurityHeaders);
    for path in ["/nowhere", "/framed"] {
        let answer = answered(&without, get(path));
        assert_eq!(said(&answer, "x-frame-options"), None, "{path}");
        assert_eq!(said(&answer, "content-security-policy"), None, "{path}");
    }
}

#[test]
fn the_innermost_group_with_headers_of_its_own_says_them_and_its_refusals_too() {
    let hidden = |_: &Parts| Err(Refusal::NotFound);
    let app = App::new(())
        .get("/plain", || async { "plain" })
        .unwrap()
        .group(Group::new("/a").security_headers(framed()), |app| {
            app.get("", || async { "a" })?
                .group("/plain", |app| app.get("", || async { "inner" }))?
                .group(Group::new("/hidden").guard(hidden), |app| {
                    app.get("", || async { "hidden" })
                })?
                .group(
                    Group::new("/strict").security_headers(SecurityHeaders::strict()),
                    |app| app.get("", || async { "strict" }),
                )
        })
        .unwrap();
    for (path, options) in [
        ("/plain", "DENY"),
        ("/a", "SAMEORIGIN"),
        ("/a/plain", "SAMEORIGIN"),
        ("/a/hidden", "SAMEORIGIN"),
        ("/a/strict", "DENY"),
        ("/a/nowhere", "DENY"),
    ] {
        let answer = answered(&app, get(path));
        assert_eq!(said(&answer, "x-frame-options"), Some(options), "{path}");
    }
}

#[test]
fn a_connection_opened_past_the_router_and_its_refusal_carry_them_too() {
    let app = App::new(()).listening(listening());
    let head = |host: &str| {
        let request = Request::get("/room").header("host", host);
        request.body(()).unwrap().into_parts().0
    };
    let admit = |mut head: Parts| {
        let admitted = lunarlight_testkit::answered(app.admit(&mut head)).unwrap();
        (admitted, head)
    };
    let (admitted, parts) = admit(head("notes.example"));
    let headers = admitted.unwrap();
    assert_eq!(headers["x-frame-options"], "DENY");
    assert!(headers.contains_key("strict-transport-security"));
    let (refused, _) = admit(head("elsewhere.example"));
    assert_eq!(refused.unwrap_err().headers()["x-frame-options"], "DENY");
    for parts in [parts, head("notes.example")] {
        let refused = app.refuse(&parts, Refusal::NotFound);
        assert_eq!(refused.headers()["x-frame-options"], "DENY");
        assert!(refused.headers().contains_key("strict-transport-security"));
    }
}

#[test]
fn a_page_that_takes_the_nonce_names_it_in_its_policy_and_is_kept_by_no_cache() {
    let app = App::new(())
        .random(FakeRandom::seeded(7))
        .get("/page", |nonce: Nonce, same: Nonce| async move {
            assert_eq!(nonce, same);
            let mut page = Response::new(nonce.as_str().as_bytes().to_vec());
            for name in KEPT_ANYWAY {
                page.headers_mut()
                    .insert(name, HeaderValue::from_static("max-age=60"));
            }
            let kept = HeaderValue::from_static("public, max-age=60");
            page.headers_mut().insert(CACHE_CONTROL, kept);
            page
        })
        .unwrap();
    let mut drawn = Vec::new();
    for _ in 0..2 {
        let answer = answered(&app, get("/page"));
        let nonce = String::from_utf8(answer.body().clone()).unwrap();
        let policy = said(&answer, "content-security-policy").unwrap();
        assert!(
            policy.contains(&format!("script-src 'self' 'nonce-{nonce}'")),
            "{policy}"
        );
        assert_eq!(said(&answer, "cache-control"), Some("no-store"));
        for name in KEPT_ANYWAY {
            assert_eq!(said(&answer, name), None, "{name}");
        }
        drawn.push(nonce);
    }
    assert_ne!(drawn.first(), drawn.last(), "each answer has its own");
}

/// Admits a request that names itself in `x-pass`.
struct Pass;

impl Admission for Pass {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        if request.headers.contains_key("x-pass") {
            mark_admitted(request);
        }
        std::future::ready(())
    }
}

/// How the answer to a request that is admitted, or is not, says it is
/// kept, where its handler writes `headers`: its `Cache-Control`, and its
/// `CDN-Cache-Control`.
fn says_kept(
    admitted: bool,
    headers: &'static [(&'static str, &'static str)],
) -> (Option<String>, Option<String>) {
    let app = App::new(())
        .admitting(Pass)
        .mounted(Method::GET, "/", reading::<Pass>(), move || async move {
            let mut answer = Response::new(Vec::new());
            for (name, value) in headers {
                let value = HeaderValue::from_static(value);
                answer.headers_mut().append(*name, value);
            }
            answer
        })
        .unwrap();
    let mut request = get("/");
    if admitted {
        let pass = HeaderValue::from_static("1");
        request.headers_mut().insert("x-pass", pass);
    }
    let answer = answered(&app, request);
    let said = |name| said(&answer, name).map(str::to_owned);
    (said("cache-control"), said("cdn-cache-control"))
}

#[test]
fn an_answer_to_whoever_was_admitted_is_theirs_alone_unless_its_handler_says_otherwise() {
    let unkept = Some("private, no-store".to_owned());
    assert_eq!(says_kept(true, &[]), (unkept, None));
    assert_eq!(says_kept(false, &[]), (None, None));
    let any = &[("cache-control", "public, max-age=60")];
    let public = Some("public, max-age=60".to_owned());
    assert_eq!(says_kept(true, any), (public.clone(), None));
    assert_eq!(says_kept(false, any), (public, None));
    // A refusal is an answer to them as well.
    let app = App::new(())
        .admitting(Pass)
        .mounted(Method::GET, "/", reading::<Pass>(), || async {
            Refusal::NotFound
        })
        .unwrap();
    let mut request = get("/");
    let pass = HeaderValue::from_static("1");
    request.headers_mut().insert("x-pass", pass);
    let refused = answered(&app, request);
    assert_eq!(said(&refused, "cache-control"), Some("private, no-store"));
}

#[test]
fn an_answer_that_sets_a_cookie_is_kept_by_no_cache_several_share() {
    const COOKIE: (&str, &str) = ("set-cookie", "theme=dark");
    const CDN: (&str, &str) = ("cdn-cache-control", "max-age=60");
    let unkept = Some("private, no-store".to_owned());
    for admitted in [true, false] {
        assert_eq!(says_kept(admitted, &[COOKIE, CDN]), (unkept.clone(), None));
        let public: &[_] = &[
            COOKIE,
            CDN,
            ("cache-control", "public, max-age=60, s-maxage=9"),
        ];
        let own = Some("private, max-age=60".to_owned());
        assert_eq!(says_kept(admitted, public), (own, None));
        // Two lines are read as one, and one that is not read as the
        // least careful.
        let lines: &[_] = &[
            COOKIE,
            ("cache-control", "max-age=60"),
            ("cache-control", "public"),
        ];
        let own = Some("private, max-age=60".to_owned());
        assert_eq!(says_kept(admitted, lines), (own, None));
        for unread in ["kept=forever", "caf\u{e9}"] {
            let unread = HeaderValue::from_bytes(unread.as_bytes()).unwrap();
            let mut answer = HeaderMap::new();
            answer.insert(CACHE_CONTROL, unread);
            answer.insert(SET_COOKIE, HeaderValue::from_static("a=b"));
            kept(&mut answer, admitted);
            assert_eq!(answer[CACHE_CONTROL], "private, no-store");
        }
    }
    // What a cache of the server's own is told of any other answer stands.
    assert_eq!(says_kept(true, &[CDN]).1.as_deref(), Some("max-age=60"));
}

/// A route deprecated on `day` of June 2026.
fn going(day: u8) -> Retirement {
    Retirement::read(&format!("2026-06-{day:02}T00:00:00Z"), None).unwrap()
}

#[test]
fn every_answer_of_a_route_that_is_going_says_so_a_refusal_among_them_and_no_other_does() {
    let linked = || async {
        let mut answer = Response::new(Vec::new());
        let next = HeaderValue::from_static("</?page=2>; rel=\"next\"");
        answer.headers_mut().insert(LINK, next);
        answer
    };
    let hidden = |_: &Parts| Err(Refusal::NotFound);
    let app = App::new(())
        .get("/new", linked)
        .unwrap()
        .group(
            Group::new("/old").retired(going(1).followed_by("/new").unwrap()),
            |app| {
                app.get("", linked)?
                    .group(Group::new("/hidden").guard(hidden), |app| {
                        app.get("", linked)
                    })?
                    .group(Group::new("/later").retired(going(2)), |app| {
                        app.get("", linked)
                    })
            },
        )
        .unwrap();
    let next = r#"</?page=2>; rel="next""#;
    let follows = r#"</new>; rel="successor-version""#;
    for (path, since, links) in [
        ("/new", None, vec![next]),
        ("/old", Some("@1780272000"), vec![next, follows]),
        ("/old/hidden", Some("@1780272000"), vec![follows]),
        ("/old/later", Some("@1780358400"), vec![next]),
    ] {
        let answer = answered(&app, get(path));
        assert_eq!(said(&answer, "deprecation"), since, "{path}");
        let written: Vec<_> = answer.headers().get_all(LINK).iter().collect();
        assert_eq!(written, links, "{path}");
    }
}

#[test]
fn an_application_says_which_of_its_routes_are_going_by_their_whole_template() {
    let fine = || async { "fine" };
    let app = App::new(())
        .group(Group::new("/old").retired(going(1)), |app| {
            app.get("/{id}", fine)?
                .group(Group::new("/later").retired(going(2)), |app| {
                    app.get("", fine)?.post("", fine)
                })
        })
        .unwrap()
        .get("/new", fine)
        .unwrap();
    let said = |method: Method, template: &str| app.retirement(&method, template).cloned();
    assert_eq!(said(Method::GET, "/old/{id}"), Some(going(1)));
    assert_eq!(said(Method::GET, "/old/later"), Some(going(2)));
    assert_eq!(said(Method::POST, "/old/later"), Some(going(2)));
    assert_eq!(said(Method::POST, "/old/{id}"), None);
    assert_eq!(said(Method::GET, "/{id}"), None);
    assert_eq!(said(Method::GET, "/new"), None);
}
