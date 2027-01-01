use lunarlight_http::Headers;
use lunarlight_said::Says;
use lunarlight_secret::Secret;

use super::*;
use crate::{Credentials, Rules, Signer};

pub(super) fn bucket() -> Bucket {
    let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
    Bucket::new("notes", &endpoint).unwrap()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

const NO_SUCH_BUCKET: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Error><Code>NoSuchBucket</Code><Message>The specified bucket does not exist</Message><BucketName>notes</BucketName></Error>";

#[test]
fn a_key_is_reached_by_its_path_each_segment_escaped() {
    let bucket = bucket();
    assert_eq!(bucket.name(), "notes");
    assert_eq!(
        bucket.url("state/kept.json").unwrap(),
        "https://s3.eu-west-1.amazonaws.com/notes/state/kept.json"
    );
    assert_eq!(
        bucket.url("a b/ü?#%/").unwrap(),
        "https://s3.eu-west-1.amazonaws.com/notes/a%20b/%C3%BC%3F%23%25/"
    );
    let given = Endpoint::given("http://127.0.0.1:9000/s3/").unwrap();
    let local = Bucket::new("my.bucket-1", &given).unwrap();
    assert_eq!(
        local.url("kept").unwrap(),
        "http://127.0.0.1:9000/s3/my.bucket-1/kept"
    );
}

#[test]
fn a_bucket_is_named_as_s3_names_one() {
    let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
    for refused in [
        "",
        "ab",
        "Notes",
        "-notes",
        "notes-",
        "no_tes",
        &"a".repeat(64),
    ] {
        let error = Bucket::new(refused, &endpoint).unwrap_err();
        assert_eq!(error.reason(), S3Kind::Bucket, "{refused}");
        assert_eq!(error.kind(), "bad_bucket");
    }
    for taken in ["abc", "a.b-c", "0notes9", &"a".repeat(63)] {
        assert!(Bucket::new(taken, &endpoint).is_ok(), "{taken}");
    }
}

#[test]
fn a_key_that_would_be_sent_as_another_is_refused() {
    let bucket = bucket();
    let long = "k".repeat(MOST_KEY_BYTES + 1);
    for refused in ["", ".", "..", "a/./b", "a/../b", "a/..", long.as_str()] {
        let error = bucket.url(refused).unwrap_err();
        assert_eq!(error.kind(), "bad_key", "{refused}");
    }
    assert!(bucket.url(&"k".repeat(MOST_KEY_BYTES)).is_ok());
    assert!(bucket.url("a//b/.c/..d").is_ok());
}

#[test]
fn each_request_reads_what_its_answer_holds_and_says_whether_it_repeats() {
    let bucket = bucket();
    let get = bucket.get("kept", 1 << 20).unwrap();
    assert_eq!(get.method, Method::Get);
    assert_eq!(get.most, Some(1 << 20));
    let small = bucket.get("kept", 3).unwrap();
    assert_eq!(small.most, Some(MOST_REFUSAL_BYTES));
    assert_eq!(bucket.get("kept", u64::MAX).unwrap().most, Some(usize::MAX));
    let head = bucket.head("kept").unwrap();
    assert_eq!(
        (head.method, head.most),
        (Method::Head, Some(MOST_REFUSAL_BYTES))
    );
    assert_eq!(head.body, b"");
    let put = bucket.put("kept", b"secret".to_vec()).unwrap();
    assert_eq!(put.method, Method::Put);
    assert_eq!(put.body, b"secret");
    assert!(put.sealed && put.repeatable);
    assert_eq!(
        put.headers
            .get("content-type")
            .map(|value| value.expose().to_string()),
        Some(OCTETS.to_owned())
    );
    let delete = bucket.delete("kept").unwrap();
    assert_eq!(delete.method, Method::Delete);
    assert!(delete.repeatable && delete.body.is_empty());
    let absent = bucket.put_absent("kept", b"secret".to_vec()).unwrap();
    assert_eq!(absent.method, Method::Put);
    assert_eq!(absent.url.expose(), put.url.expose());
    assert_eq!(absent.body, b"secret");
    assert_eq!(absent.most, Some(MOST_REFUSAL_BYTES));
    assert!(absent.sealed);
    assert!(!absent.repeatable, "sent again, it loses to itself");
    let header = |name: &str| {
        absent
            .headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(header("if-none-match"), Some("*".to_owned()));
    assert_eq!(header("content-type"), Some(OCTETS.to_owned()));
    assert!(put.headers.get("if-none-match").is_none());
    assert_eq!(bucket.put_absent("", vec![]).unwrap_err().kind(), "bad_key");
    for request in [&get, &head, &put, &delete, &absent] {
        assert_eq!(request.unsendable(), None);
    }
}

#[test]
fn a_request_is_signed_as_s3_reads_one() {
    let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
    let signer = Signer::new(keys, "eu-west-1", SERVICE)
        .unwrap()
        .with_rules(Rules::S3);
    let put = bucket().put("a b", b"x".to_vec()).unwrap();
    let sent = signer
        .sign(put, "2026-12-14T12:00:00Z".parse().unwrap())
        .unwrap();
    assert!(sent.headers.get("x-amz-content-sha256").is_some());
    let shown = format!("{sent:?}");
    assert!(!shown.contains("AKIDEXAMPLE"), "{shown}");
}

#[test]
fn an_object_is_read_whole_within_its_bound() {
    assert_eq!(object(answer(200, "kept"), 4), Ok(Some(b"kept".to_vec())));
    assert_eq!(object(answer(200, ""), 0), Ok(Some(vec![])));
    let large = object(answer(200, "kept"), 3).unwrap_err();
    assert_eq!((large.reason(), large.most()), (S3Kind::TooLarge, Some(3)));
    assert_eq!(
        large.to_string(),
        "the object holds more than the read takes, which is 3 bytes"
    );
    assert_eq!(Says::said(&large).id(), "http.answer.limit");
    let mut dropped = answer(200, "");
    dropped.body = None;
    let refused = object(dropped, 4).unwrap_err();
    assert_eq!((refused.kind(), refused.most()), ("too_large", Some(4)));
    // A body dropped below the bound names the limit that held.
    let cut = object(answer(200, "kept").within(2), 4).unwrap_err();
    assert_eq!(cut.most(), Some(2));
    // A bound past what a usize holds, on a body read within no limit,
    // names none.
    let mut whole = answer(200, "");
    whole.body = None;
    let unbound = object(whole, u64::MAX).unwrap_err();
    assert_eq!(unbound.most(), None);
    assert_eq!(
        unbound.to_string(),
        "the object holds more than the read takes"
    );
    assert_eq!(Says::said(&unbound).id(), "aws.s3.too_large");
    assert_eq!(object(answer(403, ""), 4).unwrap_err().most(), None);
}

#[test]
fn a_key_that_is_not_there_is_absent_and_a_bucket_that_is_not_is_refused() {
    let no_key =
        "<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>";
    assert_eq!(object(answer(404, no_key), 4), Ok(None));
    assert_eq!(object(answer(404, ""), 4), Ok(None));
    let mut dropped = answer(404, "");
    dropped.body = None;
    assert_eq!(object(dropped, 0), Ok(None));
    let refused = object(answer(404, NO_SUCH_BUCKET), 4).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Refused);
    assert_eq!(refused.status(), Some(404));
    assert_eq!(refused.code(), Some("NoSuchBucket"));
    assert_eq!(
        refused.said().map(Quoted::as_str),
        Some("The specified bucket does not exist")
    );
    assert_eq!(
        refused.to_string(),
        "S3 answered 404, NoSuchBucket: The specified bucket does not exist"
    );
    assert_eq!(
        Says::said(&refused).json(),
        concat!(
            r#"{"id":"http.answer.said","arguments":{"fault":{"id":"aws.part.code","#,
            r#""arguments":{"what":{"id":"aws.part.status","arguments":{"what":"#,
            r#"{"id":"aws.s3.refused","arguments":{}},"status":404}},"code":null}},"#,
            r#""said":null}}"#
        )
    );
}

#[test]
fn whether_a_key_holds_an_object_is_its_status() {
    assert_eq!(found(&answer(200, "")), Ok(true));
    assert_eq!(found(&answer(404, "")), Ok(false));
    let refused = found(&answer(403, "")).unwrap_err();
    assert_eq!(
        (refused.kind(), refused.status(), refused.code()),
        ("refused", Some(403), None)
    );
    assert_eq!(refused.to_string(), "S3 answered 403");
}

#[test]
fn a_write_or_a_removal_is_done_or_refused() {
    assert_eq!(done(&answer(200, "")), Ok(()));
    assert_eq!(done(&answer(204, "")), Ok(()));
    let denied = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
    let refused = done(&answer(403, denied)).unwrap_err();
    assert_eq!(refused.code(), Some("AccessDenied"));
    assert_eq!(
        refused.to_string(),
        "S3 answered 403, AccessDenied: Access Denied"
    );
}

#[test]
fn a_refusal_says_what_it_can_and_withholds_a_credential() {
    // A proxy's page may echo the key: none of it is quoted.
    let page = done(&answer(
        502,
        "<html><body>PUT /photos/ada.jpg</body></html>",
    ))
    .unwrap_err();
    assert_eq!((page.code(), page.said()), (None, None));
    assert_eq!(page.to_string(), "S3 answered 502");
    let outside = "<html><Code>InternalError</Code><Message>/photos/ada.jpg</Message></html>";
    let outside = done(&answer(500, outside)).unwrap_err();
    assert_eq!((outside.code(), outside.said()), (None, None));
    let empty = "<Error><Code>InternalError</Code><Message></Message></Error>";
    let empty = done(&answer(500, empty)).unwrap_err();
    assert_eq!((empty.code(), empty.said()), (Some("InternalError"), None));
    let mut dropped = answer(500, "");
    dropped.body = None;
    assert_eq!(done(&dropped).unwrap_err().to_string(), "S3 answered 500");
    let bare = done(&answer(500, "<Error><Code>InternalError</Code></Error>")).unwrap_err();
    assert_eq!((bare.code(), bare.said()), (Some("InternalError"), None));
    let odd = done(&answer(400, "<Error><Code>Not a code</Code></Error>")).unwrap_err();
    assert_eq!(odd.code(), None);
    let login = "hunter2-correct-horse-battery";
    let leaked =
        format!("<Error><Code>X</Code><Message>https://ada:{login}@s3.example</Message></Error>");
    let refused = done(&answer(400, &leaked)).unwrap_err();
    let shown = format!("{refused} {refused:?}");
    assert!(!shown.contains(login), "{shown}");
    let long = format!("<Error><Message>{}</Message></Error>", "a".repeat(1000));
    let cut = done(&answer(400, &long)).unwrap_err();
    assert!(cut.said().unwrap().as_str().chars().count() <= MOST_SAID + 1);
}

#[test]
fn a_put_where_nothing_is_says_whether_it_put() {
    assert_eq!(put_new(&answer(200, "")), Ok(true));
    assert_eq!(put_new(&answer(204, "")), Ok(true));
    let there = "<Error><Code>PreconditionFailed</Code><Message>At least one of the pre-conditions you specified did not hold</Message></Error>";
    assert_eq!(put_new(&answer(412, there)), Ok(false));
    assert_eq!(put_new(&answer(412, "")), Ok(false));
    let racing = "<Error><Code>ConditionalRequestConflict</Code><Message>The conditional request cannot succeed due to a conflicting operation against this resource.</Message></Error>";
    let conflict = put_new(&answer(409, racing)).unwrap_err();
    assert_eq!(
        (conflict.reason(), conflict.status(), conflict.code()),
        (
            S3Kind::Refused,
            Some(409),
            Some("ConditionalRequestConflict")
        )
    );
    for refused in [411, 413, 403, 404, 500] {
        let error = put_new(&answer(refused, "")).unwrap_err();
        assert_eq!(error.status(), Some(refused));
    }
}

/// S3's answer to a `HEAD` with `status`, telling `told` as when the object
/// was last put where it tells anything.
fn headed(status: u16, told: Option<&str>) -> Response {
    let headers = Headers::received(told.map(|told| ("Last-Modified", told)));
    Response::new(status, headers, "")
}

#[test]
fn an_object_s_time_is_read_from_its_last_modified() {
    let put = headed(200, Some("Mon, 14 Dec 2026 12:00:00 GMT"));
    assert_eq!(
        modified(&put),
        Ok(Some("2026-12-14T12:00:00Z".parse().unwrap()))
    );
    assert_eq!(modified(&headed(404, None)), Ok(None));
    assert_eq!(
        modified(&headed(404, Some("Mon, 14 Dec 2026 12:00:00 GMT"))),
        Ok(None)
    );
    for untold in [
        None,
        Some(""),
        Some("yesterday"),
        Some("2026-12-14T12:00:00Z"),
    ] {
        let undated = modified(&headed(200, untold)).unwrap_err();
        assert_eq!(undated.reason(), S3Kind::Undated, "{untold:?}");
        assert_eq!(undated.kind(), "undated");
        assert_eq!(undated.status(), None);
        assert_eq!(
            undated.to_string(),
            "S3 answered an object and not when it was last put"
        );
    }
    let denied = modified(&headed(403, Some("Mon, 14 Dec 2026 12:00:00 GMT"))).unwrap_err();
    assert_eq!(
        (denied.reason(), denied.status()),
        (S3Kind::Refused, Some(403))
    );
}

#[test]
fn each_kind_has_its_name() {
    for (kind, name) in [
        (S3Kind::Bucket, "bad_bucket"),
        (S3Kind::Key, "bad_key"),
        (S3Kind::MediaType, "bad_media_type"),
        (S3Kind::Refused, "refused"),
        (S3Kind::TooLarge, "too_large"),
        (S3Kind::Undated, "undated"),
        (S3Kind::Listing, "bad_listing"),
        (S3Kind::Part, "bad_part"),
        (S3Kind::Changed, "changed"),
        (S3Kind::Unversioned, "unversioned"),
        (S3Kind::Piece, "bad_piece"),
    ] {
        assert_eq!(kind.name(), name);
        assert_ne!(S3Error::new(kind).to_string(), "");
    }
}
