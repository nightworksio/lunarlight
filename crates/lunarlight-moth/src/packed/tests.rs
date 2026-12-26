use http::header::{CONTENT_DISPOSITION, VARY};
use http::request::Parts;
use http::{Method, Request, StatusCode};
use lunarlight_gzip::{Limits, read};

use super::*;
use crate::testing::answered;
use crate::{Admission, App, Need, Refusal, Runs, Stage, Wiring, mark_admitted};

/// How long the tests' answer is: at the least that is packed.
const LONG: usize = 1024;

/// An answer of `length` bytes, said to be `media`, with `headers`.
fn long(length: usize, media: &str, headers: &[(&'static str, &str)]) -> Response {
    let mut response = Response::new(vec![b'a'; length]);
    let named = [("content-type", media)];
    for (name, value) in named.iter().chain(headers) {
        let value = HeaderValue::from_str(value).unwrap();
        response.headers_mut().append(*name, value);
    }
    response
}

/// An application whose `/` answers with `answer`, and reads whether [`Staff`]
/// asked where it is admitted.
fn answering<A: Answer + Send + 'static>(
    answer: impl Fn() -> A + Send + Sync + 'static,
) -> App<()> {
    let handler = move || std::future::ready(answer());
    let staff = Wiring::where_given(Need::admission::<Staff>("staff", "`Staff`"));
    App::new(())
        .mounted(Method::GET, "/", staff, handler)
        .unwrap()
}

/// What `app` answers a request of `method` for `/` with `headers`.
fn asked(app: &App<()>, method: Method, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::builder().method(method).uri("/");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    answered(app, request.body(Vec::new()).unwrap())
}

/// What a client that reads gzip says.
const TAKES: (&str, &str) = ("accept-encoding", "gzip");

/// How `answer` says it is packed: its coding and what it varies by.
fn said(answer: &Response) -> (Option<&str>, Option<&str>) {
    let read = |name| {
        let value: Option<&HeaderValue> = answer.headers().get(name);
        value.map(|value| value.to_str().unwrap())
    };
    (read(CONTENT_ENCODING), read(VARY))
}

/// An answer that is packed, one that would be for another client, and one
/// that is left as it is whoever asks.
const PACKED: (Option<&str>, Option<&str>) = (Some("gzip"), Some("Accept-Encoding"));
const PLAIN: (Option<&str>, Option<&str>) = (None, Some("Accept-Encoding"));
const LEFT: (Option<&str>, Option<&str>) = (None, None);

/// How the answer `app` gives a client that reads gzip is packed.
fn packs(app: &App<()>) -> (Option<String>, Option<String>) {
    let answer = asked(app, Method::GET, &[TAKES]);
    let (coding, vary) = said(&answer);
    (coding.map(str::to_owned), vary.map(str::to_owned))
}

/// `said`, held.
fn held(said: (Option<&str>, Option<&str>)) -> (Option<String>, Option<String>) {
    (said.0.map(str::to_owned), said.1.map(str::to_owned))
}

#[test]
fn an_answer_is_packed_for_a_client_that_takes_it_and_varies_by_what_it_said() {
    let app = answering(|| long(LONG, "text/plain", &[("content-length", "1024")]));
    let packed = asked(&app, Method::GET, &[TAKES]);
    assert_eq!(said(&packed), PACKED);
    let length = packed.headers()[CONTENT_LENGTH].to_str().unwrap();
    assert_eq!(length, packed.body().len().to_string());
    assert!(packed.body().len() < 100, "{}", packed.body().len());
    assert_eq!(
        read(packed.body(), Limits::new()).unwrap(),
        vec![b'a'; LONG]
    );
    for headers in [
        &[][..],
        &[("accept-encoding", "br")],
        &[("accept-encoding", "")],
        &[("accept-encoding", "gzip;q=0")],
        &[("accept-encoding", "br, *;q=0")],
    ] {
        let plain = asked(&app, Method::GET, headers);
        assert_eq!(said(&plain), PLAIN, "{headers:?}");
        assert_eq!(plain.body(), &vec![b'a'; LONG]);
        assert_eq!(plain.headers()[CONTENT_LENGTH], "1024");
    }
    let lines = [("accept-encoding", "br"), ("accept-encoding", "x-gzip")];
    assert_eq!(said(&asked(&app, Method::GET, &lines)), PACKED);
}

#[test]
fn a_length_no_handler_wrote_is_left_to_the_host() {
    let packed = asked(
        &answering(|| long(LONG, "text/plain", &[])),
        Method::GET,
        &[TAKES],
    );
    assert_eq!(said(&packed), PACKED);
    assert!(!packed.headers().contains_key(CONTENT_LENGTH));
}

#[test]
fn an_accept_encoding_that_is_no_text_names_no_coding() {
    let app = answering(|| long(LONG, "text/plain", &[]));
    let mut request = Request::get("/").body(Vec::new()).unwrap();
    let raw = HeaderValue::from_bytes(b"gzip\xff").unwrap();
    request.headers_mut().insert(ACCEPT_ENCODING, raw);
    assert_eq!(said(&answered(&app, request)), PLAIN);
}

#[test]
fn a_head_is_told_what_its_get_is_told_and_sent_no_body() {
    let tagged = [("content-length", "1024"), ("etag", "\"v1\"")];
    let app = answering(move || long(LONG, "text/plain", &tagged));
    for headers in [&[TAKES][..], &[]] {
        let got = asked(&app, Method::GET, headers);
        let headed = asked(&app, Method::HEAD, headers);
        assert_eq!(headed.body(), b"");
        for name in [CONTENT_ENCODING, CONTENT_LENGTH, ETAG, VARY] {
            assert_eq!(
                headed.headers().get(&name),
                got.headers().get(&name),
                "{name}"
            );
        }
    }
}

#[test]
fn an_answer_shorter_than_the_least_is_left_as_it_is() {
    let short = || answering(|| long(LONG - 1, "text/plain", &[]));
    assert_eq!(packs(&short()), held(LEFT));
    let own = Compression::new().least(LONG - 1);
    assert_eq!(packs(&short().compression(own)), held(PACKED));
    let more = Compression::new().least(LONG + 1);
    let app = answering(|| long(LONG, "text/plain", &[]));
    assert_eq!(packs(&app.compression(more)), held(LEFT));
    assert_eq!(Compression::default(), Compression { least: 1024 });
}

#[test]
fn the_types_that_gain_by_it_are_packed_and_no_other() {
    let packed = |media: &'static str| packs(&answering(move || long(LONG, media, &[])));
    for media in [
        "text/html; charset=utf-8",
        "application/json",
        "application/problem+json",
        "application/xml",
        "image/svg+xml",
        "application/javascript",
        "application/wasm",
        "application/x-ndjson",
    ] {
        assert_eq!(packed(media), held(PACKED), "{media}");
    }
    for media in [
        "image/png",
        "font/woff2",
        "application/zip",
        "application/octet-stream",
        "text",
    ] {
        assert_eq!(packed(media), held(LEFT), "{media}");
    }
    let unsaid = answering(|| Response::new(vec![b'a'; LONG]));
    assert_eq!(packs(&unsaid), held(LEFT));
}

#[test]
fn an_answer_whose_bytes_are_said_to_be_its_own_is_left_as_it_is() {
    for (name, value) in [
        ("content-encoding", "br"),
        ("content-range", "bytes 0-1023/4096"),
        ("content-digest", "sha-256=:AA==:"),
        ("repr-digest", "sha-256=:AA==:"),
        ("content-md5", "AA=="),
        ("digest", "SHA-256=AA=="),
    ] {
        let app = answering(move || long(LONG, "text/plain", &[(name, value)]));
        let answer = asked(&app, Method::GET, &[TAKES]);
        assert_eq!(answer.body().len(), LONG, "{name}");
        assert_eq!(answer.headers()[name], value);
        assert!(!answer.headers().contains_key(VARY), "{name}");
    }
}

#[test]
fn a_packed_answer_has_a_weak_tag_and_offers_no_ranges() {
    let tagged = |tag: &'static str| {
        answering(move || {
            let headers = [("etag", tag), ("accept-ranges", "bytes")];
            long(LONG, "text/plain", &headers)
        })
    };
    let packed = asked(&tagged("\"v1\""), Method::GET, &[TAKES]);
    assert_eq!(packed.headers()[ETAG], "W/\"v1\"");
    assert!(!packed.headers().contains_key(ACCEPT_RANGES));
    let plain = asked(&tagged("\"v1\""), Method::GET, &[]);
    assert_eq!(plain.headers()[ETAG], "\"v1\"");
    assert_eq!(plain.headers()[ACCEPT_RANGES], "bytes");
    // One that is no tag cannot be made weak, and says nothing.
    let untagged = asked(&tagged("v1"), Method::GET, &[TAKES]);
    assert_eq!(said(&untagged), PACKED);
    assert!(!untagged.headers().contains_key(ETAG));
}

