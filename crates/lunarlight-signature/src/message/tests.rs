//! RFC 9421's own examples: its test request and response (appendix B.2),
//! the bases it lists for them, and the signatures its test keys made over
//! those bases, checked here with libraries that are no part of the crate.

use hmac::{KeyInit as _, Mac as _};
use jiff::Timestamp;
use lunarlight_encoding::{decode_base64, decode_base64url, encode_base64};

use super::*;

/// The test request's fields.
fn request_headers() -> Headers {
    Headers::received([
        ("Host", "example.com"),
        ("Date", "Tue, 20 Apr 2021 02:07:55 GMT"),
        ("Content-Type", "application/json"),
        (
            "Content-Digest",
            "sha-512=:WZDPaVn/7XgHaAy8pmojAkGWoRx2UFChF41A2svX+TaPm+AbwAgBWnrIiYllu7BNNyealdVLvRwEmTHWXvJwew==:",
        ),
        ("Content-Length", "18"),
    ])
}

/// The test response's fields.
fn response_headers() -> Headers {
    Headers::received([
        ("Date", "Tue, 20 Apr 2021 02:07:56 GMT"),
        ("Content-Type", "application/json"),
        (
            "Content-Digest",
            "sha-512=:mEWXIS7MaLRuGgxOBdODa3xqM1XdEvxoYhvlCFJ41QJgJc4GTsPp29l5oGX69wWdXymyU0rjJuahq4l5aGgfLQ==:",
        ),
        ("Content-Length", "23"),
    ])
}

const TARGET: &str = "https://example.com/foo?param=Value&Pet=dog";

fn request(headers: &Headers) -> Request<'_> {
    Request {
        method: "POST",
        target: TARGET,
        headers,
    }
}

fn created() -> Timestamp {
    Timestamp::from_second(1_618_884_473).unwrap()
}

fn text(base: &Secret<Vec<u8>>) -> String {
    String::from_utf8(base.expose().clone()).unwrap()
}

use lunarlight_secret::Secret;

/// B.2.1: no component, a nonce after the key.
#[test]
fn the_minimal_base_is_its_parameters_alone() {
    let headers = request_headers();
    let input = Input::new([])
        .with_created(created())
        .with_keyid("test-key-rsa-pss")
        .with_nonce("b3k2pp5k7z-50gnwp.yemd");
    let base = input.base(&Message::Request(request(&headers))).unwrap();
    assert_eq!(
        text(&base),
        r#""@signature-params": ();created=1618884473;keyid="test-key-rsa-pss";nonce="b3k2pp5k7z-50gnwp.yemd""#
    );
}

/// B.2.3: every part of the request.
#[test]
fn the_full_base_lists_each_component_then_the_parameters() {
    let headers = request_headers();
    let input = Input::new([
        Component::field("date"),
        Component::Method,
        Component::Path,
        Component::Query,
        Component::Authority,
        Component::field("content-type"),
        Component::field("content-digest"),
        Component::field("content-length"),
    ])
    .with_created(created())
    .with_keyid("test-key-rsa-pss");
    let base = input.base(&Message::Request(request(&headers))).unwrap();
    assert_eq!(
        text(&base),
        concat!(
            "\"date\": Tue, 20 Apr 2021 02:07:55 GMT\n",
            "\"@method\": POST\n",
            "\"@path\": /foo\n",
            "\"@query\": ?param=Value&Pet=dog\n",
            "\"@authority\": example.com\n",
            "\"content-type\": application/json\n",
            "\"content-digest\": sha-512=:WZDPaVn/7XgHaAy8pmojAkGWoRx2UFChF41A2svX+TaPm+AbwAgBWnrIiYllu7BNNyealdVLvRwEmTHWXvJwew==:\n",
            "\"content-length\": 18\n",
            "\"@signature-params\": (\"date\" \"@method\" \"@path\" \"@query\" \"@authority\" \"content-type\" \"content-digest\" \"content-length\");created=1618884473;keyid=\"test-key-rsa-pss\""
        )
    );
}

/// B.2.4: a response.
#[test]
fn a_response_s_base_covers_its_status_and_its_own_fields() {
    let headers = response_headers();
    let input = Input::new([
        Component::Status,
        Component::field("content-type"),
        Component::field("content-digest"),
        Component::field("content-length"),
    ])
    .with_created(created())
    .with_keyid("test-key-ecc-p256");
    let message = Message::Response {
        status: 200,
        headers: &headers,
        request: None,
    };
    assert_eq!(
        text(&input.base(&message).unwrap()),
        concat!(
            "\"@status\": 200\n",
            "\"content-type\": application/json\n",
            "\"content-digest\": sha-512=:mEWXIS7MaLRuGgxOBdODa3xqM1XdEvxoYhvlCFJ41QJgJc4GTsPp29l5oGX69wWdXymyU0rjJuahq4l5aGgfLQ==:\n",
            "\"content-length\": 23\n",
            "\"@signature-params\": (\"@status\" \"content-type\" \"content-digest\" \"content-length\");created=1618884473;keyid=\"test-key-ecc-p256\""
        )
    );
}

