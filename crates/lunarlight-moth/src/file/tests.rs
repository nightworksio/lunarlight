use lunarlight_http::PathTemplate;

use super::*;
use crate::answer::Outcome;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;
use crate::testing::response;

/// What a handler takes as the range of a request made with `method` and
/// `headers`.
fn ranged(method: Method, headers: &[(HeaderName, &str)]) -> Ranged {
    let mut request = http::Request::builder().method(method).uri("/file");
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let template = Arc::new(PathTemplate::new("/file").unwrap());
    let logger = Logger::new(Arc::new(Logs::new()), None);
    let incoming = Incoming::new(
        parts,
        Vec::new(),
        template,
        Vec::new(),
        logger,
        Limits::new(),
    );
    Ranged::extract(&incoming, &Arc::new(())).unwrap()
}

/// The ten digits, as a `GET` that asks for `range` of them is answered.
fn asked(range: &str) -> Response {
    response(File::new(b"0123456789".to_vec()).ranged(ranged(Method::GET, &[(RANGE, range)])))
}

/// Each header of `response`, by its name, in the order of the names.
fn headers(response: &Response) -> Vec<(&str, &str)> {
    let mut said: Vec<_> = response
        .headers()
        .iter()
        .map(|(name, value)| (name.as_str(), value.to_str().unwrap()))
        .collect();
    said.sort_unstable();
    said
}

#[test]
fn a_file_answers_its_bytes_with_their_length_and_no_guessing_of_their_type() {
    let response = response(File::new(b"abc".to_vec()));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"abc");
    assert_eq!(
        headers(&response),
        [
            ("accept-ranges", "bytes"),
            ("content-length", "3"),
            ("content-type", "application/octet-stream"),
            ("x-content-type-options", "nosniff"),
        ]
    );
    let empty = response_of_none();
    assert_eq!((empty.status().as_u16(), empty.body().len()), (200, 0));
    assert_eq!(empty.headers()[CONTENT_LENGTH], "0");
}

/// A file of no bytes, as it is answered.
fn response_of_none() -> Response {
    response(File::new(Vec::new()))
}

#[test]
fn a_file_is_said_to_be_the_media_type_it_is_given() {
    let csv = File::new("a,b").media("text/csv; charset=utf-8").unwrap();
    assert_eq!(
        response(csv).headers()[CONTENT_TYPE],
        "text/csv; charset=utf-8"
    );
    for none in ["", "text", "text/", "a/b; c", "text/html\r\nX: y"] {
        assert_eq!(
            File::new("a").media(none).err(),
            Some(FileError::Media),
            "{none:?}"
        );
    }
}

#[test]
fn a_file_is_named_in_utf8_and_in_ascii_for_a_client_that_reads_no_other() {
    let named = |name: &str| {
        let response = response(File::new("a").attachment(name).unwrap());
        response.headers()[CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        named("report.pdf"),
        "attachment; filename=\"report.pdf\"; filename*=UTF-8''report.pdf"
    );
    assert_eq!(
        named("a \"b\" 50%~!.txt"),
        "attachment; filename=\"a _b_ 50_~!.txt\"; filename*=UTF-8''a%20%22b%22%2050%25~%21.txt"
    );
    assert_eq!(
        named("r\u{e9}sum\u{e9} \u{1f4c4}.txt"),
        "attachment; filename=\"r_sum_ _.txt\"; filename*=UTF-8''r%C3%A9sum%C3%A9%20%F0%9F%93%84.txt"
    );
    let shown = response(File::new("a").inline("a.png").unwrap());
    assert_eq!(
        shown.headers()[CONTENT_DISPOSITION],
        "inline; filename=\"a.png\"; filename*=UTF-8''a.png"
    );
    assert_eq!(headers(&shown).len(), 5);
    for none in ["", ".", "..", "a/b", "a\\b", "a\nb", "a\0", "a\u{7f}"] {
        assert_eq!(
            File::new("a").attachment(none).err(),
            Some(FileError::Name),
            "{none:?}"
        );
        assert_eq!(
            File::new("a").inline(none).err(),
            Some(FileError::Name),
            "{none:?}"
        );
    }
}

#[test]
fn one_range_of_a_file_is_answered_as_a_part_of_it() {
    for (range, part, said) in [
        ("bytes=2-4", "234", "bytes 2-4/10"),
        ("bytes=0-0", "0", "bytes 0-0/10"),
        ("bytes=5-", "56789", "bytes 5-9/10"),
        ("bytes=-3", "789", "bytes 7-9/10"),
        ("bytes=9-99", "9", "bytes 9-9/10"),
        ("bytes=0-9", "0123456789", "bytes 0-9/10"),
    ] {
        let response = asked(range);
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT, "{range}");
        assert_eq!(response.body(), part.as_bytes(), "{range}");
        assert_eq!(
            headers(&response),
            [
                ("accept-ranges", "bytes"),
                ("content-length", part.len().to_string().as_str()),
                ("content-range", said),
                ("content-type", "application/octet-stream"),
                ("x-content-type-options", "nosniff"),
            ],
            "{range}"
        );
    }
    let file = File::new("0123456789").media("text/plain").unwrap();
    let named = file.attachment("d.txt").unwrap();
    let part = response(named.ranged(ranged(Method::GET, &[(RANGE, "bytes=1-2")])));
    assert_eq!(part.headers()[CONTENT_TYPE], "text/plain");
    assert!(part.headers().contains_key(CONTENT_DISPOSITION));
    assert_eq!(part.body(), b"12");
}

