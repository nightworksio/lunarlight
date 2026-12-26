use std::time::Duration;

use http::Method;
use http::header::{
    ETAG, IF_MATCH, IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, LAST_MODIFIED, RANGE,
};

use super::asked::tests::asking;
use super::*;
use crate::answer::Outcome;
use crate::testing::response;

/// The ten digits, as a `GET` that asks for `range` of them is answered.
fn asked(range: &str) -> Response {
    response(File::new(b"0123456789".to_vec()).asked(asking(Method::GET, &[(RANGE, range)])))
}

/// The time `second` seconds after 1970 began.
fn at(second: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH
        .checked_add(Duration::from_secs(second))
        .unwrap()
}

/// The second the dated file of these tests was last changed at, and the
/// date that names it.
const SECOND: u64 = 784_111_777;
const DATE: &str = "Sun, 06 Nov 1994 08:49:37 GMT";

/// The last second an HTTP date is written of.
const LAST: u64 = 253_402_207_200;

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
    let part = response(named.asked(asking(Method::GET, &[(RANGE, "bytes=1-2")])));
    assert_eq!(part.headers()[CONTENT_TYPE], "text/plain");
    assert!(part.headers().contains_key(CONTENT_DISPOSITION));
    assert_eq!(part.body(), b"12");
}

