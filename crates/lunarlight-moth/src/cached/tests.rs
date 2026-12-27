use http::header::VARY;
use http::{HeaderValue, Method, Request};
use lunarlight_http::conditional::FIELDS;
use lunarlight_http::{CacheDirective, Nonce};

use super::*;
use crate::testing::{answered, kind};
use crate::{App, File};

/// A minute of any cache.
fn minute() -> CacheControl {
    CacheControl::read("public, max-age=60").unwrap()
}

/// The answer `cached` gives a request of `method` with `headers`.
fn asked<A>(
    cached: impl Fn() -> Cached<A> + Send + Sync + 'static,
    method: Method,
    headers: &[(&str, &str)],
) -> Response
where
    A: Answer + Send + 'static,
{
    let handler = move |asked: Conditions| std::future::ready(cached().asked(asked));
    let app = App::new(()).get("/", handler).unwrap();
    let mut request = Request::builder().method(method).uri("/");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    answered(&app, request.body(Vec::new()).unwrap())
}

/// The headers of `answer` that say how it is kept or what it is, in the
/// order of their names.
fn shown(answer: &Response) -> Vec<String> {
    let mut said: Vec<String> = answer
        .headers()
        .iter()
        .filter(|(name, _)| {
            [
                "cache-control",
                "content-type",
                "etag",
                "last-modified",
                "vary",
            ]
            .contains(&name.as_str())
        })
        .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap()))
        .collect();
    said.sort_unstable();
    said
}

/// The version `"v1"`, last changed as 1970 began.
fn first() -> Revision {
    let tag = EntityTag::read("\"v1\"").unwrap();
    let epoch = std::time::SystemTime::UNIX_EPOCH;
    Revision::new().tagged(tag).modified(epoch).unwrap()
}

#[test]
fn an_answer_says_how_it_is_kept_which_version_it_is_and_what_it_varies_by() {
    let plain = asked(|| Cached::new("note", minute()), Method::GET, &[]);
    assert_eq!(plain.body(), b"note");
    assert_eq!(
        shown(&plain),
        [
            "cache-control: public, max-age=60",
            "content-type: text/plain; charset=utf-8",
        ]
    );
    let whole = || {
        let cached = Cached::new("note", minute()).version(first());
        cached.vary(["Accept", "accept"]).vary(["Accept-Language"])
    };
    assert_eq!(
        shown(&asked(whole, Method::GET, &[])),
        [
            "cache-control: public, max-age=60",
            "content-type: text/plain; charset=utf-8",
            "etag: \"v1\"",
            "last-modified: Thu, 01 Jan 1970 00:00:00 GMT",
            "vary: Accept, Accept-Language",
        ]
    );
}

#[test]
fn what_an_answer_varies_by_already_is_kept_as_one_line() {
    let varied = || {
        let mut response = Response::new(Vec::new());
        for value in ["Accept", "Origin, accept"] {
            let value = HeaderValue::from_static(value);
            response.headers_mut().append(VARY, value);
        }
        Cached::new(response, minute()).vary(["accept", "Cookie"])
    };
    let answer = asked(varied, Method::GET, &[]);
    let lines: Vec<_> = answer.headers().get_all(VARY).iter().collect();
    assert_eq!(lines, ["Accept, Origin, Cookie"]);
}

#[test]
fn an_answer_that_varies_by_anything_says_that_alone_and_a_name_no_header_has_is_left_out() {
    let vary = |names: &'static [&'static str]| {
        let cached = move || Cached::new("note", minute()).vary(names.iter().copied());
        let answer = asked(cached, Method::GET, &[]);
        let vary = answer.headers().get(VARY);
        vary.map(|value| value.to_str().unwrap().to_owned())
    };
    assert_eq!(vary(&["Accept", "*", "Cookie"]).as_deref(), Some("*"));
    let named = vary(&["caf\u{e9}", "a b", "Accept"]);
    assert_eq!(named.as_deref(), Some("Accept"));
    assert_eq!(vary(&["a b"]), None);
}