/// Lets in whoever says `x-staff`.
struct Staff;

impl Admission for Staff {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        if request.headers.contains_key("x-staff") {
            mark_admitted(request);
        }
        std::future::ready(())
    }
}

/// How an answer that says `kept` of its caching is packed for a client that
/// reads gzip and sends `header`.
fn kept_for(kept: Option<&'static str>, header: Option<(&str, &str)>) -> Option<String> {
    let app = answering(move || {
        let kept = kept.map(|kept| ("cache-control", kept));
        long(LONG, "text/plain", kept.as_slice())
    });
    let headers: Vec<_> = [TAKES].into_iter().chain(header).collect();
    let answer = asked(&app.admitting(Staff), Method::GET, &headers);
    said(&answer).0.map(str::to_owned)
}

#[test]
fn an_answer_to_someone_known_is_left_as_it_is_unless_anyone_may_have_it() {
    let gzip = Some("gzip".to_owned());
    assert_eq!(kept_for(None, None), gzip);
    assert_eq!(kept_for(Some("max-age=60"), None), gzip);
    for known in [
        ("cookie", "session=7"),
        ("authorization", "Bearer hunter2"),
        ("x-staff", "7"),
    ] {
        assert_eq!(kept_for(None, Some(known)), None, "{known:?}");
        assert_eq!(kept_for(Some("max-age=60"), Some(known)), None, "{known:?}");
        assert_eq!(
            kept_for(Some("public, max-age=60"), Some(known)),
            gzip,
            "{known:?}"
        );
    }
}

