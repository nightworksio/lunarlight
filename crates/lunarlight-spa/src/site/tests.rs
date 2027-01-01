use lunarlight_http::csp::{Directive, Source};
use lunarlight_http::{EntityTag, HostName, SecurityHeaders, SecurityPart};

use super::*;
use crate::{Asset, Coding, Entry, Error, Keeping, Kept, Kind, List, Page, Spa};

const PAGE: &str = "<script type=\"module\" src=\"/app-3f9c2a1b.js\"></script>";

const SCRIPT: &str = "/app-3f9c2a1b.js";

fn script() -> Asset {
    Asset::hashed(SCRIPT, "text/javascript", &b"0123456789"[..])
}

fn spa() -> Spa {
    let gzip = lunarlight_gzip::write(b"0123456789");
    Spa::new(Page::new(PAGE.as_bytes()))
        .asset(
            script()
                .packed(Coding::Brotli, &b"brotli"[..])
                .packed(Coding::Gzip, gzip),
        )
        .asset(Asset::named(
            "/robots.txt",
            "text/plain",
            &b"User-agent: *"[..],
        ))
        .path("/")
        .path("/notes/{id}")
        .path("/about.js")
}

fn site() -> Site {
    // `/about.js` is a path of the app's own though it ends as a file does,
    // as nothing in it is a parameter.
    spa().site().unwrap()
}

fn asked(headers: &[(&str, &str)]) -> Headers {
    Headers::received(headers.iter().copied())
}

fn get<'s>(site: &'s Site, path: &str, headers: &[(&str, &str)]) -> Answer<'s> {
    site.answer("GET", path, &asked(headers)).unwrap()
}

