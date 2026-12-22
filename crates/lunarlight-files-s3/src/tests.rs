use std::time::{Duration, UNIX_EPOCH};

use lunarlight_files::{Below, Files, FilesErrorKind, Kept};
use lunarlight_http::{Headers, Method, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, ScriptedHttp, answered};

use super::*;

const KEPT: &str = "https://s3.eu-west-1.amazonaws.com/notes/state/kept.json";

fn bucket() -> Bucket {
    Bucket {
        name: "notes".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: None,
    }
}

fn keys() -> Credentials {
    Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("wJalrXUtnFEMI"))
}

fn clock() -> FakeClock {
    FakeClock::at("2026-12-14T12:00:00Z".parse().unwrap())
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn path() -> Below {
    Below::new("state/kept.json").unwrap()
}

#[test]
fn a_read_is_a_get_signed_as_s3_reads_one() {
    let http = ScriptedHttp::default().answering(Method::Get, KEPT, answer(200, "{}"));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    assert_eq!(
        answered(files.read(&path(), 2)).unwrap(),
        Ok(Some(b"{}".to_vec()))
    );
    http.finish().unwrap();
    let sent = &http.sent()[0];
    let signed = |name: &str| sent.headers.get(name).is_some();
    assert!(signed("authorization") && signed("x-amz-content-sha256") && signed("x-amz-date"));
}

#[test]
fn a_write_into_a_directory_there_is_two_looks_and_a_put() {
    let http = ScriptedHttp::default()
        .answering(
            Method::Head,
            "https://s3.eu-west-1.amazonaws.com/notes/state/",
            answer(200, ""),
        )
        .answering(Method::Head, format!("{KEPT}/"), answer(404, ""))
        .answering(Method::Put, KEPT, answer(200, ""));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    answered(files.write(&path(), b"secret".to_vec(), Kept::OWNER))
        .unwrap()
        .unwrap();
    http.finish().unwrap();
    let put = &http.sent()[2];
    assert_eq!(put.body, b"secret");
    assert!(put.sealed);
}

#[test]
fn a_refusal_is_said_in_s3_s_words_and_a_large_object_as_too_large() {
    let denied = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
    let http = ScriptedHttp::default()
        .answering(Method::Get, KEPT, answer(403, denied))
        .answering(Method::Get, KEPT, answer(200, "kept"));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let refused = answered(files.read(&path(), 4)).unwrap().unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(
        refused.detail(),
        "S3 answered 403, AccessDenied: Access Denied"
    );
    let large = answered(files.read(&path(), 3)).unwrap().unwrap_err();
    assert_eq!(large.reason(), FilesErrorKind::TooLarge);
    assert_eq!(large.detail(), "the read takes at most 3 bytes");
    http.finish().unwrap();
}

#[test]
fn a_request_unanswered_is_a_refusal_that_names_no_credential() {
    let http = ScriptedHttp::default().strays_answered();
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let refused = answered(files.remove(&path())).unwrap().unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    let shown = format!("{refused} {refused:?} {:?}", files.objects());
    assert!(!shown.contains("wJalrXUtnFEMI"), "{shown}");
    assert_eq!(
        format!("{:?}", files.objects()),
        r#"S3Objects { bucket: "notes", region: "eu-west-1", .. }"#
    );
    assert_eq!(files.objects().name(), "notes");
    http.finish().unwrap();
}

#[test]
fn a_bucket_is_reached_where_its_settings_say() {
    let r2 = Bucket {
        name: "notes".to_owned(),
        region: "auto".to_owned(),
        endpoint: Some("https://0123456789abcdef.r2.cloudflarestorage.com".to_owned()),
    };
    let url = "https://0123456789abcdef.r2.cloudflarestorage.com/notes/kept";
    let http = ScriptedHttp::default().answering(Method::Head, url, answer(404, ""));
    let objects = S3Objects::new(&r2, keys(), &http, clock()).unwrap();
    assert_eq!(answered(objects.exists("kept")).unwrap(), Ok(false));
    http.finish().unwrap();
    for (bucket, refused) in [
        (
            Bucket {
                region: "eu west".to_owned(),
                ..bucket()
            },
            "a region",
        ),
        (
            Bucket {
                endpoint: Some("ftp://x".to_owned()),
                ..bucket()
            },
            "URL",
        ),
        (
            Bucket {
                name: "No".to_owned(),
                ..bucket()
            },
            "bucket's name",
        ),
    ] {
        let error = S3Objects::new(&bucket, keys(), &http, clock()).unwrap_err();
        assert_eq!(error.reason(), FilesErrorKind::Refused);
        assert!(error.detail().contains(refused), "{error}");
    }
}

#[test]
fn a_bucket_is_configured_as_the_sdks_read_one() {
    let vars = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(set, _)| *set == name)
                .map(|(_, value)| (*value).to_owned())
        }
    };
    let set = vars(&[
        ("AWS_REGION", "eu-west-1"),
        ("AWS_ENDPOINT_URL_S3", "http://127.0.0.1:9000"),
    ]);
    assert_eq!(
        Bucket::configured("notes", set).unwrap(),
        Bucket {
            name: "notes".to_owned(),
            region: "eu-west-1".to_owned(),
            endpoint: Some("http://127.0.0.1:9000".to_owned()),
        }
    );
    let unset = Bucket::configured("notes", vars(&[("AWS_REGION", "")])).unwrap_err();
    assert_eq!(unset.detail(), "AWS_REGION is not set");
}