/// B.2.5: the shared secret's HMAC over the base is the RFC's.
#[test]
fn the_rfc_s_hmac_signs_the_base_built_here() {
    let headers = request_headers();
    let input = Input::new([
        Component::field("date"),
        Component::Authority,
        Component::field("content-type"),
    ])
    .with_created(created())
    .with_keyid("test-shared-secret");
    let base = input.base(&Message::Request(request(&headers))).unwrap();
    let key = decode_base64(
        "uzvJfB4u3N0Jy4T7NZ75MDVcr8zSTInedJtkgcu46YW4XByzNJjxBdtjUkdJPBtbmHhIDi6pcl8jsasjlTMtDQ==",
    )
    .unwrap();
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(&key).unwrap();
    mac.update(base.expose());
    let signature = mac.finalize().into_bytes().to_vec();
    assert_eq!(
        encode_base64(&signature),
        "pxcQw6G3AjtMBQjwo8XzkZf/bws5LelbaMk5rGIGtE8="
    );
    let [(_, input_field), (_, signature_field)] = input.fields("sig-b25", &signature).unwrap();
    assert_eq!(
        input_field,
        r#"sig-b25=("date" "@authority" "content-type");created=1618884473;keyid="test-shared-secret""#
    );
    assert_eq!(
        signature_field,
        "sig-b25=:pxcQw6G3AjtMBQjwo8XzkZf/bws5LelbaMk5rGIGtE8=:"
    );
}

/// B.2.6: the RFC's Ed25519 signature checks out over the base built here.
#[test]
fn the_rfc_s_ed25519_signature_is_of_the_base_built_here() {
    let mut headers = request_headers();
    headers.add(
        "Signature-Input",
        r#"sig-b26=("date" "@method" "@path" "@authority" "content-type" "content-length");created=1618884473;keyid="test-key-ed25519""#.into(),
    );
    headers.add(
        "Signature",
        "sig-b26=:wqcAqbmYJ2ji2glfAMaRy4gruYYnx2nEFN2HN6jrnDnQCK1u02Gb04v9EDgwUPiu4A0w6vuQv5lIp5WPpBKRCw==:".into(),
    );
    let presented = Presented::find(&headers, Pick::Label("sig-b26"), MOST_FIELD_BYTES).unwrap();
    assert_eq!(presented.input().keyid(), Some("test-key-ed25519"));
    let base = presented
        .base(&Message::Request(request(&headers)))
        .unwrap();
    assert_eq!(
        text(&base),
        concat!(
            "\"date\": Tue, 20 Apr 2021 02:07:55 GMT\n",
            "\"@method\": POST\n",
            "\"@path\": /foo\n",
            "\"@authority\": example.com\n",
            "\"content-type\": application/json\n",
            "\"content-length\": 18\n",
            "\"@signature-params\": (\"date\" \"@method\" \"@path\" \"@authority\" \"content-type\" \"content-length\");created=1618884473;keyid=\"test-key-ed25519\""
        )
    );
    let key = decode_base64url("JrQLj5P_89iXES9-vFgrIy29clF9CC_oPPsw3c5D0bs").unwrap();
    let key = ed25519_compact::PublicKey::from_slice(&key).unwrap();
    let signature = ed25519_compact::Signature::from_slice(presented.signature()).unwrap();
    assert!(key.verify(base.expose(), &signature).is_ok());
    let mut forged = base.expose().clone();
    forged[10] ^= 1;
    assert!(key.verify(&forged, &signature).is_err());
}