#[test]
fn an_answer_that_is_one_client_s_own_is_left_as_it_is() {
    for kept in ["private", "no-store", "public, max-age=1, max-age=2"] {
        assert_eq!(kept_for(Some(kept), None), None, "{kept}");
    }
    // One that sets a cookie is one client's whatever its handler wrote.
    for headers in [
        &[("set-cookie", "a=1")][..],
        &[("set-cookie", "a=1"), ("cache-control", "public")],
    ] {
        let headers = headers.to_vec();
        let app = answering(move || long(LONG, "text/plain", &headers));
        assert_eq!(packs(&app), held(LEFT));
    }
    // One with a nonce is kept by nobody, and is nobody else's.
    let page = |_: lunarlight_http::Nonce| {
        let public = [("cache-control", "public")];
        std::future::ready(long(LONG, "text/html", &public))
    };
    let app = App::new(()).random(lunarlight_testkit::FakeRandom::seeded(1));
    assert_eq!(packs(&app.get("/", page).unwrap()), held(LEFT));
}

#[test]
fn a_handler_says_otherwise_of_its_own_answer() {
    let cookie = ("set-cookie", "a=1");
    let open = answering(move || Packed::holding_no_secret(long(LONG, "text/plain", &[cookie])));
    let known = [TAKES, ("cookie", "session=7")];
    assert_eq!(said(&asked(&open, Method::GET, &known)), PACKED);
    let never = answering(|| Packed::never(long(LONG, "text/plain", &[])));
    assert_eq!(packs(&never), held(LEFT));
    // It says nothing of a refusal, and nothing of what gains by it.
    let short = answering(|| Packed::holding_no_secret("short"));
    assert_eq!(packs(&short), held(LEFT));
    let refused = answering(|| Packed::holding_no_secret(Refusal::NotFound));
    let answer = asked(&refused, Method::GET, &[TAKES]);
    assert_eq!(answer.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        [
            format!("{:?}", Packed::never("hunter2")),
            format!("{:?}", Packed::holding_no_secret("hunter2")),
        ],
        ["Packed { open: false, .. }", "Packed { open: true, .. }"]
    );
}

#[test]
fn an_application_or_a_host_that_packs_none_packs_none() {
    let app = || answering(|| long(LONG, "text/plain", &[]));
    assert_eq!(packs(&app().without(Stage::Compression)), held(LEFT));
    let started = |runs: Runs| {
        let started = lunarlight_testkit::answered(app().start(runs)).unwrap();
        packs(&started.unwrap())
    };
    assert_eq!(started(Runs::nothing().packs()), held(LEFT));
    assert_eq!(started(Runs::nothing()), held(PACKED));
    assert_eq!(started(Runs::everything()), held(PACKED));
}

#[test]
fn a_file_is_packed_whole_its_part_is_plain_and_its_304_says_the_tag_it_has() {
    use crate::{File, FileAsked};

    let file = |asked: FileAsked| async move {
        let file = File::new(vec![b'a'; LONG]).media("text/plain")?;
        let file = file.etag("\"v1\"")?.attachment("a.txt")?;
        Ok::<_, crate::FileError>(file.asked(asked))
    };
    let app = App::new(()).get("/", file).unwrap();
    let whole = asked(&app, Method::GET, &[TAKES]);
    assert_eq!(said(&whole), PACKED);
    assert_eq!(whole.headers()[ETAG], "W/\"v1\"");
    assert!(whole.headers().contains_key(CONTENT_DISPOSITION));

    let part = asked(&app, Method::GET, &[TAKES, ("range", "bytes=0-3")]);
    assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(part.headers()[ETAG], "\"v1\"");
    assert_eq!(part.body(), b"aaaa");

    let holds = ("if-none-match", "W/\"v1\"");
    let same = asked(&app, Method::GET, &[TAKES, holds]);
    assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(same.headers()[ETAG], "W/\"v1\"");
    assert_eq!(said(&same), PLAIN);
    assert_eq!(same.body(), b"");
    let plain = asked(&app, Method::GET, &[holds]);
    assert_eq!(plain.headers()[ETAG], "\"v1\"");
    assert_eq!(said(&plain), PLAIN);
}

