use lunarlight_http::Headers;

use super::*;
use crate::s3::tests::bucket;

const TAG: &str = "\"v1\"";

/// S3's answer of `status` with `headers` and `body`.
fn answer(status: u16, headers: &[(&'static str, &str)], body: &str) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), body)
}

/// The bytes from `first` to `last`.
fn part(first: u64, last: u64) -> Part {
    Part::new(first, last).unwrap()
}

#[test]
fn a_piece_is_asked_for_of_one_version() {
    let request = bucket().get_piece("a/b c", TAG, part(4, 9_999)).unwrap();
    let url = "https://s3.eu-west-1.amazonaws.com/notes/a/b%20c";
    assert_eq!(request.url.expose().as_str(), url);
    let header = |name| request.headers.get(name).unwrap().expose().to_string();
    assert_eq!(header("Range"), "bytes=4-9999");
    assert_eq!(header("If-Match"), TAG);
    assert_eq!(request.most, Some(9_996));
    let short = bucket().get_piece("a", TAG, part(0, 0)).unwrap();
    assert_eq!(short.most, Some(MOST_REFUSAL_BYTES));
    let refused = bucket().get_piece("", TAG, part(0, 0)).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Key);
}

#[test]
fn an_object_is_told_by_its_length_its_tag_and_its_time() {
    let put = ("Last-Modified", "Mon, 14 Dec 2026 12:00:00 GMT");
    let told = [("Content-Length", "7"), ("ETag", TAG), put];
    let whole = stored(&answer(200, &told, "")).unwrap().unwrap();
    assert_eq!((whole.length, whole.tag.as_str()), (7, TAG));
    let at = "2026-12-14T12:00:00Z".parse().unwrap();
    assert_eq!(whole.modified, Some(at));
    let undated = stored(&answer(200, &told[..2], "")).unwrap().unwrap();
    assert_eq!(undated.modified, None);
    assert_eq!(stored(&answer(404, &told, "")), Ok(None));
    let denied = stored(&answer(403, &told, "")).unwrap_err();
    assert_eq!(denied.reason(), S3Kind::Refused);
    for untold in [
        &told[1..],
        &[told[0], put],
        &[told[0], ("ETag", "W/\"v1\"")],
        &[told[0], ("ETag", "v1")],
    ] {
        let refused = stored(&answer(200, untold, "")).unwrap_err();
        assert_eq!(refused.reason(), S3Kind::Unversioned, "{untold:?}");
    }
}

#[test]
fn a_piece_is_every_byte_that_was_asked_for_of_the_version_that_was() {
    let read = |status, headers: &[(&'static str, &str)], body: &str| {
        piece(answer(status, headers, body), TAG, part(2, 4)).map_err(|error| error.reason())
    };
    let tag = ("ETag", TAG);
    let range = ("Content-Range", "bytes 2-4/9");
    assert_eq!(read(206, &[tag, range], "cde"), Ok(b"cde".to_vec()));
    // A service that says no tag kept the condition, or would have refused.
    assert_eq!(read(206, &[range], "cde"), Ok(b"cde".to_vec()));
    let other = [("ETag", "\"v2\""), range];
    assert_eq!(read(206, &other, "cde"), Err(S3Kind::Changed));
    assert_eq!(read(412, &[], ""), Err(S3Kind::Changed));
    assert_eq!(read(404, &[], ""), Err(S3Kind::Changed));
    let bucketless = "<Error><Code>NoSuchBucket</Code></Error>";
    assert_eq!(read(404, &[], bucketless), Err(S3Kind::Refused));
    assert_eq!(read(500, &[tag], ""), Err(S3Kind::Refused));
    for (status, range, body) in [
        (206, "bytes 2-4/9", "cd"),
        (206, "bytes 2-4/9", "cdef"),
        (206, "bytes 2-3/4", "cd"),
        (206, "bytes 3-5/9", "def"),
        (206, "", "cde"),
        (200, "bytes 2-4/9", "cde"),
    ] {
        let headers = [tag, ("Content-Range", range)];
        assert_eq!(read(status, &headers, body), Err(S3Kind::Piece), "{range}");
    }
}
