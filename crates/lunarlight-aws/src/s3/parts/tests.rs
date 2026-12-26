use lunarlight_http::Headers;

use super::*;
use crate::s3::tests::bucket;

const AT: &str = "https://s3.eu-west-1.amazonaws.com/notes";

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

/// The URL `request` asks.
fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

#[test]
fn an_upload_is_begun_put_joined_and_let_go_of_by_its_id() {
    let bucket = bucket();
    let begin = bucket.begin("a/b c").unwrap();
    assert_eq!(url(&begin), format!("{AT}/a/b%20c?uploads="));
    assert_eq!((begin.method, begin.repeatable), (Method::Post, false));
    let part = bucket.put_part("a", "u/1", 7, b"kept".to_vec()).unwrap();
    assert_eq!(url(&part), format!("{AT}/a?partNumber=7&uploadId=u%2F1"));
    assert_eq!((part.method, part.repeatable), (Method::Put, true));
    assert!(part.sealed);
    let tags = ["\"1\"".to_owned(), "<&>".to_owned()];
    let join = bucket.join("a", "u", &tags).unwrap();
    assert_eq!(url(&join), format!("{AT}/a?uploadId=u"));
    assert_eq!((join.method, join.repeatable), (Method::Post, false));
    assert_eq!(
        String::from_utf8(join.body).unwrap(),
        "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">\
         <Part><PartNumber>1</PartNumber><ETag>\"1\"</ETag></Part>\
         <Part><PartNumber>2</PartNumber><ETag>&lt;&amp;&gt;</ETag></Part>\
         </CompleteMultipartUpload>"
    );
    let odd = ["\u{1}".to_owned()];
    assert_eq!(
        bucket.join("a", "u", &odd).unwrap_err().reason(),
        S3Kind::Part
    );
    let let_go = bucket.let_go("a", "u").unwrap();
    assert_eq!(url(&let_go), format!("{AT}/a?uploadId=u"));
    assert_eq!((let_go.method, let_go.repeatable), (Method::Delete, true));
}

#[test]
fn an_upload_has_one_to_ten_thousand_parts() {
    let bucket = bucket();
    let put = |number| bucket.put_part("a", "u", number, Vec::new()).err();
    let kind = |error: Option<S3Error>| error.map(|error| error.reason());
    assert_eq!(kind(put(0)), Some(S3Kind::Part));
    assert_eq!(kind(put(1)), None);
    assert_eq!(kind(put(10_000)), None);
    assert_eq!(kind(put(10_001)), Some(S3Kind::Part));
    let join = |parts: usize| bucket.join("a", "u", &vec!["t".to_owned(); parts]).err();
    assert_eq!(kind(join(0)), Some(S3Kind::Part));
    assert_eq!(kind(join(10_000)), None);
    assert_eq!(kind(join(10_001)), Some(S3Kind::Part));
}

#[test]
fn the_uploads_left_are_asked_for_in_the_order_the_names_are_signed_in() {
    let bucket = bucket();
    let first = bucket.uploads("", None).unwrap();
    assert_eq!(
        url(&first),
        format!("{AT}?encoding-type=url&max-uploads=1000&prefix=&uploads=")
    );
    assert_eq!(
        (first.method, first.most),
        (Method::Get, Some(MOST_LISTING_BYTES))
    );
    let next = bucket.uploads("a/", Some(("a/b", "u+1"))).unwrap();
    assert_eq!(
        url(&next),
        format!(
            "{AT}?encoding-type=url&key-marker=a%2Fb&max-uploads=1000&prefix=a%2F&upload-id-marker=u%2B1&uploads="
        )
    );
    let long = "a".repeat(1025);
    let refused = bucket.uploads("", Some((&long, "u"))).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Key);
    assert!(bucket.uploads("", Some((&long[1..], "u"))).is_ok());
    let refused = bucket.uploads(&long, None).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Key);
    assert!(bucket.uploads(&long[1..], None).is_ok());
}

#[test]
fn a_join_answered_well_whose_body_names_no_object_is_a_refusal() {
    let failed = "<Error><Code>InternalError</Code><Message>Try again.</Message></Error>";
    let refused = joined(&answer(200, failed)).unwrap_err();
    assert_eq!(refused.code(), Some("InternalError"));
    assert!(joined(&answer(200, "")).is_err());
    let done =
        "<CompleteMultipartUploadResult xmlns=\"x\"><Key>a</Key></CompleteMultipartUploadResult>";
    assert_eq!(joined(&answer(200, done)), Ok(()));
    assert!(joined(&answer(500, done)).is_err());
}

#[test]
fn an_upload_s3_does_not_know_is_let_go_of_already() {
    let error = |code: &str| format!("<Error><Code>{code}</Code></Error>");
    assert_eq!(let_gone(&answer(204, "")), Ok(()));
    assert_eq!(let_gone(&answer(404, &error("NoSuchUpload"))), Ok(()));
    assert!(let_gone(&answer(404, &error("NoSuchBucket"))).is_err());
    assert!(let_gone(&answer(403, &error("NoSuchUpload"))).is_err());
}

#[test]
fn a_part_and_a_listing_s3_refused_are_refusals_whatever_they_hold() {
    let denied = "<Error><Code>AccessDenied</Code></Error>";
    let tagged = |status| {
        let headers = Headers::received([("ETag", "\"1\"")]);
        part_tag(&Response::new(status, headers, denied))
    };
    assert_eq!(tagged(200), Ok("\"1\"".to_owned()));
    let refused = tagged(403).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Refused);
    assert_eq!(refused.code(), Some("AccessDenied"));
    let none = "<ListMultipartUploadsResult></ListMultipartUploadsResult>";
    assert_eq!(uploads(&answer(200, none)), Ok(Vec::new()));
    let refused = uploads(&answer(403, none)).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Refused);
    let refused = uploads(&answer(403, denied)).unwrap_err();
    assert_eq!(refused.code(), Some("AccessDenied"));
}