#[test]
fn a_range_past_the_end_is_a_416_that_says_how_long_the_file_is() {
    for range in ["bytes=10-", "bytes=10-12", "bytes=99-"] {
        let file = File::new("0123456789").attachment("d.txt").unwrap();
        let file = file.etag("\"v1\"").unwrap().modified(at(SECOND)).unwrap();
        let response = response(file.asked(asking(Method::GET, &[(RANGE, range)])));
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
    let whole = |asked: FileAsked| {
        let response = response(File::new("0123456789").asked(asked));
        let ranged = response.headers().contains_key(CONTENT_RANGE);
        (response.status().as_u16(), response.body().len(), ranged)
    };
    let one = (RANGE, "bytes=2-4");
    assert_eq!(
        whole(asking(Method::GET, std::slice::from_ref(&one))),
        (206, 3, true)
    );
    for unasked in [
        FileAsked::default(),
        asking(Method::GET, &[]),
        asking(Method::GET, &[(RANGE, "bytes=0-1, 3-4")]),
        asking(Method::GET, &[(RANGE, "bytes=x")]),
        asking(Method::GET, &[(RANGE, "lines=2-4")]),
        asking(Method::GET, &[one.clone(), one.clone()]),
        asking(Method::GET, &[one.clone(), (IF_RANGE, "\"v1\"")]),
        asking(Method::HEAD, std::slice::from_ref(&one)),
        asking(Method::POST, &[one]),
    ] {
        assert_eq!(whole(unasked.clone()), (200, 10, false), "{unasked:?}");
    }
}

#[test]
fn a_file_says_the_version_it_is_by_its_tag_and_when_it_was_last_changed() {
    let file = || File::new("0123456789");
    for tag in ["\"v1\"", "W/\"v1\"", "\"\""] {
        let tagged = response(file().etag(tag).unwrap());
        assert_eq!(tagged.headers()[ETAG], tag);
        assert!(!tagged.headers().contains_key(LAST_MODIFIED));
        assert_eq!(headers(&tagged).len(), 5);
    }
    let dated = response(file().modified(at(SECOND)).unwrap());
    assert_eq!(dated.headers()[LAST_MODIFIED], DATE);
    assert!(!dated.headers().contains_key(ETAG));
    assert_eq!(headers(&dated).len(), 5);
    // A part of it is of that version too.
    let both = file().etag("\"v1\"").unwrap().modified(at(SECOND)).unwrap();
    let part = response(both.asked(asking(Method::GET, &[(RANGE, "bytes=2-4")])));
    assert_eq!(
        headers(&part),
        [
            ("accept-ranges", "bytes"),
            ("content-length", "3"),
            ("content-range", "bytes 2-4/10"),
            ("content-type", "application/octet-stream"),
            ("etag", "\"v1\""),
            ("last-modified", DATE),
            ("x-content-type-options", "nosniff"),
        ]
    );
}

#[test]
fn a_tag_that_is_none_and_a_time_no_date_writes_are_refused() {
    for none in ["", "v1", "\"v1", "w/\"v1\"", "\"a b\"", "\"a\", \"b\"", "*"] {
        let refused = File::new("a").etag(none).err();
        assert_eq!(refused, Some(FileError::Tag), "{none:?}");
    }
    let second = |second| {
        let file = File::new("a").modified(at(second)).unwrap();
        response(file).headers()[LAST_MODIFIED]
            .to_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(second(0), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(second(LAST), "Thu, 30 Dec 9999 22:00:00 GMT");
    // A part of a second is left out.
    let within = at(SECOND).checked_add(Duration::from_millis(999)).unwrap();
    let file = File::new("a").modified(within).unwrap();
    assert_eq!(response(file).headers()[LAST_MODIFIED], DATE);
    let before = SystemTime::UNIX_EPOCH
        .checked_sub(Duration::from_nanos(1))
        .unwrap();
    let after = at(LAST.saturating_add(1));
    for none in [before, after] {
        let refused = File::new("a").modified(none).err();
        assert_eq!(refused, Some(FileError::Modified), "{none:?}");
    }
}

#[test]
fn a_client_that_holds_the_version_is_answered_a_304_that_names_it() {
    let file = || File::new("0123456789").attachment("d.txt").unwrap();
    let answered = |file: File, headers: &[(HeaderName, &str)]| {
        let response = response(file.asked(asking(Method::GET, headers)));
        assert_eq!(response.body(), b"");
        let said = self::headers(&response);
        let said: Vec<_> = said
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        (response.status().as_u16(), said.join("; "))
    };
    let tagged = || file().etag("\"v1\"").unwrap();
    let dated = || file().modified(at(SECOND)).unwrap();
    let held = [(IF_NONE_MATCH, "W/\"v1\"")];
    assert_eq!(answered(tagged(), &held), (304, "etag: \"v1\"".to_owned()));
    // The time is for a version that has no tag to be told by.
    let both = tagged().modified(at(SECOND)).unwrap();
    assert_eq!(answered(both, &held), (304, "etag: \"v1\"".to_owned()));
    let since = [(IF_MODIFIED_SINCE, DATE)];
    assert_eq!(
        answered(dated(), &since),
        (304, format!("last-modified: {DATE}"))
    );
    assert_eq!(
        answered(file(), &[(IF_NONE_MATCH, "*")]),
        (304, String::new())
    );
    let headed = response(tagged().asked(asking(Method::HEAD, &held)));
    assert_eq!(headed.status(), StatusCode::NOT_MODIFIED);
}

#[test]
fn a_file_says_how_long_it_is_kept_and_its_304_says_it_again() {
    let kept = || {
        let file = File::new("0123456789").etag("\"v1\"").unwrap();
        file.kept(CacheControl::read("private, max-age=60").unwrap())
    };
    let answered = |headers: &[(HeaderName, &str)]| {
        let response = response(kept().asked(asking(Method::GET, headers)));
        let said = response.headers().get(CACHE_CONTROL);
        let said = said.map(|value| value.to_str().unwrap().to_owned());
        (response.status().as_u16(), said)
    };
    let said = Some("private, max-age=60".to_owned());
    assert_eq!(answered(&[]), (200, said.clone()));
    let held = [(IF_NONE_MATCH, "\"v1\"")];
    assert_eq!(answered(&held), (304, said.clone()));
    assert_eq!(answered(&[(RANGE, "bytes=0-1")]), (206, said));
    assert_eq!(answered(&[(IF_MATCH, "\"v2\"")]), (412, None));
}

#[test]
fn a_request_for_another_version_is_answered_a_412_with_nothing_of_the_file() {
    let file = File::new("0123456789").etag("\"v1\"").unwrap();
    let other = asking(Method::GET, &[(IF_MATCH, "\"v2\""), (RANGE, "bytes=0-1")]);
    let response = response(file.asked(other));
    assert_eq!(response.status(), StatusCode::PRECONDITION_FAILED);
    assert_eq!(response.body(), b"");
    assert!(response.headers().is_empty(), "{:?}", response.headers());
}

#[test]
fn a_range_is_of_the_version_an_if_range_names() {
    let ranged = |file: File, named: &str| {
        let asked = asking(Method::GET, &[(RANGE, "bytes=2-4"), (IF_RANGE, named)]);
        let response = response(file.asked(asked));
        (response.status().as_u16(), response.body().len())
    };
    let file = || File::new("0123456789");
    let tagged = |tag| file().etag(tag).unwrap();
    assert_eq!(ranged(tagged("\"v1\""), "\"v1\""), (206, 3));
    assert_eq!(ranged(tagged("\"v1\""), "\"v2\""), (200, 10));
    assert_eq!(ranged(tagged("W/\"v1\""), "W/\"v1\""), (200, 10));
    assert_eq!(ranged(file().modified(at(SECOND)).unwrap(), DATE), (206, 3));
    let later = file().modified(at(SECOND.saturating_add(1))).unwrap();
    assert_eq!(ranged(later, DATE), (200, 10));
    assert_eq!(ranged(file(), "\"v1\""), (200, 10));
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
        (
            FileError::Tag,
            "tag",
            "a file's entity tag is not written as one",
        ),
        (
            FileError::Modified,
            "modified",
            "a file was last changed at a time no HTTP date writes",
        ),
        (
            FileError::TooLarge,
            "too_large",
            "a file is longer than the application lets an answer be",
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
                "Report it to whoever runs the application: a file is answered with a type, a name, a tag or a time that is none, or is longer than its answers may be.",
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
