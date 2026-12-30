use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use lunarlight_files::{
    Below, Cursor, EntryKind, Files, FilesError, FilesErrorKind, Kept, OpenedFiles, Place,
    StagedFiles, Walk,
};
use lunarlight_http::{Headers, Method, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered, received};

use super::*;

const KEPT: &str = "https://s3.eu-west-1.amazonaws.com/notes/state/kept.json";

pub(super) fn bucket() -> Bucket {
    Bucket {
        name: "notes".to_owned(),
        region: "eu-west-1".to_owned(),
        endpoint: None,
    }
}

pub(super) fn keys() -> Credentials {
    Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("wJalrXUtnFEMI"))
}

fn clock() -> StoppedClock {
    StoppedClock::at("2026-12-14T12:00:00Z".parse().unwrap())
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
    let files = files(&bucket(), keys(), &http, clock()).unwrap();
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
fn a_store_that_could_not_answer_now_is_unavailable_and_one_that_said_no_refused() {
    let slow = "<Error><Code>SlowDown</Code><Message>Reduce your rate</Message></Error>";
    let late = "<Error><Code>RequestTimeout</Code><Message>Too slow</Message></Error>";
    let denied = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
    let http = ScriptedHttp::default()
        .answering(Method::Get, KEPT, answer(503, slow))
        .answering(Method::Get, KEPT, answer(500, ""))
        .answering(Method::Get, KEPT, answer(429, ""))
        .answering(Method::Get, KEPT, answer(400, late))
        .answering(Method::Get, KEPT, answer(400, slow))
        .failing(Method::Get, KEPT, lunarlight_http::UnansweredKind::Broken)
        .answering(Method::Get, KEPT, answer(499, ""))
        .answering(Method::Get, KEPT, answer(428, ""))
        .answering(Method::Get, KEPT, answer(403, denied));
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let read = || answered(files.read(&path(), 4)).unwrap().unwrap_err();
    let slowed = read();
    assert_eq!(slowed.reason(), FilesErrorKind::Unavailable);
    assert_eq!(
        slowed.detail(),
        "S3 answered 503, SlowDown: Reduce your rate"
    );
    for status in [
        "500",
        "429",
        "400 RequestTimeout",
        "400 SlowDown",
        "unanswered",
    ] {
        assert_eq!(read().reason(), FilesErrorKind::Unavailable, "{status}");
    }
    for status in ["499", "428", "403"] {
        assert_eq!(read().reason(), FilesErrorKind::Refused, "{status}");
    }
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
    let default = vars(&[("AWS_REGION", ""), ("AWS_DEFAULT_REGION", "eu-west-1")]);
    assert_eq!(Bucket::configured("notes", default).unwrap(), bucket());
    let unset = Bucket::configured("notes", vars(&[("AWS_REGION", "")])).unwrap_err();
    assert_eq!(
        unset.detail(),
        "neither AWS_REGION nor AWS_DEFAULT_REGION is set"
    );
}

/// A provider that answers the session tokens it was given, in turn, or
/// the error it was given.
struct Rotating {
    tokens: std::sync::Mutex<Vec<&'static str>>,
    failing: Option<CredentialsKind>,
}

impl Rotating {
    fn new(tokens: &[&'static str]) -> Self {
        Self {
            tokens: std::sync::Mutex::new(tokens.iter().rev().copied().collect()),
            failing: None,
        }
    }

    fn failing(kind: CredentialsKind) -> Self {
        Self {
            failing: Some(kind),
            ..Self::new(&[])
        }
    }

    fn next(&self) -> Result<lunarlight_aws::Dated, CredentialsError> {
        if let Some(kind) = self.failing {
            return Err(CredentialsError::new(kind, "the source failed"));
        }
        let token = self.tokens.lock().unwrap().pop().unwrap();
        let keys = keys().with_session_token(Secret::new(token));
        Ok(lunarlight_aws::Dated::new(keys, None))
    }
}

impl Provide for Rotating {
    fn credentials(
        &self,
    ) -> impl Future<Output = Result<lunarlight_aws::Dated, CredentialsError>> + Send {
        std::future::ready(self.next())
    }
}

#[test]
fn each_request_is_signed_with_what_the_provider_answers_then() {
    let http = ScriptedHttp::default()
        .answering(Method::Head, KEPT, answer(200, ""))
        .answering(Method::Head, KEPT, answer(200, ""));
    let provider = Rotating::new(&["first", "second"]);
    let objects = S3Objects::new(&bucket(), &provider, &http, clock()).unwrap();
    let key = "state/kept.json";
    assert_eq!(answered(objects.exists(key)).unwrap(), Ok(true));
    assert_eq!(answered(objects.exists(key)).unwrap(), Ok(true));
    http.finish().unwrap();
    let tokens: Vec<String> = http
        .sent()
        .iter()
        .map(|sent| {
            let token = sent.headers.get("x-amz-security-token").unwrap();
            token.expose().as_str().to_owned()
        })
        .collect();
    assert_eq!(tokens, ["first", "second"]);
}

#[test]
fn credentials_that_cannot_be_had_send_nothing_and_are_told_by_their_kind() {
    for (kind, reason) in [
        (CredentialsKind::Unavailable, FilesErrorKind::Unavailable),
        (CredentialsKind::Refused, FilesErrorKind::Refused),
        (CredentialsKind::Unset, FilesErrorKind::Refused),
    ] {
        let http = ScriptedHttp::default();
        let provider = Rotating::failing(kind);
        let objects = S3Objects::new(&bucket(), provider, &http, clock()).unwrap();
        let error = answered(objects.exists("kept")).unwrap().unwrap_err();
        assert_eq!(error.reason(), reason, "{kind:?}");
        assert_eq!(error.detail(), "the source failed");
        http.finish().unwrap();
        assert_eq!(http.sent().len(), 0);
    }
    // Credentials no header carries are refused as the request is signed.
    let http = ScriptedHttp::default();
    let broken = Credentials::new(Secret::new("the\nid"), Secret::new("key"));
    let objects = S3Objects::new(&bucket(), broken, &http, clock()).unwrap();
    let error = answered(objects.exists("kept")).unwrap().unwrap_err();
    assert_eq!(error.reason(), FilesErrorKind::Refused);
    assert_eq!(http.sent().len(), 0);
}

#[test]
fn a_bucket_in_a_private_network_is_reached_over_plain_http_when_the_caller_says_so() {
    let minio = Bucket {
        endpoint: Some("http://minio:9000".to_owned()),
        ..bucket()
    };
    let url = "http://minio:9000/notes/kept";
    let http = ScriptedHttp::default().answering(Method::Head, url, answer(404, ""));
    let refused = S3Objects::new(&minio, keys(), &http, clock()).unwrap_err();
    assert!(refused.detail().contains("URL"), "{refused}");
    let objects = S3Objects::in_private_network(&minio, keys(), &http, clock()).unwrap();
    assert_eq!(Objects::identity(&objects), "http://minio:9000/notes");
    assert_eq!(answered(objects.exists("kept")).unwrap(), Ok(false));
    http.finish().unwrap();
    // Its own region's endpoint is reached as ever, and the rest is
    // refused as `new` refuses it.
    let regional = S3Objects::in_private_network(&bucket(), keys(), &http, clock()).unwrap();
    let place = "https://s3.eu-west-1.amazonaws.com/notes";
    assert_eq!(Objects::identity(&regional), place);
    for (bucket, refused) in [
        (
            Bucket {
                region: "eu west".to_owned(),
                ..minio.clone()
            },
            "a region",
        ),
        (
            Bucket {
                endpoint: Some("ftp://minio:9000".to_owned()),
                ..bucket()
            },
            "URL",
        ),
        (
            Bucket {
                name: "No".to_owned(),
                ..minio
            },
            "bucket's name",
        ),
    ] {
        let error = S3Objects::in_private_network(&bucket, keys(), &http, clock()).unwrap_err();
        assert_eq!(error.reason(), FilesErrorKind::Refused);
        assert!(error.detail().contains(refused), "{error}");
    }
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

/// Where the keys of the bucket are asked for, with what each listing
/// adds to it.
const KEYS: &str =
    "https://s3.eu-west-1.amazonaws.com/notes?encoding-type=url&list-type=2&max-keys=1000";

/// S3's answer to a listing: what it names, and whether it holds more.
fn listing(truncated: bool, keys: &[&str], prefixes: &[&str]) -> Response {
    let mut named = String::new();
    for key in keys {
        write!(named, "<Contents><Key>{key}</Key><Size>4</Size></Contents>").unwrap();
    }
    for prefix in prefixes {
        write!(
            named,
            "<CommonPrefixes><Prefix>{prefix}</Prefix></CommonPrefixes>"
        )
        .unwrap();
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult><Name>notes</Name>\
         <EncodingType>url</EncodingType><IsTruncated>{truncated}</IsTruncated>{named}\
         </ListBucketResult>"
    );
    answer(200, &body)
}

#[test]
fn a_directory_is_listed_by_the_bucket_s_keys_and_asked_on_where_it_holds_more() {
    let alone = KEYS.replace('?', "?delimiter=%2F&");
    let http = ScriptedHttp::default()
        .answering(
            Method::Get,
            format!("{alone}&prefix=state%2F"),
            listing(true, &["state/a+b"], &["state/deep/"]),
        )
        .answering(
            Method::Get,
            format!("{alone}&prefix=state%2F&start-after=state%2Fdeep%2F%F4%8F%BF%BF"),
            listing(false, &["state/kept.json"], &[]),
        );
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let state = Below::new("state").unwrap();
    let listed = answered(files.list(Place::Below(&state), 3))
        .unwrap()
        .unwrap()
        .unwrap();
    let named: Vec<(&str, EntryKind)> = listed
        .iter()
        .map(|entry| (entry.name(), entry.kind()))
        .collect();
    assert_eq!(
        named,
        [
            ("a b", EntryKind::File),
            ("deep", EntryKind::Directory),
            ("kept.json", EntryKind::File)
        ]
    );
    http.finish().unwrap();
    for sent in http.sent() {
        assert!(sent.headers.get("authorization").is_some());
    }
}

#[test]
fn the_files_below_a_directory_are_walked_by_every_key_below_its_prefix() {
    let http = ScriptedHttp::default()
        .answering(
            Method::Get,
            format!("{KEYS}&prefix=state%2F"),
            listing(true, &["state/", "state/a%2Bb"], &[]),
        )
        .answering(
            Method::Get,
            format!("{KEYS}&prefix=state%2F&start-after=state%2Fa%2Bb"),
            listing(
                false,
                &["state/deep/", "state/deep/x", "state/kept.json"],
                &[],
            ),
        )
        .answering(
            Method::Get,
            format!("{KEYS}&prefix=state%2F&start-after=state%2Fdeep%2Fx"),
            listing(false, &["state/kept.json"], &[]),
        );
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let state = Below::new("state").unwrap();
    let walk = Walk::deep().by(2);
    let first = answered(files.walk(Place::Below(&state), walk, &Cursor::start()))
        .unwrap()
        .unwrap()
        .unwrap();
    let paths = |page: &lunarlight_files::Walked| -> Vec<String> {
        let found = page.found().iter();
        found
            .map(|found| found.path().as_str().to_owned())
            .collect()
    };
    assert_eq!(paths(&first), ["state/a+b", "state/deep/x"]);
    let next = first.next().unwrap();
    let last = answered(files.walk(Place::Below(&state), walk, next))
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(paths(&last), ["state/kept.json"]);
    assert_eq!(last.next(), None);
    http.finish().unwrap();
}

#[test]
fn a_bucket_is_told_by_where_it_is_and_takes_no_cursor_of_another() {
    let http = ScriptedHttp::default().answering(
        Method::Get,
        format!("{KEYS}&prefix=state%2F&start-after=state%2Fa"),
        listing(false, &["state/b"], &[]),
    );
    let here = S3Objects::new(&bucket(), keys(), &http, clock()).unwrap();
    assert_eq!(
        Objects::identity(&here),
        "https://s3.eu-west-1.amazonaws.com/notes"
    );
    let elsewhere = Bucket {
        region: "eu-central-1".to_owned(),
        ..bucket()
    };
    let elsewhere = S3Objects::new(&elsewhere, keys(), &http, clock()).unwrap();
    assert_ne!(Objects::identity(&elsewhere), Objects::identity(&here));
    // The cursor a walk of `state` in the bucket in `eu-west-1` gives after
    // `state/a`: the bucket of the same name in another region sends
    // nothing for it.
    let cursor = Cursor::new("w1.objects.d.1.73746174652f61..088a6764833d6e3f");
    let state = Below::new("state").unwrap();
    let files = S3Files::new(elsewhere);
    let refused = answered(files.walk(Place::Below(&state), Walk::deep(), &cursor));
    let refused = refused.unwrap().unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::BadCursor);
    assert_eq!(http.sent().len(), 0);
    // The bucket it is of reads it, and asks on after its place.
    let files = S3Files::new(here);
    let page = answered(files.walk(Place::Below(&state), Walk::deep(), &cursor));
    let page = page.unwrap().unwrap().unwrap();
    assert_eq!(page.found().len(), 1);
    http.finish().unwrap();
}

#[test]
fn a_listing_s3_refuses_or_answers_in_part_is_a_refusal_of_the_directory() {
    let denied = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
    let root = KEYS.replace('?', "?delimiter=%2F&");
    let http = ScriptedHttp::default()
        .answering(Method::Get, format!("{root}&prefix="), answer(403, denied))
        .answering(
            Method::Get,
            format!("{KEYS}&prefix="),
            answer(200, "<ListBucketResult><IsTruncated>false</IsTruncated>"),
        );
    let files = S3Files::new(S3Objects::new(&bucket(), keys(), &http, clock()).unwrap());
    let refused = answered(files.list(Place::Root, 9)).unwrap().unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert_eq!(
        (refused.path(), refused.detail()),
        (".", "S3 answered 403, AccessDenied: Access Denied")
    );
    let cut = answered(files.walk(Place::Root, Walk::deep(), &Cursor::start()));
    let cut = cut.unwrap().unwrap_err();
    assert_eq!(cut.reason(), FilesErrorKind::Refused);
    assert_eq!(
        cut.detail(),
        "S3 answered a listing of keys that is not one, or not whole"
    );
    http.finish().unwrap();
}

/// The bucket, which its queries are asked of.
const NOTES: &str = "https://s3.eu-west-1.amazonaws.com/notes";

/// An answer whose part was given the tag `tag`.
fn tagged(tag: &str) -> Response {
    Response::new(200, Headers::received([("ETag", tag)]), "")
}

#[test]
fn a_file_in_pieces_is_an_upload_joined_as_it_lands() {
    let begun =
        "<InitiateMultipartUploadResult><UploadId>u1</UploadId></InitiateMultipartUploadResult>";
    let joined = "<CompleteMultipartUploadResult><Key>a</Key></CompleteMultipartUploadResult>";
    let part = |number| format!("{NOTES}/a?partNumber={number}&uploadId=u1");
    let http = ScriptedHttp::default()
        .answering(Method::Head, format!("{NOTES}/a/"), answer(404, ""))
        .answering(
            Method::Post,
            format!("{NOTES}/a?uploads="),
            answer(200, begun),
        )
        .answering(Method::Put, part(1), tagged("\"1\""))
        .answering(Method::Put, part(2), tagged("\"2\""))
        .answering(
            Method::Post,
            format!("{NOTES}/a?uploadId=u1"),
            answer(200, joined),
        );
    let http = Arc::new(http);
    let objects = S3Objects::new(&bucket(), keys(), Arc::clone(&http), clock()).unwrap();
    assert_eq!(objects.part_bytes(), 8_388_608);
    let files = S3Files::new(objects);
    let at = Below::new("a").unwrap();
    let mut staged = answered(files.stage(&at, Kept::OWNER)).unwrap().unwrap();
    answered(staged.add_boxed(vec![7; PART])).unwrap().unwrap();
    answered(staged.add_boxed(b"end".to_vec()))
        .unwrap()
        .unwrap();
    answered(staged.land_boxed()).unwrap().unwrap();
    http.finish().unwrap();
    let sent = http.sent();
    assert_eq!(sent[2].body.len(), PART);
    assert_eq!(sent[3].body, b"end");
    let join = String::from_utf8(sent[4].body.clone()).unwrap();
    assert!(
        join.contains("<PartNumber>2</PartNumber><ETag>\"2\"</ETag>"),
        "{join}"
    );
}

#[test]
fn uploads_a_crash_left_are_let_go_of_by_when_they_were_begun() {
    let upload = |key: &str, at: &str| {
        format!(
            "<Upload><Key>{key}</Key><UploadId>u</UploadId><Initiated>{at}</Initiated></Upload>"
        )
    };
    let listed = |uploads: &str| {
        answer(
            200,
            &format!("<ListMultipartUploadsResult>{uploads}</ListMultipartUploadsResult>"),
        )
    };
    let named = [
        upload("ours/a", "2026-12-14T10:00:00.000Z"),
        upload("ours/b", "2026-12-14T11:00:00.000Z"),
        // As a service that does not know the prefix names it.
        upload("theirs", "2026-12-14T10:00:00.000Z"),
    ];
    let first = "encoding-type=url&max-uploads=1000&prefix=ours%2F&uploads=";
    let next = "encoding-type=url&key-marker=theirs&max-uploads=1000&prefix=ours%2F&upload-id-marker=u&uploads=";
    let http = ScriptedHttp::default()
        .answering(
            Method::Get,
            format!("{NOTES}?{first}"),
            listed(&named.concat()),
        )
        .answering(
            Method::Delete,
            format!("{NOTES}/ours/a?uploadId=u"),
            answer(204, ""),
        )
        .answering(Method::Get, format!("{NOTES}?{next}"), listed(""));
    let http = Arc::new(http);
    let objects = S3Objects::new(&bucket(), keys(), Arc::clone(&http), clock()).unwrap();
    let before = SystemTime::try_from(clock().now()).unwrap();
    let before = before.checked_sub(Duration::from_hours(1)).unwrap();
    let files = S3Files::new(objects).sweeping_below(&Below::new("ours").unwrap());
    let swept = answered(files.sweep(before, 9)).unwrap();
    assert_eq!(swept, Ok(1));
    http.finish().unwrap();
}

#[test]
fn a_file_opened_is_asked_for_a_piece_at_a_time_by_its_tag() {
    const PIECE: usize = 1_048_576;
    let tag = ("ETag", "\"v1\"");
    let whole = PIECE + 3;
    let put = ("Last-Modified", "Mon, 14 Dec 2026 12:00:00 GMT");
    let length = whole.to_string();
    let told = received(200, &[("Content-Length", &length), tag, put], "");
    let first = ("Content-Range", "bytes 0-1048575/1048579");
    let last = ("Content-Range", "bytes 1048576-1048578/1048579");
    let http = ScriptedHttp::default()
        .answering(Method::Head, KEPT, told)
        .answering(
            Method::Get,
            KEPT,
            received(206, &[tag, first], vec![7; PIECE]),
        )
        .answering(
            Method::Get,
            KEPT,
            received(206, &[tag, last], b"end".to_vec()),
        )
        .answering(Method::Get, KEPT, answer(412, ""))
        .answering(Method::Get, KEPT, answer(500, ""));
    let http = Arc::new(http);
    let objects = S3Objects::new(&bucket(), keys(), Arc::clone(&http), clock()).unwrap();
    let files = S3Files::new(objects);
    let mut file = answered(files.open(&path())).unwrap().unwrap().unwrap();
    let version = file.version_erased();
    assert_eq!((version.length, version.tag.as_str()), (1_048_579, tag.1));
    assert_eq!(version.modified, SystemTime::try_from(clock().now()).ok());
    let mut read = |first| answered(file.read_boxed(first, u64::MAX)).unwrap();
    assert_eq!(read(0).unwrap().len(), PIECE);
    assert_eq!(read(1_048_576), Ok(b"end".to_vec()));
    let reason = |refused: Result<_, FilesError>| refused.unwrap_err().reason();
    assert_eq!(reason(read(0)), FilesErrorKind::Changed);
    assert_eq!(reason(read(0)), FilesErrorKind::Unavailable);
    http.finish().unwrap();
    let header = |at: usize, name| {
        let sent: &lunarlight_http::Request = &http.sent()[at];
        sent.headers.get(name).unwrap().expose().to_string()
    };
    assert_eq!(header(1, "Range"), "bytes=0-1048575");
    assert_eq!(header(2, "Range"), "bytes=1048576-1048578");
    assert_eq!(header(2, "If-Match"), tag.1);
}

#[test]
fn an_object_of_no_tag_is_not_opened_and_no_piece_lies_past_what_is_counted() {
    let length = [("Content-Length", "3")];
    let http = ScriptedHttp::default().answering(Method::Head, KEPT, received(200, &length, ""));
    let objects = S3Objects::new(&bucket(), keys(), &http, clock()).unwrap();
    let untagged = answered(objects.stored("state/kept.json")).unwrap();
    assert_eq!(untagged.unwrap_err().reason(), FilesErrorKind::Refused);
    let past = answered(objects.get_piece("a", "\"v1\"", u64::MAX, 2)).unwrap();
    assert_eq!(past.unwrap_err().detail(), "no object holds those bytes");
    http.finish().unwrap();
}
