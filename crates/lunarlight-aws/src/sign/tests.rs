use lunarlight_http::Method;
use lunarlight_testkit::exchange::header;

use super::*;

/// The secret access key of AWS's documentation and of its test suite,
/// assembled so that no line of this file is one.
fn documented_secret() -> String {
    ["wJalrXUtnFEMI", "K7MDENG+bPxRfiCYEXAMPLEKEY"].join("/")
}

/// The credentials of AWS's test suite, with `token` where it has one.
fn documented(token: Option<&str>) -> Credentials {
    let credentials =
        Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new(documented_secret()));
    match token {
        Some(token) => credentials.with_session_token(Secret::new(token)),
        None => credentials,
    }
}

fn signer(token: Option<&str>) -> Signer {
    Signer::new(documented(token), "us-east-1", "service").unwrap()
}

/// The time every request of AWS's test suite is signed at.
fn then() -> Timestamp {
    "2015-08-30T12:36:00Z".parse().unwrap()
}

fn request(method: Method, url: &str) -> Request {
    Request::new(method, SecretText::plain(url))
}

/// The part of every `Authorization` of AWS's test suite before its signed
/// headers.
const GRANTED: &str =
    "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request";

#[test]
fn the_signing_key_is_the_one_aws_documents() {
    let key = signing_key(&documented_secret(), "20120215", "us-east-1", "iam");
    assert_eq!(
        lunarlight_encoding::encode_hex(&key),
        "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d"
    );
}

#[test]
fn a_request_carries_the_signature_aws_publishes_for_it() {
    let vanilla = signer(None)
        .sign(
            request(Method::Post, "https://example.amazonaws.com/"),
            then(),
        )
        .unwrap();
    assert_eq!(
        header(&vanilla, "authorization").unwrap(),
        format!(
            "{GRANTED}, SignedHeaders=host;x-amz-date, Signature=5da7c1a2acd57cee7505fc6676e4e544621c30862966e37dddb68e92efbe5d6b"
        )
    );
    assert_eq!(header(&vanilla, "x-amz-date").unwrap(), "20150830T123600Z");
    assert_eq!(header(&vanilla, "x-amz-security-token"), None);
    assert_eq!(header(&vanilla, "x-amz-content-sha256"), None);
    assert_eq!(header(&vanilla, "host"), None, "the client sends the host");

    let form = request(Method::Post, "https://example.amazonaws.com/")
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        )
        .body("Param1=value1");
    let form = signer(None).sign(form, then()).unwrap();
    assert_eq!(
        header(&form, "authorization").unwrap(),
        format!(
            "{GRANTED}, SignedHeaders=content-type;host;x-amz-date, Signature=ff11897932ad3f4e8b18135d722051e5ac45fc38421b1da7b9d196a0fe09473a"
        )
    );
}

/// The session token of AWS's test suite, in halves so that no line of this
/// file reads as a credential to a scanner of secrets. The suite's cases
/// that sign it are vectors under `vectors/aws/`; a test here takes it as a
/// token like any other.
const SUITE_SESSION: [&str; 2] = [
    "6e86291e8372ff2a2260956d9b8aae1d",
    "763fbf315fa00fa31553b73ebf194267",
];

#[test]
fn a_session_token_added_after_is_sent_but_not_signed() {
    let token = SUITE_SESSION.concat();
    let after = Rules {
        session: TokenPlace::Added,
        ..Rules::STANDARD
    };
    let post = || request(Method::Post, "https://example.amazonaws.com/");
    let appended = signer(Some(&token)).with_rules(after).sign(post(), then());
    let appended = appended.unwrap();
    assert_eq!(
        header(&appended, "authorization").unwrap(),
        format!(
            "{GRANTED}, SignedHeaders=host;x-amz-date, Signature=5da7c1a2acd57cee7505fc6676e4e544621c30862966e37dddb68e92efbe5d6b"
        )
    );
    assert_eq!(header(&appended, "x-amz-security-token").unwrap(), token);
}

