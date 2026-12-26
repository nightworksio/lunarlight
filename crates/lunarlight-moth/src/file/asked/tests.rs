use http::header::AUTHORIZATION;
use lunarlight_http::PathTemplate;

use super::*;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;

/// The second the file of these tests was last changed at, the date that
/// names it, and the dates a second before and after.
const SECOND: u64 = 784_111_777;
const AT: &str = "Sun, 06 Nov 1994 08:49:37 GMT";
const BEFORE: &str = "Sun, 06 Nov 1994 08:49:36 GMT";
const AFTER: &str = "Sun, 06 Nov 1994 08:49:38 GMT";

/// What a handler takes of a request made with `method` and `headers`.
pub(in crate::file) fn asking(method: Method, headers: &[(HeaderName, &str)]) -> FileAsked {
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
        Some(template),
        Vec::new(),
        logger,
        Limits::new(),
    );
    FileAsked::extract(&incoming, &Arc::new(())).unwrap()
}

/// What a file of ten bytes, tagged `tag` where it is tagged and last
/// changed at `modified`, answers a request made with `method` and
/// `headers`, each with a range of its bytes 2 to 4: `"part"` where the
/// range is answered, `"whole"`, `"304"` or `"412"`.
fn weighed(
    method: Method,
    headers: &[(HeaderName, &str)],
    tag: Option<&str>,
    modified: Option<u64>,
) -> &'static str {
    let mut all = vec![(RANGE, "bytes=2-4")];
    all.extend_from_slice(headers);
    let tag = tag.map(|tag| Tag::read(tag).unwrap());
    match asking(method, &all).weigh(tag.as_ref(), modified, 10) {
        Verdict::Sent(range::Answer::Part(_)) => "part",
        Verdict::Sent(range::Answer::Whole) => "whole",
        Verdict::Sent(range::Answer::Unsatisfiable(_)) => "416",
        Verdict::NotModified => "304",
        Verdict::Failed => "412",
    }
}

/// The same of a `GET` for a file tagged `"v1"`, last changed at
/// [`SECOND`].
fn got(headers: &[(HeaderName, &str)]) -> &'static str {
    weighed(Method::GET, headers, Some("\"v1\""), Some(SECOND))
}

#[test]
fn it_holds_what_a_get_or_a_head_asks_of_a_file_and_nothing_else() {
    let every = [
        (RANGE, "bytes=0-1"),
        (IF_RANGE, "\"a\""),
        (IF_MATCH, "\"a\""),
        (IF_NONE_MATCH, "\"b\""),
        (IF_MODIFIED_SINCE, AT),
        (IF_UNMODIFIED_SINCE, AT),
        (AUTHORIZATION, "Bearer hunter2"),
        (http::header::COOKIE, "session=hunter2"),
    ];
    let names = |asked: &FileAsked| {
        let (get, headers) = asked.held.as_ref().unwrap();
        let mut names: Vec<_> = headers.iter().map(|(name, _)| name.to_owned()).collect();
        names.sort_unstable();
        (*get, names)
    };
    let held = [
        "if-match",
        "if-modified-since",
        "if-none-match",
        "if-range",
        "if-unmodified-since",
        "range",
    ]
    .map(str::to_owned);
    assert_eq!(names(&asking(Method::GET, &every)), (true, held.to_vec()));
    assert_eq!(names(&asking(Method::HEAD, &every)), (false, held.to_vec()));
    assert_eq!(names(&asking(Method::GET, &[])), (true, Vec::new()));
    for other in [Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS] {
        assert!(asking(other, &every).held.is_none());
    }
    assert!(FileAsked::default().held.is_none());
    assert!(!format!("{:?}", asking(Method::GET, &every)).contains("hunter2"));
}

#[test]
fn a_request_with_no_condition_is_sent_the_file_and_a_get_its_range() {
    assert_eq!(got(&[]), "part");
    assert_eq!(weighed(Method::GET, &[], None, None), "part");
    assert_eq!(
        weighed(Method::HEAD, &[], Some("\"v1\""), Some(SECOND)),
        "whole"
    );
    let none = FileAsked::default().weigh(None, Some(SECOND), 10);
    assert_eq!(none, Verdict::Sent(range::Answer::Whole));
    let past = asking(Method::GET, &[(RANGE, "bytes=10-")]).weigh(None, None, 10);
    assert!(matches!(
        past,
        Verdict::Sent(range::Answer::Unsatisfiable(_))
    ));
    let short = asking(Method::GET, &[(RANGE, "bytes=2-4")]).weigh(None, None, 2);
    assert!(matches!(
        short,
        Verdict::Sent(range::Answer::Unsatisfiable(_))
    ));
}