/// Section 2.4: a response covers the request it answers through `;req`.
#[test]
fn a_response_covers_the_request_it_answers_through_req() {
    let answered = request_headers();
    let headers = Headers::received([
        (
            "Content-Digest",
            "sha-512=:0Y6iCBzGg5rZtoXS95Ijz03mslf6KAMCloESHObfwnHJDbkkWWQz6PhhU9kxsTbARtY2PTBOzq24uJFpHsMuAg==:",
        ),
        ("Content-Type", "application/json"),
    ]);
    let input = Input::new([
        Component::Status,
        Component::field("content-digest"),
        Component::field("content-type"),
        Component::Authority.of_request(),
        Component::Method.of_request(),
        Component::Path.of_request(),
        Component::field("content-digest").of_request(),
    ])
    .with_created(Timestamp::from_second(1_618_884_479).unwrap())
    .with_keyid("test-key-ecc-p256");
    let message = Message::Response {
        status: 503,
        headers: &headers,
        request: Some(request(&answered)),
    };
    assert_eq!(
        text(&input.base(&message).unwrap()),
        concat!(
            "\"@status\": 503\n",
            "\"content-digest\": sha-512=:0Y6iCBzGg5rZtoXS95Ijz03mslf6KAMCloESHObfwnHJDbkkWWQz6PhhU9kxsTbARtY2PTBOzq24uJFpHsMuAg==:\n",
            "\"content-type\": application/json\n",
            "\"@authority\";req: example.com\n",
            "\"@method\";req: POST\n",
            "\"@path\";req: /foo\n",
            "\"content-digest\";req: sha-512=:WZDPaVn/7XgHaAy8pmojAkGWoRx2UFChF41A2svX+TaPm+AbwAgBWnrIiYllu7BNNyealdVLvRwEmTHWXvJwew==:\n",
            "\"@signature-params\": (\"@status\" \"content-digest\" \"content-type\" \"@authority\";req \"@method\";req \"@path\";req \"content-digest\";req);created=1618884479;keyid=\"test-key-ecc-p256\""
        )
    );
    let unanswered = Message::Response {
        status: 503,
        headers: &headers,
        request: None,
    };
    assert_eq!(
        input.base(&unanswered),
        Err(BaseError::Missing {
            component: "@authority".to_owned()
        })
    );
}

#[test]
fn a_signature_s_fields_read_back_as_what_it_covers_and_the_same_base() {
    let headers = request_headers();
    let input = Input::new([
        Component::Method,
        Component::TargetUri,
        Component::field("content-digest"),
    ])
    .with_created(created())
    .with_expires(Timestamp::from_second(1_618_884_773).unwrap())
    .with_nonce("once")
    .with_keyid("k")
    .with_alg("ed25519")
    .with_tag("app");
    let mut signed = headers.clone();
    for (name, value) in input.fields("mine", b"sig").unwrap() {
        signed.add(name, value.into());
    }
    let presented = Presented::find(&signed, Pick::Tag("app"), MOST_FIELD_BYTES).unwrap();
    assert_eq!(presented.label(), "mine");
    assert_eq!(presented.input(), &input);
    assert_eq!(presented.signature(), b"sig");
    let message = Message::Request(request(&signed));
    assert_eq!(
        presented.base(&message).map(|base| text(&base)),
        input
            .base(&Message::Request(request(&headers)))
            .map(|base| text(&base))
    );
}

#[test]
fn a_message_s_own_fields_are_its_request_s_or_its_response_s() {
    let headers = request_headers();
    let other = response_headers();
    assert!(std::ptr::eq(
        Message::Request(request(&headers)).headers(),
        &raw const headers
    ));
    let response = Message::Response {
        status: 200,
        headers: &other,
        request: Some(request(&headers)),
    };
    assert!(std::ptr::eq(response.headers(), &raw const other));
}

#[test]
fn every_base_error_has_a_name_and_a_sentence() {
    let part = || "x-a".to_owned();
    for (error, name, sentence) in [
        (
            BaseError::Missing { component: part() },
            "missing",
            "the message has no x-a, which the signature covers",
        ),
        (
            BaseError::Broken { component: part() },
            "broken",
            "the message's x-a holds a line break, so it cannot be signed",
        ),
        (
            BaseError::Target,
            "target",
            "the request's target is not an absolute URI with a host and no user information",
        ),
        (
            BaseError::NotADictionary { component: part() },
            "not_a_dictionary",
            "the message's x-a is not a dictionary",
        ),
        (
            BaseError::Repeated { component: part() },
            "repeated",
            "the signature covers x-a twice",
        ),
        (
            BaseError::Unwritable,
            "unwritable",
            "a parameter cannot be written in a structured field",
        ),
    ] {
        assert_eq!(error.kind(), name);
        assert_eq!(error.to_string(), sentence);
    }
}

#[test]
fn a_request_is_shown_without_the_query_of_its_target() {
    let request = Request {
        method: "GET",
        target: "https://a.example/in?token=given",
        headers: &Headers::new(),
    };
    assert_eq!(
        format!("{:?}", Message::Request(request)),
        r#"Request(Request { method: "GET", target: "https://a.example/in?[REDACTED]", headers: {} })"#
    );
}