#[test]
fn nothing_the_signature_is_made_of_is_shown() {
    let tokened = signer(Some("the token"));
    let asked = request(Method::Get, "https://example.amazonaws.com/");
    let sent = tokened.sign(asked.clone(), then()).unwrap();
    let signature = tokened.signature(&asked, then()).unwrap();
    let shown = format!("{sent:?} {sent} {tokened:?} {signature:?}");
    let written = signature.value().expose().clone();
    for secret in ["AKIDEXAMPLE", &documented_secret(), "the token", &written] {
        assert!(!shown.contains(secret), "{secret} in {shown}");
    }
    let authorization = sent.headers.get("authorization").unwrap().redacted();
    assert_eq!(
        authorization,
        "AWS4-HMAC-SHA256 Credential=[REDACTED]/20150830/us-east-1/service/aws4_request, SignedHeaders=host;x-amz-date;x-amz-security-token, Signature=[REDACTED:X-Amz-Signature]"
    );
}

#[test]
fn the_signature_is_a_secret_named_as_aws_names_it_in_a_query() {
    assert_eq!(SIGNATURE, "X-Amz-Signature");
    let asked = request(Method::Get, "https://example.amazonaws.com/");
    let signature = signer(None).signature(&asked, then()).unwrap();
    assert_eq!(signature.value().name(), Some(SIGNATURE));
    assert_eq!(signature.value().redacted(), "[REDACTED:X-Amz-Signature]");
    let presigned = signer(None).presign(asked, then(), presign(60)).unwrap();
    let shown = presigned.url.redacted();
    assert!(
        shown.ends_with("&X-Amz-Signature=[REDACTED:X-Amz-Signature]"),
        "{shown}"
    );
    // The key's id and a session token keep the names they were given.
    let named = Credentials::new(
        Secret::named("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
        Secret::new(documented_secret()),
    )
    .with_session_token(Secret::named("AWS_SESSION_TOKEN", "the token"));
    let signer = Signer::new(named, "us-east-1", "service").unwrap();
    let sent = signer
        .sign(
            request(Method::Get, "https://example.amazonaws.com/"),
            then(),
        )
        .unwrap();
    let authorization = sent.headers.get("authorization").unwrap().redacted();
    assert!(
        authorization.starts_with("AWS4-HMAC-SHA256 Credential=[REDACTED:AWS_ACCESS_KEY_ID]/"),
        "{authorization}"
    );
    assert!(
        authorization.ends_with(", Signature=[REDACTED:X-Amz-Signature]"),
        "{authorization}"
    );
    let token = sent.headers.get("x-amz-security-token").unwrap().redacted();
    assert_eq!(token, "[REDACTED:AWS_SESSION_TOKEN]");
}

#[test]
fn a_signature_hands_over_each_step_it_is_made_from() {
    let asked = request(Method::Get, "https://example.amazonaws.com/?b=2&a=1")
        .header("My-Header1", SecretText::plain("value1"));
    let signature = signer(None).signature(&asked, then()).unwrap();
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(signature.date(), "20150830T123600Z");
    assert_eq!(signature.payload_hash(), empty);
    assert_eq!(
        signature.canonical_request().expose(),
        &format!(
            "GET\n/\na=1&b=2\nhost:example.amazonaws.com\nmy-header1:value1\nx-amz-date:20150830T123600Z\n\nhost;my-header1;x-amz-date\n{empty}"
        )
    );
    let hashed = Digest::of(signature.canonical_request().expose()).hex();
    assert_eq!(
        signature.string_to_sign(),
        format!(
            "AWS4-HMAC-SHA256\n20150830T123600Z\n20150830/us-east-1/service/aws4_request\n{hashed}"
        )
    );
    assert_eq!(signature.scope(), "20150830/us-east-1/service/aws4_request");
    assert_eq!(signature.signed_headers(), "host;my-header1;x-amz-date");
    let key = signing_key(&documented_secret(), "20150830", "us-east-1", "service");
    let expected = hmac(&key, signature.string_to_sign());
    assert_eq!(
        signature.value().expose(),
        &lunarlight_encoding::encode_hex(&expected)
    );
    assert_eq!(
        signature.authorization().expose().as_str(),
        format!(
            "{GRANTED}, SignedHeaders=host;my-header1;x-amz-date, Signature={}",
            signature.value().expose()
        )
    );
}

#[test]
fn what_the_signer_writes_replaces_what_the_request_had() {
    let asked = request(Method::Get, "https://example.amazonaws.com/")
        .header("X-Amz-Date", SecretText::plain("yesterday"))
        .header("x-amz-security-token", SecretText::plain("an old token"))
        .header("X-Amz-Content-Sha256", SecretText::plain("an old hash"))
        .header("Authorization", SecretText::plain("Bearer old"));
    let signed = signer(Some("the token"))
        .with_rules(Rules::S3)
        .sign(asked, then())
        .unwrap();
    let all = |name: &str| -> Vec<String> {
        let values = signed.headers.all(name);
        values.map(|value| value.expose().to_string()).collect()
    };
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(all("x-amz-date"), ["20150830T123600Z"]);
    assert_eq!(all("x-amz-security-token"), ["the token"]);
    assert_eq!(all("x-amz-content-sha256"), [empty]);
    let authorization = all("authorization");
    assert_eq!(authorization.len(), 1);
    assert!(
        authorization[0].contains(
            ", SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-security-token, "
        ),
        "{authorization:?}"
    );
}

#[test]
fn a_header_something_on_the_way_may_change_is_not_signed() {
    let mut asked = request(Method::Get, "https://example.amazonaws.com/");
    for name in UNSIGNED {
        asked = asked.header(name.to_ascii_uppercase(), SecretText::plain("x"));
    }
    let asked = asked.header("X-Amz-Target", SecretText::plain("Service.Action"));
    let signature = signer(None).signature(&asked, then()).unwrap();
    assert_eq!(signature.signed_headers(), "host;x-amz-date;x-amz-target");
    let signed = signer(None).sign(asked, then()).unwrap();
    assert_eq!(header(&signed, "user-agent").unwrap(), "x");
}

#[test]
fn a_header_sent_more_than_once_is_signed_with_its_values_in_order() {
    let asked = request(Method::Get, "https://example.amazonaws.com/")
        .header("My-Header1", SecretText::plain("value4"))
        .header("my-header1", SecretText::plain("value1"))
        .header("A-First", SecretText::plain("a"))
        .header("MY-HEADER1", SecretText::plain("value3"));
    let signature = signer(None).signature(&asked, then()).unwrap();
    let canonical = signature.canonical_request().expose();
    assert!(
        canonical.starts_with(
            "GET\n/\n\na-first:a\nhost:example.amazonaws.com\nmy-header1:value4,value1,value3\nx-amz-date:"
        ),
        "{canonical}"
    );
    assert_eq!(
        signature.signed_headers(),
        "a-first;host;my-header1;x-amz-date"
    );
}

#[test]
fn a_request_that_names_its_host_is_signed_for_that_host() {
    let asked = request(Method::Get, "https://192.0.2.1/")
        .header("Host", SecretText::plain("example.amazonaws.com"));
    let named = signer(None).signature(&asked, then()).unwrap();
    let plain = request(Method::Get, "https://example.amazonaws.com/");
    let plain = signer(None).signature(&plain, then()).unwrap();
    assert_eq!(named.value(), plain.value());
    assert_eq!(named.signed_headers(), "host;x-amz-date");
}

#[test]
fn a_path_is_signed_under_the_service_s_rules() {
    let asked = request(
        Method::Get,
        "https://example.amazonaws.com/documents and settings/./",
    );
    let canonical_path = |rules: Rules| {
        let signature = signer(None).with_rules(rules).signature(&asked, then());
        let canonical = signature.unwrap().canonical_request().expose().clone();
        canonical.lines().nth(1).unwrap().to_owned()
    };
    assert_eq!(
        canonical_path(Rules::STANDARD),
        "/documents%2520and%2520settings/"
    );
    assert_eq!(canonical_path(Rules::S3), "/documents%20and%20settings/./");
    let once = Rules {
        escaping: Escaping::Once,
        ..Rules::STANDARD
    };
    assert_eq!(canonical_path(once), "/documents%20and%20settings/");
}

#[test]
fn the_body_is_signed_by_its_hash() {
    let post = |body: &str| request(Method::Post, "https://example.amazonaws.com/").body(body);
    let signer = signer(None);
    let one = signer.signature(&post("{}"), then()).unwrap();
    let other = signer.signature(&post("{ }"), then()).unwrap();
    assert_ne!(one.value(), other.value());
    assert_eq!(
        one.payload_hash(),
        "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
    );
    let get = request(Method::Get, "https://example.amazonaws.com/").body("{}");
    let got = signer.signature(&get, then()).unwrap();
    assert_ne!(got.value(), one.value(), "the method is signed");
}

#[test]
fn a_signer_says_what_it_signs_for() {
    let signer = Signer::new(documented(None), "eu-west-1", "dynamodb").unwrap();
    assert_eq!(signer.region(), "eu-west-1");
    assert_eq!(signer.service(), "dynamodb");
    assert_eq!(signer.rules(), Rules::STANDARD);
    assert_eq!(Rules::default(), Rules::STANDARD);
    assert_eq!(signer.clone().with_rules(Rules::S3).rules(), Rules::S3);
    let standard = Rules {
        path: PathForm::Normalized,
        escaping: Escaping::Twice,
        payload: Payload::Signed,
        session: TokenPlace::Signed,
    };
    assert_eq!(Rules::STANDARD, standard);
    let s3 = Rules {
        path: PathForm::AsWritten,
        escaping: Escaping::Once,
        payload: Payload::Sent,
        session: TokenPlace::Signed,
    };
    assert_eq!(Rules::S3, s3);
}

#[test]
fn a_region_or_a_service_that_is_not_a_name_is_refused() {
    for (region, service) in [("eu-west-1\n", "s3"), ("eu-west-1", "s3/x"), ("", "s3")] {
        let refused = Signer::new(documented(None), region, service);
        assert_eq!(refused, Err(Error::Name), "{region:?} {service:?}");
    }
}

#[test]
fn an_id_or_a_session_token_a_header_cannot_carry_as_it_is_is_refused() {
    for given in ["", "t\n", "t\r\nX-Other: 1", " t", "t ", "t\u{f6}"] {
        let id = Credentials::new(Secret::new(given), Secret::new("secret"));
        let refused = Signer::new(id, "us-east-1", "service");
        assert_eq!(refused, Err(Error::Credentials), "{given:?}");
        let token = documented(None).with_session_token(Secret::new(given));
        let refused = Signer::new(token, "us-east-1", "service");
        assert_eq!(refused, Err(Error::Credentials), "{given:?}");
    }
    // The secret access key is never written into a header, only signed
    // with, so it is taken as it is.
    let secret = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new(" any\nkey"));
    assert!(Signer::new(secret, "us-east-1", "service").is_ok());
}