#[cfg(feature = "caching")]
#[test]
fn a_kept_answer_s_304_is_told_of_as_its_200_is() {
    use lunarlight_http::{CacheControl, Conditions};

    use crate::Cached;

    let app = |said: fn(Response) -> Packed<Response>| {
        let handler = move |conditions: Conditions| {
            let kept = CacheControl::read("max-age=60").unwrap();
            let answer = said(long(LONG, "text/plain", &[]));
            std::future::ready(Cached::new(answer, kept).etag_of_body().asked(conditions))
        };
        App::new(()).get("/", handler).unwrap()
    };
    let open = app(Packed::holding_no_secret);
    let cookie = ("cookie", "session=7");
    let whole = asked(&open, Method::GET, &[TAKES, cookie]);
    let tag = whole.headers()[ETAG].to_str().unwrap().to_owned();
    assert!(tag.starts_with("W/\""), "{tag}");
    let holds = ("if-none-match", tag.as_str());
    let same = asked(&open, Method::GET, &[TAKES, cookie, holds]);
    assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(same.headers()[ETAG], tag);
    // One never packed has the strong tag either way.
    let never = asked(&app(Packed::never), Method::GET, &[TAKES, holds]);
    assert_eq!(never.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(never.headers()[ETAG], tag.trim_start_matches("W/"));
    assert_eq!(said(&never), LEFT);
}

#[test]
fn a_304_made_elsewhere_is_told_of_the_body_it_stands_for() {
    let same = |length: Option<usize>| {
        let handler = move || {
            let mut same = Response::new(Vec::new());
            *same.status_mut() = StatusCode::NOT_MODIFIED;
            let tag = HeaderValue::from_static("\"v1\"");
            same.headers_mut().insert(ETAG, tag);
            let same = same.answer();
            std::future::ready(match length {
                Some(length) => same.standing_for(length, "text/plain"),
                None => same,
            })
        };
        let app = App::new(()).get("/", handler).unwrap();
        asked(&app, Method::GET, &[TAKES])
    };
    let packed = same(Some(LONG));
    assert_eq!(packed.headers()[ETAG], "W/\"v1\"");
    assert_eq!(said(&packed), PLAIN);
    for plain in [None, Some(3)] {
        let plain = same(plain);
        assert_eq!(plain.headers()[ETAG], "\"v1\"");
        assert_eq!(said(&plain), LEFT);
    }
}

#[test]
fn an_answer_with_no_body_or_one_still_to_be_written_is_never_packed() {
    let written = |answer: crate::AnswerStream| {
        let pieces = answer.produced(1, |writer| std::future::ready(writer.end()));
        std::future::ready(pieces.media(HeaderValue::from_static("text/csv")))
    };
    let app = App::new(())
        .get("/", written)
        .unwrap()
        .compression(Compression::new().least(0));
    assert_eq!(said(&asked(&app, Method::GET, &[TAKES])), LEFT);
    let shortest = || long(1, "text/plain", &[]);
    let app = answering(shortest).compression(Compression::new().least(0));
    assert_eq!(said(&asked(&app, Method::GET, &[TAKES])), PACKED);
}

#[test]
fn a_file_written_as_it_is_sent_keeps_its_strong_tag_in_its_304_too() {
    use crate::{AnswerStream, File, FileAsked};

    let file = |answer: AnswerStream, asked: FileAsked| async move {
        let length = u64::try_from(LONG).unwrap();
        let file = File::written(answer, length, |_, mut writer| async move {
            writer.send(vec![b'a'; LONG]).await?;
            writer.end()
        });
        let file = file.media("text/plain")?.etag("\"v1\"")?;
        Ok::<_, crate::FileError>(file.asked(asked))
    };
    let app = App::new(()).get("/", file).unwrap();
    for (headers, status) in [
        (vec![TAKES], StatusCode::OK),
        (
            vec![TAKES, ("if-none-match", "\"v1\"")],
            StatusCode::NOT_MODIFIED,
        ),
    ] {
        let answer = asked(&app, Method::GET, &headers);
        assert_eq!(answer.status(), status);
        assert_eq!(answer.headers()[ETAG], "\"v1\"");
        assert_eq!(said(&answer), LEFT);
    }
}