#[test]
fn a_client_that_holds_the_version_is_answered_a_304_without_what_a_body_is() {
    let cached = || {
        let cached = Cached::new("note", minute()).version(first());
        cached.vary(["Accept"])
    };
    for method in [Method::GET, Method::HEAD] {
        let held = [("if-none-match", "\"v1\"")];
        let answer = asked(cached, method, &held);
        assert_eq!(answer.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(answer.body(), b"");
        assert_eq!(
            shown(&answer),
            [
                "cache-control: public, max-age=60",
                "etag: \"v1\"",
                "vary: Accept",
            ]
        );
    }
    let dated = || {
        let epoch = std::time::SystemTime::UNIX_EPOCH;
        let held = Revision::new().modified(epoch).unwrap();
        Cached::new("note", minute()).version(held)
    };
    let since = [("if-modified-since", "Thu, 01 Jan 1970 00:00:00 GMT")];
    let answer = asked(dated, Method::GET, &since);
    assert_eq!(answer.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(answer.headers()["last-modified"], since[0].1);
    let other = asked(cached, Method::GET, &[("if-none-match", "\"v2\"")]);
    assert_eq!(
        (other.status(), other.body().as_slice()),
        (StatusCode::OK, &b"note"[..])
    );
}

#[test]
fn a_request_for_another_version_is_a_412_that_says_nothing_of_the_answer() {
    let cached = || Cached::new("note", minute()).version(first());
    let answer = asked(cached, Method::GET, &[("if-match", "\"v2\"")]);
    assert_eq!(answer.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(answer.body(), b"");
    assert_eq!(shown(&answer), Vec::<String>::new());
}

#[test]
fn a_tag_made_of_the_body_is_its_own_and_in_place_of_the_version_s() {
    let tag = |body: &'static str| {
        let cached = move || Cached::new(body, minute()).version(first()).etag_of_body();
        let answer = asked(cached, Method::GET, &[]);
        let tag = answer.headers()["etag"].to_str().unwrap().to_owned();
        let again = asked(cached, Method::GET, &[("if-none-match", tag.as_str())]);
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        tag
    };
    let digest = Digest::of("note");
    assert_eq!(
        tag("note"),
        EntityTag::of_sha256(digest.as_bytes()).to_string()
    );
    assert_ne!(tag("note"), tag("notes"));
}

#[test]
fn an_answer_that_is_no_success_is_answered_as_it_is() {
    let gone = || {
        let answer = (StatusCode::GONE, "gone");
        Cached::new(answer, minute()).version(first())
    };
    let answer = asked(gone, Method::GET, &[("if-none-match", "\"v1\"")]);
    assert_eq!(answer.status(), StatusCode::GONE);
    assert_eq!(shown(&answer), ["content-type: text/plain; charset=utf-8"]);
    let refused = || Cached::new(Refusal::NotFound, minute()).etag_of_body();
    let answer = asked(refused, Method::GET, &[]);
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert!(!answer.headers().contains_key(CACHE_CONTROL));
}

#[test]
fn a_page_with_a_nonce_is_kept_by_no_cache_however_it_is_said_to_be() {
    let app = App::new(())
        .random(lunarlight_testkit::FakeRandom::seeded(1))
        .get("/", |nonce: Nonce| async move {
            Cached::new(nonce.as_str().to_owned(), minute())
        })
        .unwrap();
    let request = Request::get("/").body(Vec::new()).unwrap();
    assert_eq!(answered(&app, request).headers()[CACHE_CONTROL], "no-store");
}

#[test]
fn a_change_is_held_to_the_version_it_is_for() {
    let app = |held: Option<Revision>| {
        let save = move |asked: Conditions| std::future::ready(precondition(&asked, held.as_ref()));
        App::new(())
            .put("/", save.clone())
            .and_then(|app| app.get("/", save))
            .unwrap()
    };
    let sent = |app: &App<()>, method: Method, name: &str, value: &str| {
        let request = Request::builder().method(method).uri("/");
        let request = request.header(name, value).body(Vec::new()).unwrap();
        answered(app, request)
    };
    let there = app(Some(first()));
    let held = sent(&there, Method::PUT, "if-match", "\"v1\"");
    assert_eq!(held.status(), StatusCode::NO_CONTENT);
    let stale = sent(&there, Method::PUT, "if-match", "\"v0\"");
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(kind(&stale), "precondition");
    // A read whose client holds the version is another's to answer.
    let read = sent(&there, Method::GET, "if-none-match", "\"v1\"");
    assert_eq!(read.status(), StatusCode::NO_CONTENT);
    let made = sent(&there, Method::PUT, "if-none-match", "*");
    assert_eq!(made.status(), StatusCode::PRECONDITION_FAILED);
    let none = sent(&app(None), Method::PUT, "if-none-match", "*");
    assert_eq!(none.status(), StatusCode::NO_CONTENT);
}

#[test]
fn the_refusal_of_another_version_says_what_to_do() {
    let asked = Conditions::read(
        "PUT",
        &lunarlight_http::Headers::received([(FIELDS[0], "*")]),
    );
    let Err(Refusal::Feature { refused }) = precondition(&asked, None) else {
        panic!("another version is a feature's refusal");
    };
    assert_eq!(refused.refused::<OtherVersion>(), Some(&OtherVersion));
    assert_eq!(OtherVersion.to_string(), refused.to_string());
    assert_eq!(
        refused.to_string(),
        "the request is for another version of what it names"
    );
    assert_eq!(
        refused.explanation(),
        [
            "The request is for another version.",
            "Nothing was changed: what it names is not the version the request says.",
            "Read it again, and send the change for the version it is.",
        ]
    );
}

#[test]
fn a_cache_control_that_is_not_made_is_the_application_s_fault() {
    let refused = CacheControl::new([CacheDirective::Public, CacheDirective::NoStore]);
    let refused = refused.unwrap_err();
    let Outcome::Refused(refusal) = refused.answer().0 else {
        panic!("what cannot be said is a refusal");
    };
    assert_eq!(refusal, Refusal::from(refused));
    assert_eq!(
        (refusal.kind(), refusal.status().as_u16()),
        ("cache_control", 500)
    );
    let Refusal::Feature { refused } = refusal else {
        panic!("it is a feature's refusal");
    };
    assert_eq!(refused.cause(), Some("contradiction"));
    assert_eq!(
        refused.explanation(),
        [
            "The application could not say how its answer is kept.",
            "What was asked may have been done: the fault is in how it is answered.",
            "Report it to whoever runs the application: two directives contradict, or one is said twice.",
        ]
    );
}

#[test]
fn a_cached_answer_shows_how_it_is_kept_alone() {
    let cached = Cached::new(File::new("hunter2"), minute());
    assert_eq!(
        format!("{cached:?}"),
        "Cached { kept: \"public, max-age=60\", .. }"
    );
}

#[test]
fn a_body_still_to_be_written_is_no_version_of_its_own() {
    let tag = HeaderValue::from_static("\"v1\"");
    let of = |revision: Revision| {
        let written = move |answer: crate::AnswerStream, asked: Conditions| {
            let pieces = answer.produced(1, |writer| std::future::ready(writer.end()));
            let cached = Cached::new(pieces, minute()).version(revision.clone());
            std::future::ready(cached.etag_of_body().asked(asked))
        };
        App::new(()).get("/", written).unwrap()
    };
    let asking = |app: &App<()>, held: &HeaderValue| {
        let request = Request::get("/").header("if-none-match", held);
        answered(app, request.body(Vec::new()).unwrap())
    };
    let empty = EntityTag::of_sha256(Digest::of("").as_bytes());
    let empty = Revision::new().tagged(empty).write();
    let (_, empty) = empty.into_iter().next().unwrap();
    let untold = asking(
        &of(Revision::new()),
        &HeaderValue::from_str(&empty).unwrap(),
    );
    assert_eq!(untold.status(), StatusCode::OK);
    assert!(!untold.headers().contains_key("etag"));
    // The version its handler gives it is its own all the same.
    let told = of(Revision::new().tagged(EntityTag::read("\"v1\"").unwrap()));
    assert_eq!(asking(&told, &tag).status(), StatusCode::NOT_MODIFIED);
}
