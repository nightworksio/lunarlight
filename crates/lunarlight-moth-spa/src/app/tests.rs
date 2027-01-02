use lunarlight_moth::{Group, Pieces, RouteError, Runs, TestHost};
use lunarlight_spa::{Asset, Page, Spa};
use lunarlight_testkit::answered;

use super::*;

const SCRIPT: &str = "/app-3f9c2a1b.js";

const PAGE: &str = "<script src=\"/app-3f9c2a1b.js\"></script>";

fn site() -> Site {
    Spa::new(Page::new(PAGE.as_bytes()))
        .asset(Asset::hashed(SCRIPT, "text/javascript", &b"start()"[..]))
        .path("/")
        .path("/{section}")
        .site()
        .unwrap()
}

fn host(app: App<()>) -> TestHost<()> {
    answered(TestHost::start(app)).unwrap().unwrap()
}

#[test]
fn an_application_answers_its_app_and_its_own_routes() {
    let app = App::new(())
        .get("/api/notes", || async { "notes" })
        .unwrap();
    let host = host(app.spa(site()).unwrap());
    let script = host.get(SCRIPT).answer().unwrap();
    script.status(200).unwrap().text("start()").unwrap();
    script.header("content-type", "text/javascript").unwrap();
    let year = "public, max-age=31536000, immutable";
    script.header("cache-control", year).unwrap();
    for path in ["/", "/notes"] {
        let page = host.get(path).answer().unwrap();
        page.status(200).unwrap().text(PAGE).unwrap();
        page.header("cache-control", "no-cache").unwrap();
    }
    let notes = host.get("/api/notes").answer().unwrap();
    notes.text("notes").unwrap();
}

#[test]
fn what_is_not_there_is_a_problem_and_never_the_page() {
    let host = host(App::new(()).spa(site()).unwrap());
    for path in ["/api/notes", "/app-0ld0ld00.js"] {
        let gone = host.get(path).answer().unwrap();
        gone.status(404)
            .unwrap()
            .problem("about:blank")
            .unwrap()
            .member("kind", &"not_found".into())
            .unwrap();
    }
    let post = host.post("/").answer().unwrap();
    post.status(405)
        .unwrap()
        .header("allow", "GET, HEAD")
        .unwrap();
}

#[test]
fn a_request_is_answered_by_its_method_and_its_headers() {
    let host = host(App::new(()).spa(site()).unwrap());
    let head = host.request(http::Method::HEAD, SCRIPT).answer().unwrap();
    head.status(200).unwrap().body(b"").unwrap();
    head.header("content-length", "7").unwrap();
    let part = host.get(SCRIPT).header("range", "bytes=0-4").answer();
    part.unwrap().status(206).unwrap().text("start").unwrap();
}

#[test]
fn an_answer_of_the_app_has_its_page_s_policy_and_any_other_the_application_s() {
    let app = App::new(()).get("/api", || async { "" }).unwrap();
    let host = host(app.spa(site()).unwrap());
    let policy = |path: &str| {
        let answer = host.get(path).answer().unwrap().into_response();
        let policies = answer.headers().get_all("content-security-policy");
        let policies: Vec<String> = policies
            .iter()
            .map(|policy| policy.to_str().unwrap().to_owned())
            .collect();
        assert_eq!(policies.len(), 1, "{path}");
        policies.concat()
    };
    let own = site().security_headers()[0].1.clone();
    assert_eq!(policy("/"), own);
    assert_eq!(policy(SCRIPT), own);
    assert!(policy("/api").contains("frame-ancestors 'none'"));
}

#[test]
fn a_route_where_the_app_has_a_path_is_refused() {
    let app = App::new(()).get("/{any}", || async { "" }).unwrap();
    let error = app.spa(site()).unwrap_err();
    assert_eq!(error.kind(), "repeated");
    assert!(error.to_string().contains("`/{section}`"), "{error}");
    let source = std::error::Error::source(&error).map(ToString::to_string);
    let repeated = RouteError::Repeated {
        method: http::Method::GET,
        written: "/{section}".to_owned(),
    };
    assert_eq!(source, Some(repeated.to_string()));
}