#[test]
fn a_range_past_the_end_is_a_416_that_says_how_long_the_file_is() {
    for range in ["bytes=10-", "bytes=10-12", "bytes=99-"] {
        let file = File::new("0123456789").attachment("d.txt").unwrap();
        let response = response(file.ranged(ranged(Method::GET, &[(RANGE, range)])));
        assert_eq!(
            response.status(),
            StatusCode::RANGE_NOT_SATISFIABLE,
            "{range}"
        );
        assert_eq!(response.body(), b"");
        assert_eq!(
            headers(&response),
            [
                ("accept-ranges", "bytes"),
                ("content-length", "0"),
                ("content-range", "bytes */10"),
            ],
            "{range}"
        );
    }
}

#[test]
fn the_whole_file_answers_a_request_that_asks_for_no_one_range_of_it() {
    let whole = |ranged: Ranged| {
        let response = response(File::new("0123456789").ranged(ranged));
        let ranged = response.headers().contains_key(CONTENT_RANGE);
        (response.status().as_u16(), response.body().len(), ranged)
    };
    let one = (RANGE, "bytes=2-4");
    assert_eq!(whole(ranged(Method::GET, &[one.clone()])), (206, 3, true));
    for unasked in [
        Ranged::default(),
        ranged(Method::GET, &[]),
        ranged(Method::GET, &[(RANGE, "bytes=0-1, 3-4")]),
        ranged(Method::GET, &[(RANGE, "bytes=x")]),
        ranged(Method::GET, &[(RANGE, "lines=2-4")]),
        ranged(Method::GET, &[one.clone(), one.clone()]),
        ranged(Method::GET, &[one.clone(), (IF_RANGE, "\"v1\"")]),
        ranged(Method::HEAD, &[one.clone()]),
        ranged(Method::POST, &[one.clone()]),
    ] {
        assert_eq!(whole(unasked.clone()), (200, 10, false), "{unasked:?}");
    }
    // It holds the request's `Range` alone, and none of its other headers.
    let held = ranged(
        Method::GET,
        &[one, (http::header::AUTHORIZATION, "Bearer hunter2")],
    );
    let names: Vec<_> = held
        .0
        .iter()
        .flatten()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["range"]);
    assert!(ranged(Method::POST, &[]).0.is_none());
}

#[test]
fn each_refusal_of_a_file_has_its_kind_and_its_sentence_and_answers_a_500() {
    for (refused, kind, sentence) in [
        (
            FileError::Media,
            "media",
            "what a file is said to be is no media type",
        ),
        (
            FileError::Name,
            "name",
            "a file's name is not one segment of a path",
        ),
    ] {
        assert_eq!(refused.kind(), kind);
        assert_eq!(refused.to_string(), sentence);
        let Outcome::Refused(refusal) = refused.answer().0 else {
            panic!("a file not made is a refusal");
        };
        assert_eq!(refusal, Refusal::from(refused));
        assert_eq!((refusal.kind(), refusal.status().as_u16()), ("file", 500));
        assert_eq!(refusal.to_string(), sentence);
        let Refusal::Feature { refused: feature } = refusal else {
            panic!("a file's refusal is a feature's");
        };
        assert_eq!(feature.cause(), Some(kind));
        assert_eq!(feature.refused::<FileError>(), Some(&refused));
        assert_eq!(
            feature.explanation(),
            [
                "The application could not answer with a file.",
                "The request was not acted on: the fault is the application's.",
                "Report it to whoever runs the application: a file is answered with a type or a name that is none.",
            ]
        );
    }
}

#[test]
fn a_file_shows_its_length_and_its_type_alone() {
    let file = File::new("hunter2").attachment("secret-plan.txt").unwrap();
    assert_eq!(
        format!("{file:?}"),
        "File { bytes: 7, media: \"application/octet-stream\", .. }"
    );
}