/// The names of an answer's headers but the security ones, in order.
fn names(answer: &Answer<'_>, site: &Site) -> Vec<&'static str> {
    let security = site.security_headers().iter();
    let security: Vec<_> = security
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let headers: Vec<_> = answer.headers().collect();
    let own = headers.strip_suffix(security.as_slice()).unwrap();
    own.iter().map(|(name, _)| *name).collect()
}

fn refused(spa: Spa) -> (Kind, String) {
    let error: Error = spa.site().unwrap_err();
    (error.reason(), error.subject().to_owned())
}

#[test]
fn a_file_is_answered_whole_with_what_it_is_and_how_long_it_is_kept() {
    let site = site();
    let answer = get(&site, SCRIPT, &[]);
    assert_eq!((answer.status(), answer.body()), (200, &b"0123456789"[..]));
    assert_eq!(
        names(&answer, &site),
        [
            "cache-control",
            "etag",
            "vary",
            "accept-ranges",
            "content-type",
            "content-length"
        ]
    );
    assert_eq!(
        answer.header("cache-control"),
        Some("public, max-age=31536000, immutable")
    );
    assert_eq!(answer.header("vary"), Some("Accept-Encoding"));
    assert_eq!(answer.header("accept-ranges"), Some("bytes"));
    assert_eq!(answer.header("content-type"), Some("text/javascript"));
    assert_eq!(answer.header("content-length"), Some("10"));
    assert_eq!(answer.header("content-encoding"), None);
    let robots = get(&site, "/robots.txt", &[]);
    assert_eq!(robots.header("cache-control"), Some("no-cache"));
    assert_eq!(robots.header("vary"), None);
}

#[test]
fn each_coding_is_a_version_of_its_own() {
    let site = site();
    let plain = get(&site, SCRIPT, &[]);
    let packed = get(
        &site,
        SCRIPT,
        &[("Accept-Encoding", "gzip;q=0.5"), ("Accept-Encoding", "br")],
    );
    assert_eq!(packed.body(), b"brotli");
    assert_eq!(packed.header("content-encoding"), Some("br"));
    assert_eq!(packed.header("content-length"), Some("6"));
    let (one, other) = (
        plain.header("etag").unwrap(),
        packed.header("etag").unwrap(),
    );
    assert_ne!(one, other);
    assert!(!EntityTag::read(other).unwrap().is_weak());
    let held = get(
        &site,
        SCRIPT,
        &[("Accept-Encoding", "br"), ("If-None-Match", other)],
    );
    assert_eq!((held.status(), held.body()), (304, &b""[..]));
    assert_eq!(names(&held, &site), ["cache-control", "etag", "vary"]);
    // The answer it stands for is the packed one, and a whole one says so
    // itself.
    let whole = held.whole().unwrap();
    assert_eq!(
        (whole.coding, whole.media, whole.length),
        (Some(Coding::Brotli), "text/javascript", 6)
    );
    let bare = get(&site, SCRIPT, &[("If-None-Match", one)]);
    let whole = bare.whole().unwrap();
    assert_eq!((whole.coding, whole.length), (None, 10));
    assert_eq!((plain.whole(), packed.whole()), (None, None));
    let other_form = get(
        &site,
        SCRIPT,
        &[("Accept-Encoding", "br"), ("If-None-Match", one)],
    );
    assert_eq!(other_form.status(), 200);
}

#[test]
fn what_is_the_same_in_each_answer_is_lent_and_not_written_again() {
    let site = site();
    let answers = [get(&site, SCRIPT, &[]), get(&site, SCRIPT, &[])];
    for name in [
        "cache-control",
        "content-security-policy",
        "content-type",
        "etag",
        "vary",
    ] {
        let lent = answers
            .each_ref()
            .map(|answer| answer.header(name).unwrap().as_ptr());
        assert_eq!(lent[0], lent[1], "{name}");
    }
}

#[test]
fn a_head_is_a_get_without_its_bytes_and_any_other_method_is_refused() {
    let site = site();
    let none = Headers::new();
    let get = site.answer("GET", SCRIPT, &none).unwrap();
    let head = site.answer("HEAD", SCRIPT, &none).unwrap();
    assert_eq!(
        (head.status(), head.headers().collect::<Vec<_>>()),
        (get.status(), get.headers().collect::<Vec<_>>())
    );
    assert_eq!(head.body(), b"");
    let range = asked(&[("Range", "bytes=0-1")]);
    assert_eq!(site.answer("HEAD", SCRIPT, &range).unwrap().status(), 200);
    for path in [SCRIPT, "/"] {
        let post = site.answer("POST", path, &none).unwrap();
        assert_eq!((post.status(), post.body()), (405, &b""[..]));
        assert_eq!(post.header("allow"), Some("GET, HEAD"));
        assert_eq!(names(&post, &site), ["allow", "content-length"]);
        assert_eq!(post.header("content-length"), Some("0"));
    }
    assert_eq!(site.answer("POST", "/nowhere", &none), None);
}

#[test]
fn a_part_is_answered_of_the_version_its_client_holds() {
    let site = site();
    let part = get(&site, SCRIPT, &[("Range", "bytes=2-4")]);
    assert_eq!((part.status(), part.body()), (206, &b"234"[..]));
    assert_eq!(part.header("content-range"), Some("bytes 2-4/10"));
    assert_eq!(part.header("content-length"), Some("3"));
    let last = get(
        &site,
        SCRIPT,
        &[("Range", "bytes=-1"), ("Accept-Encoding", "br")],
    );
    assert_eq!(
        (last.body(), last.header("content-range")),
        (&b"i"[..], Some("bytes 5-5/6"))
    );
    let beyond = get(&site, SCRIPT, &[("Range", "bytes=10-")]);
    assert_eq!((beyond.status(), beyond.body()), (416, &b""[..]));
    assert_eq!(beyond.header("content-range"), Some("bytes */10"));
    assert_eq!(
        names(&beyond, &site),
        ["accept-ranges", "content-range", "content-length", "vary"]
    );
    let other = get(
        &site,
        SCRIPT,
        &[("Range", "bytes=2-4"), ("If-Range", "\"other\"")],
    );
    assert_eq!((other.status(), other.body().len()), (200, 10));
}

#[test]
fn an_answer_keeps_its_bytes_where_the_site_does() {
    let site = site();
    let part = get(&site, SCRIPT, &[("Range", "bytes=2-4")]);
    assert_eq!(part.kept(), Kept::Lasting(b"234"));
    let head = site.answer("HEAD", SCRIPT, &Headers::new()).unwrap();
    assert_eq!(head.kept(), Kept::Lasting(b""));
    let gzip = get(&site, SCRIPT, &[("Accept-Encoding", "gzip")]);
    let Kept::Shared { bytes, range } = gzip.kept() else {
        panic!("bytes packed here are shared");
    };
    assert_eq!(bytes.get(range.clone()), Some(gzip.body()));
    assert_eq!(range, 0..gzip.body().len());
    let shown = format!("Kept {{ length: {}, .. }}", range.len());
    assert_eq!(format!("{:?}", gzip.kept()), shown);
    assert_eq!(
        format!("{:?}", Kept::Lasting(b"abc")),
        "Kept { length: 3, .. }"
    );
}

#[test]
fn a_request_for_another_version_is_a_412() {
    let site = site();
    let failed = get(&site, SCRIPT, &[("If-Match", "\"other\"")]);
    assert_eq!((failed.status(), failed.body()), (412, &b""[..]));
    assert_eq!(names(&failed, &site), ["content-length", "vary"]);
    let tag = get(&site, SCRIPT, &[]).header("etag").unwrap().to_owned();
    assert_eq!(get(&site, SCRIPT, &[("If-Match", &tag)]).status(), 200);
}

#[test]
fn the_page_is_answered_at_the_app_s_own_paths_and_nowhere_else() {
    let site = site();
    for path in ["/", "/notes/7", "/notes/jane.doe", "/about.js"] {
        let page = get(&site, path, &[]);
        assert_eq!(
            (page.status(), page.body()),
            (200, PAGE.as_bytes()),
            "{path}"
        );
        assert_eq!(page.header("cache-control"), Some("no-cache"));
        assert_eq!(
            page.header("content-type"),
            Some("text/html; charset=utf-8")
        );
        assert!(page.header("etag").is_some());
    }
    for path in [
        "/api/notes",
        "/notes",
        "/notes/old.js",
        "/notes/old.txt",
        "/app-0ld0ld00.js",
    ] {
        assert_eq!(site.answer("GET", path, &Headers::new()), None, "{path}");
    }
    let paths: Vec<&str> = site.paths().collect();
    assert_eq!(
        paths,
        [SCRIPT, "/robots.txt", "/", "/notes/{id}", "/about.js"]
    );
}

#[test]
fn another_spelling_of_a_file_is_no_file_and_none_of_a_file_that_is_gone_is_the_page() {
    let site = site();
    let status = |path: &str| {
        let answer = site.answer("GET", path, &Headers::new());
        answer.map(|answer| answer.status())
    };
    for path in [
        // The file that is there, written otherwise.
        "/APP-3f9c2a1b.js",
        "/app-3f9c2a1b%2ejs",
        "//app-3f9c2a1b.js",
        "/./app-3f9c2a1b.js",
        "/app-3f9c2a1b.js?v=1",
        "\\app-3f9c2a1b.js",
        "app-3f9c2a1b.js",
        // One that is not, below a path with a parameter.
        "/notes/old%2Ejs",
        "/notes/old%2ejs",
        "/notes/OLD.JS",
        "/notes/a%2Fold.js",
        "/notes/a%2fold%2Etxt",
        "/notes/a\\old.js",
        // What a client resolves is none of the app's.
        "/notes/..",
        "/notes/%2e%2E",
        "/notes/7?tab=1",
        "/notes/",
    ] {
        assert_eq!(status(path), None, "{path}");
    }
    // A value may hold an escaped slash, a `\` or a dot, and is the page's.
    for path in ["/notes/a%2Fb", "/notes/a\\b", "/notes/v1.2", "/notes/%zz"] {
        assert_eq!(status(path), Some(200), "{path}");
    }
}

#[test]
fn every_answer_carries_the_policy_the_page_needs() {
    let page = "<style>p{}</style><script>a()</script>";
    let module = Asset::named("/a.wasm", "Application/WASM; a=b", &b""[..]);
    let policy = |spa: Spa| {
        let site = spa.path("/").site().unwrap();
        let answer = get(&site, "/", &[]);
        answer.header("content-security-policy").unwrap().to_owned()
    };
    let bare = policy(Spa::new(Page::new(&b"<p>"[..])));
    assert_eq!(
        bare,
        "default-src 'self'; script-src 'self'; style-src 'self'; object-src 'none'; \
         base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    );
    // The SHA-256 of `a()` and of `p{}`, in base64.
    let digest = |text: &str| {
        let digest = lunarlight_crypto::Digest::of(text);
        lunarlight_encoding::encode_base64(digest.as_bytes())
    };
    let whole = policy(Spa::new(Page::new(page.as_bytes())).asset(module));
    let scripts = format!(
        "script-src 'self' 'wasm-unsafe-eval' 'sha256-{}';",
        digest("a()")
    );
    let styles = format!("style-src 'self' 'sha256-{}';", digest("p{}"));
    assert!(whole.contains(&scripts), "{whole}");
    assert!(whole.contains(&styles), "{whole}");

    let site = site();
    let given: Vec<&str> = site
        .security_headers()
        .iter()
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        given,
        [
            "content-security-policy",
            "x-content-type-options",
            "referrer-policy",
            "x-frame-options",
        ]
    );
    let framed = spa().security_headers(|policy| {
        lunarlight_http::SecurityHeaders::strict()
            .csp(policy)
            .framed_by_own_pages()
    });
    let framed = framed.site().unwrap();
    assert_eq!(
        get(&framed, "/", &[]).header("x-frame-options"),
        Some("SAMEORIGIN")
    );
}

#[test]
fn what_the_page_loads_from_outside_is_held_to_the_policy_that_is_sent() {
    let host = |name: &str| Source::Host(HostName::new(name).unwrap());
    let page = "<style>p{}</style><link rel=icon href=\"data:image/png,a\">\
        <link rel=stylesheet href=\"//css.example/a.css\">\
        <script src=\"https://cdn.example/a.js\"></script>";
    let app = || Spa::new(Page::new(page.as_bytes())).path("/");
    let outside = |subject: &str| (Kind::Outside, subject.to_owned());
    assert_eq!(refused(app()), outside("<link> data:image/png"));
    let icon = || app().outside(Directive::ImgSrc, Source::Data);
    assert_eq!(refused(icon()), outside("<link> //css.example/a.css"));
    let styled = || icon().outside(Directive::StyleSrc, host("css.example"));
    let script = outside("<script> https://cdn.example/a.js");
    assert_eq!(refused(styled()), script);
    let whole = || styled().outside(Directive::ScriptSrc, host("cdn.example"));
    let policy = |spa: Spa| spa.site().unwrap().security_headers()[0].1.clone();
    let sent = policy(whole().outside(Directive::ImgSrc, host("img.example")));
    assert!(sent.contains("script-src 'self' cdn.example; "), "{sent}");
    assert!(sent.contains("' css.example; object-src 'none'"), "{sent}");
    assert!(
        sent.contains("; img-src 'self' data: img.example;"),
        "{sent}"
    );
    assert_eq!(sent.matches("img-src").count(), 1, "{sent}");

    // What is sent decides: a source that was named and taken out again lets
    // nothing in, and one that is written into the policy itself does.
    let taken = whole().security_headers(|policy| {
        let policy = policy.set(Directive::ScriptSrc, [Source::SelfOnly]);
        SecurityHeaders::strict().csp(policy)
    });
    assert_eq!(refused(taken), script);
    let written = styled().security_headers(|policy| {
        let policy = policy.set(Directive::ScriptSrc, [Source::Https]);
        SecurityHeaders::strict().csp(policy)
    });
    assert!(written.site().is_ok());
    let none = app().security_headers(|_| SecurityHeaders::strict().without(SecurityPart::Csp));
    assert!(none.site().is_ok());

    // It is looked for last.
    let page = format!("{page}<script src=\"/gone.js\"></script>");
    let gone = Spa::new(Page::new(page.into_bytes())).path("/");
    assert_eq!(refused(gone), (Kind::Missing, "/gone.js".to_owned()));
}

#[test]
fn an_app_that_is_wrong_is_not_served() {
    let app = |page: &'static str| Spa::new(Page::new(page.as_bytes())).path("/");
    let missing = (Kind::Missing, SCRIPT.to_owned());
    assert_eq!(refused(app(PAGE)), missing);
    assert!(app(PAGE).elsewhere(SCRIPT).site().is_ok());
    let twice = (Kind::Repeated, SCRIPT.to_owned());
    assert_eq!(refused(app("").asset(script()).asset(script())), twice);
    assert_eq!(refused(app("").asset(script()).path(SCRIPT)), twice);
    assert_eq!(refused(app("").path("/")), (Kind::Repeated, "/".to_owned()));
    assert_eq!(refused(app("").path("a")), (Kind::Template, "a".to_owned()));
    let pathless = Spa::new(Page::new(&b""[..]));
    assert_eq!(refused(pathless), (Kind::Pathless, String::new()));
    assert_eq!(refused(app("<base>")).0, Kind::Base);
    let unhashed = Asset::hashed("/a.js", "text/javascript", &b""[..]);
    assert_eq!(refused(app("").asset(unhashed)).0, Kind::Unhashed);
    let page = Page::new(&b""[..]).packed(Coding::Gzip, &b""[..]);
    let packed = refused(Spa::new(page).path("/"));
    assert_eq!(packed, (Kind::Packed, "the page".to_owned()));
}

#[test]
fn an_app_is_made_of_the_list_a_build_wrote() {
    let list = List::new(Entry::of("index.html", PAGE.as_bytes())).with(
        SCRIPT,
        "text/javascript",
        Keeping::Year,
        Entry::of("app.js", b"a()").packed(Coding::Brotli, "app.js.br", b"br"),
    );
    let read = |name: &str| match name {
        "index.html" => Some(PAGE.as_bytes()),
        "app.js" => Some(&b"a()"[..]),
        "app.js.br" => Some(&b"br"[..]),
        _ => None,
    };
    let site = Spa::of(&list, read).unwrap().path("/").site().unwrap();
    let packed = get(&site, SCRIPT, &[("Accept-Encoding", "br")]);
    assert_eq!(packed.body(), b"br");
    assert_eq!(
        packed.header("cache-control"),
        Some("public, max-age=31536000, immutable")
    );
    let own = Asset::hashed(SCRIPT, "text/javascript", &b"br"[..]);
    let own = Spa::new(Page::new(&b""[..]))
        .asset(own)
        .path("/")
        .site()
        .unwrap();
    let own = get(&own, SCRIPT, &[]).header("etag").map(str::to_owned);
    assert_eq!(packed.header("etag").map(str::to_owned), own);
    let without = Spa::of(&list, |name| read(name).filter(|_| name != "app.js.br"));
    let error = without.unwrap_err();
    assert_eq!((error.kind(), error.subject()), ("missing", "app.js.br"));
}

#[test]
fn nothing_that_is_served_is_printed() {
    let site = site();
    let shown = format!("{site:?} {:?}", spa());
    assert!(shown.starts_with("Site { files: 2, paths: [\"/\", \"/notes/{id}\", \"/about.js\"]"));
    assert!(shown.contains("Spa { assets: 2, paths: ["));
    assert!(!shown.contains("0123456789"));
}