#[test]
fn a_request_of_another_method_is_weighed_by_no_condition() {
    let conditions = [(IF_MATCH, "\"v2\""), (IF_NONE_MATCH, "\"v1\"")];
    let asked = weighed(Method::POST, &conditions, Some("\"v1\""), Some(SECOND));
    assert_eq!(asked, "whole");
}

#[test]
fn an_if_match_holds_for_a_strong_tag_that_is_the_files() {
    for (named, answer) in [
        ("\"v1\"", "part"),
        ("\"v2\", \"v1\"", "part"),
        ("*", "part"),
        ("\"v2\"", "412"),
        ("W/\"v1\"", "412"),
        ("\"v2\", W/\"v1\"", "412"),
        // One that cannot be read holds.
        ("v1", "part"),
        ("\"v2\",", "part"),
    ] {
        assert_eq!(got(&[(IF_MATCH, named)]), answer, "{named}");
    }
    // Several lines of it are one list.
    assert_eq!(got(&[(IF_MATCH, "\"v2\""), (IF_MATCH, "\"v1\"")]), "part");
    assert_eq!(got(&[(IF_MATCH, "\"v2\""), (IF_MATCH, "\"v3\"")]), "412");
    // A weak tag of the file's is the tag of no bytes, and a file with no
    // tag has none to name, but is a version all the same.
    let of = |tag, named| weighed(Method::GET, &[(IF_MATCH, named)], tag, None);
    assert_eq!(of(Some("W/\"v1\""), "\"v1\""), "412");
    assert_eq!(of(Some("W/\"v1\""), "W/\"v1\""), "412");
    assert_eq!(of(None, "\"v1\""), "412");
    assert_eq!(of(None, "*"), "part");
    assert_eq!(
        weighed(Method::HEAD, &[(IF_MATCH, "\"v2\"")], None, None),
        "412"
    );
}

#[test]
fn an_if_unmodified_since_holds_for_a_file_not_changed_after_it() {
    for (since, answer) in [
        (AT, "part"),
        (AFTER, "part"),
        (BEFORE, "412"),
        ("yesterday", "part"),
        ("", "part"),
    ] {
        assert_eq!(got(&[(IF_UNMODIFIED_SINCE, since)]), answer, "{since}");
    }
    let twice = [(IF_UNMODIFIED_SINCE, BEFORE), (IF_UNMODIFIED_SINCE, BEFORE)];
    assert_eq!(got(&twice), "part");
    let undated = weighed(Method::GET, &[(IF_UNMODIFIED_SINCE, BEFORE)], None, None);
    assert_eq!(undated, "part");
}

#[test]
fn an_if_unmodified_since_is_not_weighed_beside_an_if_match() {
    let since = (IF_UNMODIFIED_SINCE, BEFORE);
    assert_eq!(got(std::slice::from_ref(&since)), "412");
    assert_eq!(got(&[(IF_MATCH, "\"v1\""), since.clone()]), "part");
    assert_eq!(got(&[(IF_MATCH, "*"), since.clone()]), "part");
    assert_eq!(got(&[(IF_MATCH, "unread"), since]), "part");
    assert_eq!(
        got(&[(IF_MATCH, "\"v2\""), (IF_UNMODIFIED_SINCE, AFTER)]),
        "412"
    );
}

#[test]
fn an_if_none_match_is_a_304_for_a_tag_that_is_the_files_weak_or_not() {
    for (named, answer) in [
        ("\"v1\"", "304"),
        ("W/\"v1\"", "304"),
        ("\"v2\", W/\"v1\"", "304"),
        ("*", "304"),
        ("\"v2\"", "part"),
        ("W/\"v2\", \"v3\"", "part"),
        // One that cannot be read holds.
        ("v1", "part"),
        ("\"v1\",", "part"),
    ] {
        assert_eq!(got(&[(IF_NONE_MATCH, named)]), answer, "{named}");
    }
    assert_eq!(
        got(&[(IF_NONE_MATCH, "\"v2\""), (IF_NONE_MATCH, "\"v1\"")]),
        "304"
    );
    let of = |tag, named| weighed(Method::GET, &[(IF_NONE_MATCH, named)], tag, None);
    assert_eq!(of(Some("W/\"v1\""), "\"v1\""), "304");
    assert_eq!(of(Some("W/\"v1\""), "W/\"v1\""), "304");
    assert_eq!(of(None, "\"v1\""), "part");
    assert_eq!(of(None, "*"), "304");
    let head = weighed(
        Method::HEAD,
        &[(IF_NONE_MATCH, "\"v1\"")],
        Some("\"v1\""),
        None,
    );
    assert_eq!(head, "304");
}

