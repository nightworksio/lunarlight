use http::header::{
    AUTHORIZATION, HeaderName, IF_MATCH, IF_NONE_MATCH, IF_RANGE, IF_UNMODIFIED_SINCE,
};
use lunarlight_http::{EntityTag, PathTemplate, ShownHeaders};

use super::*;
use crate::extract::Body;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;

/// What a handler takes of a request made with `method` and `headers`.
pub(in crate::file) fn asking(method: Method, headers: &[(HeaderName, &str)]) -> FileAsked {
    let mut request = http::Request::builder().method(method).uri("/file");
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let template = Arc::new(PathTemplate::new("/file").unwrap());
    let logger = Logger::new(Arc::new(Logs::new()), None, None);
    let incoming = Incoming::new(
        parts,
        Body::default(),
        Some(template),
        Vec::new(),
        logger,
        Limits::new(),
        Arc::new(ShownHeaders::STANDARD),
    );
    FileAsked::extract(&incoming, &Arc::new(())).unwrap()
}

/// What a file of ten bytes tagged `"v1"` answers a request made with
/// `method` and `headers`, each with a range of its bytes 2 to 4: `"part"`
/// where the range is answered, `"whole"`, `"304"` or `"412"`.
fn weighed(method: Method, headers: &[(HeaderName, &str)]) -> &'static str {
    let mut all = vec![(RANGE, "bytes=2-4")];
    all.extend_from_slice(headers);
    let held = Revision::new().tagged(EntityTag::read("\"v1\"").unwrap());
    match asking(method, &all).weigh(&held, 10) {
        Verdict::Sent(range::Answer::Part(_)) => "part",
        Verdict::Sent(range::Answer::Whole) => "whole",
        Verdict::Sent(range::Answer::Unsatisfiable(_)) => "416",
        Verdict::NotModified => "304",
        Verdict::Failed => "412",
    }
}

#[test]
fn it_holds_what_a_get_or_a_head_asks_of_a_file_and_nothing_else() {
    let every = [
        (RANGE, "bytes=0-1"),
        (IF_MATCH, "\"a\""),
        (AUTHORIZATION, "Bearer hunter2"),
    ];
    for reads in [Method::GET, Method::HEAD] {
        let asked = asking(reads, &every);
        assert!(!format!("{asked:?}").contains("hunter2"));
        assert_eq!(asked.held.unwrap().range.iter().count(), 1);
    }
    for other in [Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS] {
        assert!(asking(other, &every).held.is_none());
    }
    assert!(FileAsked::default().held.is_none());
}

#[test]
fn a_get_is_answered_its_range_and_a_head_or_another_method_the_whole() {
    assert_eq!(weighed(Method::GET, &[]), "part");
    assert_eq!(weighed(Method::HEAD, &[]), "whole");
    assert_eq!(weighed(Method::POST, &[]), "whole");
    let none = FileAsked::default().weigh(&Revision::new(), 10);
    assert_eq!(none, Verdict::Sent(range::Answer::Whole));
    let past = asking(Method::GET, &[(RANGE, "bytes=2-4")]).weigh(&Revision::new(), 2);
    assert!(matches!(
        past,
        Verdict::Sent(range::Answer::Unsatisfiable(_))
    ));
}

#[test]
fn the_conditions_are_weighed_before_the_range() {
    for reads in [Method::GET, Method::HEAD] {
        let held = weighed(reads.clone(), &[(IF_NONE_MATCH, "W/\"v1\"")]);
        assert_eq!(held, "304");
        assert_eq!(weighed(reads, &[(IF_MATCH, "\"v2\"")]), "412");
    }
    let undated = [(IF_UNMODIFIED_SINCE, "Sun, 06 Nov 1994 08:49:37 GMT")];
    assert_eq!(weighed(Method::GET, &undated), "part");
    let conditions = [(IF_MATCH, "\"v2\""), (IF_NONE_MATCH, "\"v1\"")];
    assert_eq!(weighed(Method::POST, &conditions), "whole");
}

#[test]
fn a_range_is_answered_of_the_version_an_if_range_names() {
    assert_eq!(weighed(Method::GET, &[(IF_RANGE, "\"v1\"")]), "part");
    assert_eq!(weighed(Method::GET, &[(IF_RANGE, "\"v2\"")]), "whole");
}
