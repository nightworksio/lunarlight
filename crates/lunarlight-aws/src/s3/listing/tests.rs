use lunarlight_http::Headers;
use lunarlight_secret::Secret;

use super::*;
use crate::endpoint::Endpoint;
use crate::s3::SERVICE;
use crate::{Credentials, Rules, Signer};

fn bucket() -> Bucket {
    let endpoint = Endpoint::regional(SERVICE, "eu-west-1").unwrap();
    Bucket::new("notes", &endpoint).unwrap()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

/// S3's answer that names `inside`, and says whether it holds more.
fn result(truncated: &str, inside: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ListBucketResult \
         xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>notes</Name><Prefix>a/</Prefix>\
         <KeyCount>2</KeyCount><MaxKeys>1000</MaxKeys><Delimiter>%2F</Delimiter>\
         <EncodingType>url</EncodingType><IsTruncated>{truncated}</IsTruncated>{inside}\
         </ListBucketResult>"
    )
}

/// An object as S3 names one in a listing.
fn contents(key: &str) -> String {
    format!(
        "<Contents><Key>{key}</Key><LastModified>2026-12-14T12:00:00.000Z</LastModified>\
         <ETag>&quot;9a0364b9e99bb480dd25e1f0284c8555&quot;</ETag><Size>4</Size>\
         <StorageClass>STANDARD</StorageClass></Contents>"
    )
}

fn rolled(prefix: &str) -> String {
    format!("<CommonPrefixes><Prefix>{prefix}</Prefix></CommonPrefixes>")
}

/// What `body` names: its keys, its prefixes, and where to ask on.
fn names(body: &str) -> (Vec<String>, Vec<String>, Option<String>) {
    listed(&answer(200, body)).unwrap().into_parts()
}

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

const AT: &str = "https://s3.eu-west-1.amazonaws.com/notes";

#[test]
fn a_listing_is_asked_for_by_its_prefix_in_the_order_its_names_are_signed_in() {
    let bucket = bucket();
    let alone = bucket.list("a/", "", false).unwrap();
    assert_eq!(
        alone.url.expose().as_str(),
        format!("{AT}?delimiter=%2F&encoding-type=url&list-type=2&max-keys=1000&prefix=a%2F")
    );
    assert_eq!(alone.method, Method::Get);
    assert_eq!(alone.most, Some(MOST_LISTING_BYTES));
    assert_eq!(alone.body, b"");
    assert_eq!(alone.unsendable(), None);
    let deep = bucket.list("", "", true).unwrap();
    assert_eq!(
        deep.url.expose().as_str(),
        format!("{AT}?encoding-type=url&list-type=2&max-keys=1000&prefix=")
    );
    let after = bucket.list("a b/", "a b/c+\u{10ffff}", true).unwrap();
    assert_eq!(
        after.url.expose().as_str(),
        format!(
            "{AT}?encoding-type=url&list-type=2&max-keys=1000&prefix=a%20b%2F&start-after=a%20b%\
             2Fc%2B%F4%8F%BF%BF"
        )
    );
    // What would end a value or begin another name is escaped.
    let apart = bucket.list("a&b=c#d?", "", false).unwrap();
    assert!(
        apart.url.expose().ends_with("&prefix=a%26b%3Dc%23d%3F"),
        "{:?}",
        apart.url.expose()
    );
}

#[test]
fn a_listing_is_asked_for_by_no_more_than_a_key_holds() {
    let bucket = bucket();
    assert_eq!(MOST_AFTER_BYTES, MOST_KEY_BYTES + 4);
    let prefix = "k".repeat(MOST_KEY_BYTES);
    let after = "k".repeat(MOST_AFTER_BYTES);
    assert!(bucket.list(&prefix, &after, true).is_ok());
    let longer = format!("{prefix}k");
    let refused = bucket.list(&longer, "", true).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Key);
    let later = format!("{after}k");
    let refused = bucket.list("", &later, false).unwrap_err();
    assert_eq!(refused.reason(), S3Kind::Key);
}

#[test]
fn a_listing_is_signed_as_s3_reads_one() {
    let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
    let signer = Signer::new(keys, "eu-west-1", SERVICE)
        .unwrap()
        .with_rules(Rules::S3);
    let list = bucket().list("a b/", "a b/c", false).unwrap();
    let sent = signer
        .sign(list, "2026-12-14T12:00:00Z".parse().unwrap())
        .unwrap();
    assert!(sent.headers.get("x-amz-content-sha256").is_some());
    let shown = format!("{sent:?}");
    assert!(!shown.contains("AKIDEXAMPLE"), "{shown}");
}

