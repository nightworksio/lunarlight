use lunarlight_moth::{Group, RouteError, TestHost};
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
fn a_304_says_the_tag_its_answer_was_packed_with_here_or_beforehand() {
    let text = "start();".repeat(400);
    let beforehand = lunarlight_spa::Coding::Brotli;
    let asset = Asset::hashed(SCRIPT, "text/javascript", text.into_bytes());
    let tag = |asset: Asset| {
        let site = Spa::new(Page::new(PAGE.as_bytes())).asset(asset);
        let host = host(App::new(()).spa(site.path("/").site().unwrap()).unwrap());
        let asked = || host.get(SCRIPT).header("accept-encoding", "gzip, br");
        let whole = asked().answer().unwrap().into_response();
        let tag = whole.headers()["etag"].to_str().unwrap().to_owned();
        let same = asked().header("if-none-match", &tag).answer().unwrap();
        let same = same.into_response();
        assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(same.headers()["etag"], tag);
        assert_eq!(same.headers()["vary"], whole.headers()["vary"]);
        tag
    };
    let here = tag(asset.clone());
    assert!(here.starts_with("W/\""), "{here}");
    let packed = tag(asset.packed(beforehand, "packed".repeat(400).into_bytes()));
    assert!(packed.starts_with('"'), "{packed}");
}