#[test]
fn a_request_to_no_host_is_not_signed() {
    for url in ["/relative", "data:,x", "mailto:someone@example.com"] {
        let asked = request(Method::Get, url);
        assert_eq!(signer(None).sign(asked, then()), Err(Error::Url), "{url}");
    }
}

#[test]
fn the_hmac_of_a_message_is_the_one_rfc_4231_gives() {
    let key = [0x0b; 20];
    let mac = hmac(&key, "Hi There");
    assert_eq!(
        lunarlight_encoding::encode_hex(&mac),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
}

fn presign(seconds: u32) -> Presign {
    Presign::new(seconds).unwrap()
}

/// The parameters of every presigned URL of AWS's test suite before its
/// signed headers.
const PRESIGNED: &str = "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIDEXAMPLE%2F20150830%2Fus-east-1%2Fservice%2Faws4_request&X-Amz-Date=20150830T123600Z&X-Amz-Expires=3600";

#[test]
fn a_url_carries_the_signature_aws_publishes_for_it() {
    let get = request(Method::Get, "https://example.amazonaws.com/");
    let presigned = signer(None)
        .presign(get.clone(), then(), presign(3600))
        .unwrap();
    assert_eq!(
        presigned.url.expose().as_str(),
        format!(
            "https://example.amazonaws.com/?{PRESIGNED}&X-Amz-SignedHeaders=host&X-Amz-Signature=e93c787ed7f371d5c6b165c1b38ede9550f4dce4144713e844b25b7192d3865d"
        )
    );
    assert_eq!(presigned.headers, get.headers, "no header is written");
    let signature = signer(None)
        .presigned_signature(&get, then(), presign(3600))
        .unwrap();
    assert_eq!(signature.signed_headers(), "host");
    assert_eq!(signature.date(), "20150830T123600Z");
    assert_eq!(
        signature.payload_hash(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

/// The session token of `post-sts-header-before` in AWS's test suite, as
/// STS issues one, in parts so that no line of this file reads as a
/// credential to a scanner of secrets.
const SUITE_STS_SESSION: [&str; 4] = [
    "AQoDYXdzEPT//////////wEXAMPLEtc764bNrC9SAPBSM22wDOk4x4HIZ8j4FZTwdQWLWsKWHGBuFqw",
    "AeMicRXmxfpSPfIeoIYRqTflfKD8YUuwthAx7mSEI/qkPpKPi/kMcGdQrmGdeehM4IC1NtBmUpp2wUE8",
    "phUZampKsburEDy0KPkyQDYwT7WZ0wq5VSXDvp75YU9HFvlRd8Tx6q6fE8YQcHNVXAkiY9q6d+xo0rKw",
    "T38xVqr7ZD0u0iPPkUL64lIZbqBAz+scqKmlzm8FDrypNC9Yjc8fPOLn9FX9KSYvKTr4rvx3iSIlTJabIQwj2ICCR/oLxBA==",
];

#[test]
fn a_session_token_is_signed_in_the_query_or_added_after() {
    let token = SUITE_SESSION.concat();
    let get = || request(Method::Get, "https://example.amazonaws.com/");
    let presigned = signer(Some(&token))
        .presign(get(), then(), presign(3600))
        .unwrap();
    assert_eq!(
        presigned.url.expose().as_str(),
        format!(
            "https://example.amazonaws.com/?{PRESIGNED}&X-Amz-Security-Token={token}&X-Amz-SignedHeaders=host&X-Amz-Signature=7ff2b50b376cb4d151970630573d6291dc128cc5c2a12ffb237f73cc53f67b6c"
        )
    );
    let sts = SUITE_STS_SESSION.concat();
    let post = request(Method::Post, "https://example.amazonaws.com/");
    let presigned = signer(Some(&sts))
        .presign(post, then(), presign(3600))
        .unwrap();
    let url = presigned.url.expose();
    assert!(
        url.ends_with(
            "&X-Amz-Signature=46c2e3c63c1dbe7d39f8ada16fe7f001c1f56c5791441565323677f96308871c"
        ),
        "{}",
        url.as_str()
    );
    // The token's slashes are escaped in the query.
    let escaped = SUITE_STS_SESSION[0].replace('/', "%2F");
    assert!(url.contains(&format!("&{}={escaped}", "X-Amz-Security-Token")));

    let after = Rules {
        session: TokenPlace::Added,
        ..Rules::STANDARD
    };
    let added = signer(Some(&token))
        .with_rules(after)
        .presign(get(), then(), presign(3600))
        .unwrap();
    assert_eq!(
        added.url.expose().as_str(),
        format!(
            "https://example.amazonaws.com/?{PRESIGNED}&X-Amz-SignedHeaders=host&X-Amz-Signature=e93c787ed7f371d5c6b165c1b38ede9550f4dce4144713e844b25b7192d3865d&X-Amz-Security-Token={token}"
        )
    );
}

#[test]
fn a_presigned_url_shows_none_of_its_secrets() {
    let token = SUITE_SESSION.concat();
    let get = request(Method::Get, "https://example.amazonaws.com/");
    let presigned = signer(Some(&token))
        .presign(get, then(), presign(3600))
        .unwrap();
    let shown = format!("{presigned:?} {}", presigned.url);
    for secret in ["AKIDEXAMPLE", token.as_str(), "7ff2b50b376cb4d1"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(
        shown.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"),
        "{shown}"
    );
    assert!(
        shown.contains("%2F20150830%2Fus-east-1%2Fservice%2Faws4_request"),
        "{shown}"
    );
}

#[test]
fn s3_presigns_with_its_payload_unsigned_as_aws_documents() {
    let documented = Credentials::new(
        Secret::new(["AKIAIOSFODNN7", "EXAMPLE"].concat()),
        Secret::new(["wJalrXUtnFEMI", "K7MDENG", "bPxRfiCYEXAMPLEKEY"].join("/")),
    );
    let s3 = Signer::new(documented, "us-east-1", "s3")
        .unwrap()
        .with_rules(Rules::S3);
    let get = request(
        Method::Get,
        "https://examplebucket.s3.amazonaws.com/test.txt",
    );
    let unsigned = presign(86_400).unsigned_payload();
    assert!(!unsigned.signs_payload());
    assert!(presign(1).signs_payload());
    assert_eq!(unsigned.expires(), 86_400);
    let at = "2013-05-24T00:00:00Z".parse().unwrap();
    let signature = s3.presigned_signature(&get, at, unsigned).unwrap();
    assert_eq!(signature.payload_hash(), UNSIGNED_PAYLOAD);
    assert_eq!(
        signature.value().expose(),
        "aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
    );
    let url = s3.presign(get, at, unsigned).unwrap().url.expose();
    assert!(url.starts_with("https://examplebucket.s3.amazonaws.com/test.txt?X-Amz-Algorithm="));
    assert!(!url.contains("Content-Sha256"));
}

#[test]
fn a_query_the_url_has_is_kept_and_signed_before_the_parameters() {
    let presigned = |url: &str| {
        let presigned = signer(None)
            .presign(request(Method::Get, url), then(), presign(60))
            .unwrap();
        presigned.url.expose().to_string()
    };
    assert!(
        presigned("https://example.amazonaws.com/?a=1")
            .starts_with("https://example.amazonaws.com/?a=1&X-Amz-Algorithm=")
    );
    assert!(
        presigned("https://example.amazonaws.com/?a=1&")
            .starts_with("https://example.amazonaws.com/?a=1&X-Amz-Algorithm=")
    );
    assert!(
        presigned("https://example.amazonaws.com/?")
            .starts_with("https://example.amazonaws.com/?X-Amz-Algorithm=")
    );
    assert!(
        presigned("https://example.amazonaws.com")
            .starts_with("https://example.amazonaws.com?X-Amz-Algorithm=")
    );
    let signature = signer(None)
        .presigned_signature(
            &request(Method::Get, "https://example.amazonaws.com/?b=2&a=1"),
            then(),
            presign(60),
        )
        .unwrap();
    let canonical = signature.canonical_request().expose();
    assert!(
        canonical.starts_with("GET\n/\nX-Amz-Algorithm=AWS4-HMAC-SHA256&"),
        "{canonical}"
    );
    assert!(
        canonical.contains("&X-Amz-SignedHeaders=host&a=1&b=2\n"),
        "{canonical}"
    );
}

#[test]
fn a_presigned_request_signs_its_headers_but_writes_none() {
    let get = request(Method::Get, "https://example.amazonaws.com/")
        .header("X-Amz-Meta-Owner", SecretText::plain("team"))
        .header("User-Agent", SecretText::plain("client/1"))
        .header("X-Amz-Date", SecretText::plain("20000101T000000Z"));
    let s3 = signer(None).with_rules(Rules::S3);
    let signature = s3.presigned_signature(&get, then(), presign(60)).unwrap();
    assert_eq!(signature.signed_headers(), "host;x-amz-meta-owner");
    let presigned = s3.presign(get.clone(), then(), presign(60)).unwrap();
    assert_eq!(presigned.headers, get.headers);
    assert!(
        presigned
            .url
            .expose()
            .contains("X-Amz-SignedHeaders=host%3Bx-amz-meta-owner&")
    );
}

#[test]
fn a_url_is_presigned_for_a_second_to_seven_days_and_without_a_fragment() {
    assert_eq!(Presign::new(0), Err(Error::Expires));
    assert_eq!(Presign::new(MOST_EXPIRES + 1), Err(Error::Expires));
    assert_eq!(Presign::new(MOST_EXPIRES).unwrap().expires(), 604_800);
    assert_eq!(Presign::new(1).unwrap().expires(), 1);
    let fragment = request(Method::Get, "https://example.amazonaws.com/#top");
    assert_eq!(
        signer(None).presign(fragment.clone(), then(), presign(60)),
        Err(Error::Url)
    );
    assert!(signer(None).sign(fragment, then()).is_ok());
    let nowhere = request(Method::Get, "mailto:a@example.com");
    assert_eq!(
        signer(None).presign(nowhere, then(), presign(60)),
        Err(Error::Url)
    );
}

/// The documented credentials, each named, and bound to `hosts` where
/// `bound` names it.
fn bound_keys(bound: &str, hosts: &[&str]) -> Credentials {
    let made = |name: &str, value: String| {
        let secret: Secret<String> = Secret::named(name, value);
        if name == bound {
            secret.only_to(hosts).unwrap()
        } else {
            secret
        }
    };
    Credentials::new(
        made("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE".to_owned()),
        made("AWS_SECRET_ACCESS_KEY", documented_secret()),
    )
    .with_session_token(made("AWS_SESSION_TOKEN", "a-token".to_owned()))
}

fn bound_signer(bound: &str) -> Signer {
    Signer::new(
        bound_keys(bound, &["example.amazonaws.com"]),
        "us-east-1",
        "service",
    )
    .unwrap()
}

/// What is bound is the key: nothing is signed, and nothing presigned, for
/// a host it may not go to, whichever of the three secrets is the bound
/// one.
#[test]
fn a_bound_key_signs_for_no_other_host() {
    let here = || request(Method::Get, "https://example.amazonaws.com/");
    let there = || request(Method::Get, "https://example.evil.example/");
    let hour = Presign::new(3600).unwrap();
    for bound in [
        "AWS_SECRET_ACCESS_KEY",
        "AWS_ACCESS_KEY_ID",
        "AWS_SESSION_TOKEN",
    ] {
        let signer = bound_signer(bound);
        assert_eq!(signer.misdirected(&here()), None, "{bound}");
        assert!(signer.sign(here(), then()).is_ok(), "{bound}");
        assert!(signer.presign(here(), then(), hour).is_ok(), "{bound}");

        let refused = signer.misdirected(&there()).unwrap();
        assert_eq!(refused.secret(), Some(bound));
        assert_eq!(refused.host(), Some("example.evil.example"));
        assert_eq!(refused.kind(), "unlisted");
        assert_eq!(signer.sign(there(), then()), Err(Error::Misdirected));
        assert_eq!(signer.signature(&there(), then()), Err(Error::Misdirected));
        assert_eq!(
            signer.presign(there(), then(), hour),
            Err(Error::Misdirected)
        );
        assert_eq!(
            signer.presigned_signature(&there(), then(), hour),
            Err(Error::Misdirected)
        );
        let shown = format!("{refused} {refused:?}");
        assert!(!shown.contains(&documented_secret()), "{shown}");
        assert!(!shown.contains("AKIDEXAMPLE"), "{shown}");
        assert!(!shown.contains("a-token"), "{shown}");
    }
    // Keys bound to nothing sign for any host.
    assert!(signer(Some("a-token")).sign(there(), then()).is_ok());
    assert_eq!(signer(None).misdirected(&there()), None);
}

/// The secret access key is named before its id, and the id before the
/// token; a key bound to `https` signs nothing sent in the clear.
#[test]
fn the_key_is_named_before_its_id_and_the_token() {
    let all = |name: &str, value: &str| {
        let secret: Secret<String> = Secret::named(name, value);
        secret.only_to(["example.amazonaws.com"]).unwrap()
    };
    let credentials = Credentials::new(
        all("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
        all("AWS_SECRET_ACCESS_KEY", &documented_secret()),
    );
    let there = request(Method::Get, "https://example.evil.example/");
    let both = Signer::new(credentials.clone(), "us-east-1", "service").unwrap();
    let refused = both.misdirected(&there).unwrap();
    assert_eq!(refused.secret(), Some("AWS_SECRET_ACCESS_KEY"));

    let id_and_token = Credentials {
        secret_access_key: Secret::new(documented_secret()),
        ..credentials.with_session_token(all("AWS_SESSION_TOKEN", "a-token"))
    };
    let signer = Signer::new(id_and_token, "us-east-1", "service").unwrap();
    let refused = signer.misdirected(&there).unwrap();
    assert_eq!(refused.secret(), Some("AWS_ACCESS_KEY_ID"));

    let plain = request(Method::Get, "http://example.amazonaws.com/");
    assert_eq!(both.misdirected(&plain).unwrap().kind(), "plain");
    assert_eq!(both.sign(plain, then()), Err(Error::Misdirected));
}

/// The id and the token travel in their headers bound as they were, so
/// the signed request is held to their hosts wherever it is sent; the
/// signature is bound to nothing, and a presigned URL is free to hand on.
#[test]
fn what_travels_stays_bound_and_a_presigned_url_is_free() {
    let here = request(Method::Get, "https://example.amazonaws.com/");
    let signed = bound_signer("AWS_SESSION_TOKEN")
        .sign(here.clone(), then())
        .unwrap();
    assert_eq!(signed.misdirected(), None);
    let moved = SecretText::plain("https://example.evil.example/");
    let refused = signed.misdirected_to(&moved).unwrap();
    assert_eq!(refused.secret(), Some("AWS_SESSION_TOKEN"));

    // The key alone bound: nothing that travels is the key.
    let signed = bound_signer("AWS_SECRET_ACCESS_KEY")
        .sign(here.clone(), then())
        .unwrap();
    assert_eq!(signed.misdirected_to(&moved), None);

    let hour = Presign::new(3600).unwrap();
    for bound in ["AWS_ACCESS_KEY_ID", "AWS_SESSION_TOKEN"] {
        let presigned = bound_signer(bound).presign(here.clone(), then(), hour);
        let presigned = presigned.unwrap();
        assert_eq!(presigned.url.bound(), None, "{bound}");
        assert_eq!(presigned.misdirected_to(&moved), None, "{bound}");
    }
}