#[test]
fn an_answer_names_its_keys_and_its_prefixes_and_where_to_ask_on() {
    let whole = result(
        "false",
        &format!("{}{}{}", contents("a/b"), contents("a/d"), rolled("a/c/")),
    );
    assert_eq!(
        names(&whole),
        (texts(&["a/b", "a/d"]), texts(&["a/c/"]), None)
    );
    let read = listed(&answer(200, &whole)).unwrap();
    assert_eq!(read.keys(), ["a/b", "a/d"]);
    assert_eq!(read.prefixes(), ["a/c/"]);
    assert_eq!(read.more(), None);
    assert_eq!(names(&result("false", "")), (vec![], vec![], None));

    // Where it holds more, it is asked on after the last it named, a key
    // or a prefix, whichever sorts last.
    let key_last = result("true", &format!("{}{}", contents("a/z"), rolled("a/c/")));
    assert_eq!(names(&key_last).2, Some("a/z".to_owned()));
    assert_eq!(listed(&answer(200, &key_last)).unwrap().more(), Some("a/z"));
    let prefix_last = result("true", &format!("{}{}", contents("a/b"), rolled("a/c/")));
    assert_eq!(names(&prefix_last).2, Some("a/c/".to_owned()));
    let prefix_alone = result("true", &rolled("a/c/"));
    assert_eq!(names(&prefix_alone).2, Some("a/c/".to_owned()));
    let key_alone = result("true", &contents("a/b"));
    assert_eq!(names(&key_alone).2, Some("a/b".to_owned()));
}

#[test]
fn a_name_is_read_as_s3_escapes_it_where_it_says_it_did() {
    let escaped = result(
        "false",
        &format!(
            "{}{}",
            contents("a/b+c%2B%C3%BC%0A%26%3C"),
            rolled("a/d+e%2f")
        ),
    );
    assert_eq!(
        names(&escaped),
        (texts(&["a/b c+\u{fc}\n&<"]), texts(&["a/d e/"]), None)
    );
    // An answer that does not say so wrote each name as it is.
    let unescaped = escaped.replace("<EncodingType>url</EncodingType>", "");
    assert_eq!(
        names(&unescaped),
        (
            texts(&["a/b+c%2B%C3%BC%0A%26%3C"]),
            texts(&["a/d+e%2f"]),
            None
        )
    );
    let another = escaped.replace(">url<", ">base64<");
    assert_eq!(names(&another).0, texts(&["a/b+c%2B%C3%BC%0A%26%3C"]));
}

#[test]
fn an_answer_that_is_no_listing_read_whole_is_refused() {
    let whole = result("false", &contents("a/b"));
    let cut_at = |end: &str| whole.split(end).next().unwrap().to_owned();
    let unreadable = [
        ("nothing", String::new()),
        ("no result", "<Error><Code>Odd</Code></Error>".to_owned()),
        ("a result cut short", cut_at("</ListBucketResult>")),
        (
            "contents cut short",
            cut_at("</Contents>") + "</ListBucketResult>",
        ),
        (
            "a key cut short",
            cut_at("</Key>") + "</Contents></ListBucketResult>",
        ),
        ("no word on more", whole.replace("IsTruncated", "Truncated")),
        ("an odd word on more", result("True", &contents("a/b"))),
        (
            "contents with no key",
            result("false", "<Contents></Contents>"),
        ),
        (
            "a prefix with no name",
            result("false", "<CommonPrefixes></CommonPrefixes>"),
        ),
        ("a reference", result("false", &contents("a&amp;b"))),
        ("an element", result("false", &contents("a<b/>"))),
        (
            "a reference in a prefix",
            result("false", &rolled("a&#47;")),
        ),
        ("an escape cut short", result("false", &contents("a%4"))),
        ("an escape of no digits", result("false", &contents("a%zz"))),
        ("an escape with a sign", result("false", &contents("a%+f"))),
        ("bytes that are no text", result("false", &contents("a%FF"))),
        ("more, and nothing to ask on after", result("true", "")),
    ];
    for (why, body) in unreadable {
        let refused = listed(&answer(200, &body)).unwrap_err();
        assert_eq!(refused.reason(), S3Kind::Listing, "{why}");
        assert_eq!(refused.kind(), "bad_listing");
        assert_eq!(refused.status(), None);
    }
    // A reference in a name is refused though the answer does not say it
    // escaped its names.
    let plain = result("false", &contents("a&amp;b")).replace(">url<", "><");
    assert_eq!(
        listed(&answer(200, &plain)).unwrap_err().reason(),
        S3Kind::Listing
    );
    let bytes = Response::new(200, Headers::new(), vec![0xff, 0xfe]);
    assert_eq!(listed(&bytes).unwrap_err().reason(), S3Kind::Listing);
    let mut bodiless = answer(200, "");
    bodiless.body = None;
    assert_eq!(listed(&bodiless).unwrap_err().reason(), S3Kind::Listing);
    assert_eq!(
        S3Error::new(S3Kind::Listing).to_string(),
        "S3 answered a listing of keys that is not one, or not whole"
    );
}

#[test]
fn a_listing_s3_refused_is_its_refusal() {
    let denied = "<Error><Code>AccessDenied</Code><Message>Access Denied</Message></Error>";
    let refused = listed(&answer(403, denied)).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status(), refused.code()),
        (S3Kind::Refused, Some(403), Some("AccessDenied"))
    );
    // A listing in the body of a refusal is not read.
    let whole = result("false", &contents("a/b"));
    assert_eq!(
        listed(&answer(500, &whole)).unwrap_err().reason(),
        S3Kind::Refused
    );
}

#[test]
fn it_names_as_many_as_s3_does_and_reads_as_much_as_they_take() {
    assert_eq!(MOST_KEYS, 1000);
    assert_eq!(MOST_LISTING_BYTES, 4 << 20);
    // Each byte of a thousand keys at their longest has four to be written
    // in: three where it is escaped, and one for what S3 writes beside.
    assert_eq!(MOST_LISTING_BYTES / (MOST_KEYS * MOST_KEY_BYTES), 4);
}