#[test]
fn a_bucket_shows_its_endpoint_without_the_login_in_it() {
    let bucket = Bucket {
        endpoint: Some("https://user:pass@minio.local/base".to_owned()),
        ..bucket()
    };
    let shown = format!("{bucket:?}");
    assert!(!shown.contains("pass"), "{shown}");
    assert!(shown.contains("\"https://minio.local\""), "{shown}");
    assert!(
        shown.contains("eu-west-1") && shown.contains("notes"),
        "{shown}"
    );
}

#[test]
fn a_file_made_only_where_none_is_is_a_put_s3_decides_and_is_not_sent_again() {
    let http = ScriptedHttp::default()
        .answering(
            Method::Head,
            "https://s3.eu-west-1.amazonaws.com/notes/state/",
            answer(200, ""),
        )
        .answering(Method::Head, format!("{KEPT}/"), answer(404, ""))
        .answering(Method::Put, KEPT, answer(200, ""))
        .answering(
            Method::Head,
            "https://s3.eu-west-1.amazonaws.com/notes/state/",
            answer(200, ""),
        )
        .answering(Method::Head, format!("{KEPT}/"), answer(404, ""))
        .answering(Method::Put, KEPT, answer(412, ""));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let create = || answered(files.create(&path(), b"claim".to_vec(), Kept::OWNER)).unwrap();
    assert_eq!(create(), Ok(true));
    assert_eq!(create(), Ok(false));
    http.finish().unwrap();
    let sent = http.sent();
    for put in [&sent[2], &sent[5]] {
        let condition = put.headers.get("if-none-match");
        assert_eq!(
            condition.map(|held| held.expose().to_string()),
            Some("*".to_owned())
        );
        assert_eq!(put.body, b"claim");
        assert!(put.sealed && !put.repeatable);
    }
}

#[test]
fn a_service_said_not_to_know_the_condition_is_sent_no_put_for_it() {
    let http = ScriptedHttp::default();
    let objects = S3Objects::new(&bucket(), keys(), &http, clock())
        .unwrap()
        .without_conditional_put();
    let refused = answered(objects.put_absent("kept", b"x".to_vec()))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Unsupported);
    assert_eq!(
        refused.detail(),
        "the service is said not to know `If-None-Match`"
    );
    assert_eq!(http.sent().len(), 0);
    http.finish().unwrap();
    assert_eq!(objects.name(), "notes");
}

#[test]
fn a_put_s3_refuses_while_another_is_under_way_is_a_refusal() {
    let racing =
        "<Error><Code>ConditionalRequestConflict</Code><Message>Try again</Message></Error>";
    let url = "https://s3.eu-west-1.amazonaws.com/notes/kept";
    let http = ScriptedHttp::default().answering(Method::Put, url, answer(409, racing));
    let objects = S3Objects::new(&bucket(), keys(), &http, clock()).unwrap();
    let refused = answered(objects.put_absent("kept", b"x".to_vec()))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(
        refused.detail(),
        "S3 answered 409, ConditionalRequestConflict: Try again"
    );
    http.finish().unwrap();
}

#[test]
fn when_a_file_was_last_changed_is_its_object_s_last_modified() {
    let told = Headers::received([("Last-Modified", "Mon, 14 Dec 2026 12:00:07 GMT")]);
    let http = ScriptedHttp::default()
        .answering(Method::Head, KEPT, Response::new(200, told, ""))
        .answering(Method::Head, KEPT, answer(404, ""))
        .answering(Method::Head, format!("{KEPT}/"), answer(404, ""))
        .answering(
            Method::Head,
            "https://s3.eu-west-1.amazonaws.com/notes/state",
            answer(404, ""),
        )
        .answering(Method::Head, KEPT, answer(200, ""));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let modified = || answered(files.modified(&path())).unwrap();
    assert_eq!(
        modified(),
        Ok(Some(UNIX_EPOCH + Duration::from_secs(1_797_249_607)))
    );
    assert_eq!(modified(), Ok(None));
    let undated = modified().unwrap_err();
    assert_eq!(undated.reason(), FilesErrorKind::Refused);
    assert_eq!(
        undated.detail(),
        "S3 answered an object and not when it was last put"
    );
    http.finish().unwrap();
}