#[test]
fn an_if_modified_since_is_a_304_for_a_file_not_changed_after_it() {
    for (since, answer) in [
        (AT, "304"),
        (AFTER, "304"),
        (BEFORE, "part"),
        ("yesterday", "part"),
        ("", "part"),
    ] {
        assert_eq!(got(&[(IF_MODIFIED_SINCE, since)]), answer, "{since}");
    }
    assert_eq!(
        got(&[(IF_MODIFIED_SINCE, AT), (IF_MODIFIED_SINCE, AT)]),
        "part"
    );
    let undated = |tag| weighed(Method::GET, &[(IF_MODIFIED_SINCE, AFTER)], tag, None);
    assert_eq!(undated(None), "part");
    assert_eq!(undated(Some("\"v1\"")), "part");
    let head = weighed(Method::HEAD, &[(IF_MODIFIED_SINCE, AT)], None, Some(SECOND));
    assert_eq!(head, "304");
}

#[test]
fn an_if_modified_since_is_not_weighed_beside_an_if_none_match() {
    let since = (IF_MODIFIED_SINCE, AT);
    assert_eq!(got(std::slice::from_ref(&since)), "304");
    assert_eq!(got(&[(IF_NONE_MATCH, "\"v2\""), since.clone()]), "part");
    assert_eq!(got(&[(IF_NONE_MATCH, "unread"), since]), "part");
    assert_eq!(
        got(&[(IF_NONE_MATCH, "\"v1\""), (IF_MODIFIED_SINCE, BEFORE)]),
        "304"
    );
}

#[test]
fn a_request_for_another_version_is_a_412_before_it_is_a_304() {
    assert_eq!(
        got(&[(IF_MATCH, "\"v2\""), (IF_NONE_MATCH, "\"v1\"")]),
        "412"
    );
    assert_eq!(
        got(&[(IF_UNMODIFIED_SINCE, BEFORE), (IF_MODIFIED_SINCE, AT)]),
        "412"
    );
    assert_eq!(
        got(&[(IF_MATCH, "\"v1\""), (IF_NONE_MATCH, "\"v1\"")]),
        "304"
    );
    assert_eq!(
        got(&[(IF_NONE_MATCH, "\"v1\""), (IF_RANGE, "\"v1\"")]),
        "304"
    );
}

#[test]
fn an_if_range_holds_for_the_files_strong_tag_or_the_very_second_it_changed_at() {
    for (named, answer) in [
        ("\"v1\"", "part"),
        ("\"v2\"", "whole"),
        ("W/\"v1\"", "whole"),
        (AT, "part"),
        (BEFORE, "whole"),
        (AFTER, "whole"),
        ("yesterday", "whole"),
        ("", "whole"),
        ("\"v1\", \"v1\"", "whole"),
        ("*", "whole"),
    ] {
        assert_eq!(got(&[(IF_RANGE, named)]), answer, "{named:?}");
    }
    assert_eq!(got(&[(IF_RANGE, "\"v1\""), (IF_RANGE, "\"v1\"")]), "whole");
    assert_eq!(got(&[(IF_RANGE, AT), (IF_RANGE, AT)]), "whole");
    let of = |tag, modified, named| weighed(Method::GET, &[(IF_RANGE, named)], tag, modified);
    // A weak tag names no bytes, and a file with no tag or no time has
    // none to be named by: a date that cannot be read is no time either.
    assert_eq!(of(Some("W/\"v1\""), None, "\"v1\""), "whole");
    assert_eq!(of(Some("W/\"v1\""), None, "W/\"v1\""), "whole");
    assert_eq!(of(None, Some(SECOND), "\"v1\""), "whole");
    assert_eq!(of(None, Some(SECOND), AT), "part");
    assert_eq!(of(Some("\"v1\""), None, AT), "whole");
    assert_eq!(of(None, None, "yesterday"), "whole");
    assert_eq!(of(Some("\"v1\""), None, "\"v1\""), "part");
    let head = weighed(Method::HEAD, &[(IF_RANGE, "\"v1\"")], Some("\"v1\""), None);
    assert_eq!(head, "whole");
}

#[test]
fn a_date_before_1970_names_no_second() {
    assert_eq!(second("Wed, 31 Dec 1969 23:59:59 GMT"), None);
    assert_eq!(second("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
    assert_eq!(second(AT), Some(SECOND));
    assert_eq!(second("\"v1\""), None);
}