#[test]
fn an_app_is_whole_and_takes_no_prefix() {
    let refused = |prefix: &str| {
        let mut said = None;
        let app = App::new(()).group(Group::new(prefix), |app| {
            app.spa(site()).map_err(|error| {
                said = Some(error);
                RouteError::FallbackGrouped
            })
        });
        assert_eq!(app.is_err(), said.is_some());
        said
    };
    assert_eq!(refused(""), None);
    let error = refused("/studio").unwrap();
    assert_eq!(error.kind(), "prefixed");
    assert!(
        error.to_string().contains(&format!("`{SCRIPT}`")),
        "{error}"
    );
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn a_304_says_the_tag_its_answer_was_sent_with() {
    let text = "start();".repeat(400);
    let beforehand = lunarlight_spa::Coding::Brotli;
    let asset = Asset::hashed(SCRIPT, "text/javascript", text.into_bytes());
    // The tag of the script, on a host that streams or on one that answers
    // whole.
    let tag = |asset: Asset, streams: bool| {
        let site = Spa::new(Page::new(PAGE.as_bytes())).asset(asset);
        let app = App::new(()).spa(site.path("/").site().unwrap()).unwrap();
        let runs = if streams {
            Runs::nothing().streams()
        } else {
            Runs::nothing()
        };
        let app = answered(app.start(runs)).unwrap().unwrap();
        let asked = |tag: Option<&str>| {
            let mut request = http::Request::get(SCRIPT).header("accept-encoding", "gzip, br");
            if let Some(tag) = tag {
                request = request.header("if-none-match", tag);
            }
            answered(app.answer(request.body(Vec::new()).unwrap())).unwrap()
        };
        let whole = asked(None);
        assert_eq!(Pieces::held_by(&whole).is_some(), streams);
        let tag = whole.headers()["etag"].to_str().unwrap().to_owned();
        let same = asked(Some(&tag));
        assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
        assert!(Pieces::held_by(&same).is_none(), "it holds nothing to send");
        assert_eq!(same.headers()["etag"], tag);
        assert_eq!(same.headers().get("vary"), whole.headers().get("vary"));
        tag
    };
    let here = tag(asset.clone(), false);
    assert!(here.starts_with("W/\""), "{here}");
    let streamed = tag(asset.clone(), true);
    assert!(streamed.starts_with('"'), "{streamed}");
    for streams in [false, true] {
        let packed = asset
            .clone()
            .packed(beforehand, "packed".repeat(400).into_bytes());
        let packed = tag(packed, streams);
        assert!(packed.starts_with('"'), "{packed}");
    }
}

#[test]
fn a_file_is_sent_from_where_the_site_keeps_it_where_its_host_streams() {
    // Bytes of the program's own, and bytes the site was handed.
    let lasting = site();
    let own = Spa::new(Page::new(PAGE.as_bytes()))
        .asset(Asset::hashed(
            SCRIPT,
            "text/javascript",
            b"start()".to_vec(),
        ))
        .path("/")
        .site()
        .unwrap();
    for site in [lasting, own] {
        let host = host(App::new(()).spa(site.clone()).unwrap());
        let part = host.get(SCRIPT).header("range", "bytes=0-4").answer();
        let part = part.unwrap().into_response();
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.headers()["content-length"], "5");
        assert_eq!(part.headers()["content-type"], "text/javascript");
        assert_eq!(part.body(), b"start");
        let whole = host.get(SCRIPT).answer().unwrap();
        whole.status(200).unwrap().text("start()").unwrap();
        let started = |runs: Runs| {
            let app = App::new(()).spa(site.clone()).unwrap();
            let app = answered(app.start(runs)).unwrap().unwrap();
            let request = http::Request::get(SCRIPT).header("range", "bytes=0-4");
            answered(app.answer(request.body(Vec::new()).unwrap())).unwrap()
        };
        let streamed = started(Runs::nothing().streams());
        assert_eq!(streamed.status(), StatusCode::PARTIAL_CONTENT);
        assert!(Pieces::held_by(&streamed).is_some());
        assert_eq!(streamed.body(), b"");
        let answered_whole = started(Runs::nothing());
        assert_eq!(answered_whole.status(), StatusCode::PARTIAL_CONTENT);
        assert!(Pieces::held_by(&answered_whole).is_none());
        assert_eq!(answered_whole.body(), b"start");
    }
}
