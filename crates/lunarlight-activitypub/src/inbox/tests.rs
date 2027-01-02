//! A delivery signed by a library through the ports, and checked.

use jiff::Timestamp;
use lunarlight_crypto::{Jwk, PublicKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
use serde_json::json;

use super::*;
use crate::actor::{Found, key};
use crate::error::DeliveryError;
use crate::outbox::{LABEL, delivery, sign, sign_message};
use crate::testing::{ec, ed25519, pem, rsa};

mod message;

const KEY: &str = "https://social.example/users/ana#main-key";
const ANA: &str = "https://social.example/users/ana";
const INBOX: &str = "https://inbox.example/inbox";
const HOST: &str = "inbox.example";
const STREAMS: &str = "https://www.w3.org/ns/activitystreams";

fn now() -> Timestamp {
    "2027-01-15T08:00:00Z".parse().unwrap()
}

fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

fn follow(actor: &str, id: &str) -> Vec<u8> {
    json!({ "@context": STREAMS, "type": "Follow", "id": id, "actor": actor, "object": "https://inbox.example/users/bo" })
        .to_string()
        .into_bytes()
}

/// The headers `body` is delivered with to the inbox, signed by `jwk` at
/// `at`, as they arrive, `Host` among them.
fn delivered(jwk: &Jwk, body: &[u8], at: Timestamp) -> Headers {
    let request = delivery(INBOX, body, crate::Ids::new(), "tester/1.0").unwrap();
    let signed = answered(sign(
        request,
        KEY,
        &crypto(),
        jwk.private().unwrap(),
        &StoppedClock::at(at),
    ))
    .unwrap()
    .unwrap();
    let mut headers = signed.headers;
    headers.add("Host", HOST.into());
    headers
}

/// The key `jwk` publishes, held by Ana.
fn owned(jwk: &Jwk, key_id: &str) -> Owned {
    let document = json!({
        "@context": STREAMS,
        "id": ANA,
        "type": "Person",
        "publicKey": { "id": key_id, "owner": ANA, "publicKeyPem": pem(jwk) },
    })
    .to_string();
    match key(document.as_bytes(), key_id, &Rules::new()).unwrap() {
        Found::Held(owned) => owned,
        Found::Claimed(_) => panic!("Ana's own document lists the key"),
    }
}

fn check(headers: &Headers, body: &[u8]) -> Result<(), &'static str> {
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers,
        body,
    };
    Inbox::new(HOST)
        .check(delivery, &StoppedClock::at(now()))
        .map(drop)
        .map_err(|error| error.kind())
}

fn verify(headers: &Headers, body: &[u8], owned: &Owned) -> Result<Verified, &'static str> {
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers,
        body,
    };
    let signed = Inbox::new(HOST)
        .check(delivery, &StoppedClock::at(now()))
        .map_err(|error| error.kind())?;
    answered(signed.verify(&crypto(), owned, &Rules::new()))
        .unwrap()
        .map_err(|error| error.kind())
}

#[test]
fn a_delivery_signed_by_an_actor_s_key_is_that_actor_s() {
    for jwk in [rsa(), ed25519(), ec()] {
        let body = follow(ANA, "https://social.example/f/1");
        let headers = delivered(&jwk, &body, now());
        let verified = verify(&headers, &body, &owned(&jwk, KEY)).unwrap();
        assert_eq!(verified.actor(), ANA);
        assert_eq!(verified.activity().kind(), "Follow");
    }
}

/// The second Ed25519 public key of RFC 8032, section 7.1.
const ANOTHER: &str = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAPUAXw+hDiVqStwqnTRt+vJyYLM8uxJaMwM1V8Sr0Zgw=\n-----END PUBLIC KEY-----\n";

#[test]
fn a_delivery_is_checked_with_a_kept_key_as_with_a_fetched_one() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&ed25519(), &body, now());
    let kept = |pem: &str, key_id: &str, actor: &str| {
        let key = PublicKey::from_pem(pem).unwrap();
        Owned::kept(key_id, actor, key, &Rules::new()).unwrap()
    };
    let held = pem(&ed25519());
    let verified = verify(&headers, &body, &kept(&held, KEY, ANA)).unwrap();
    assert_eq!(verified.actor(), ANA);
    let bo = "https://social.example/users/bo";
    for (owned, kind) in [
        // The actor signs with another key since.
        (kept(ANOTHER, KEY, ANA), "forged"),
        (kept(&held, "https://social.example/key", ANA), "misnamed"),
        (kept(&held, KEY, bo), "impersonated"),
    ] {
        assert_eq!(verify(&headers, &body, &owned).map(drop), Err(kind));
    }
}

#[test]
fn a_checked_delivery_names_the_key_to_fetch() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&rsa(), &body, now());
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers: &headers,
        body: &body,
    };
    let inbox = Inbox::new(HOST);
    assert_eq!(inbox.host(), HOST);
    let signed = inbox.check(delivery, &StoppedClock::at(now())).unwrap();
    assert_eq!(signed.key_id(), KEY);
    let Presented::Draft(presented) = signed.presented() else {
        panic!("a delivery without a Signature-Input is signed by the draft")
    };
    assert_eq!(presented.input().key_id(), KEY);
    assert_eq!(signed.presented().key_id(), KEY);
    assert_eq!(signed.presented().signature(), presented.signature());
    let request = signed.fetch(&Rules::new(), "tester/1.0").unwrap();
    assert_eq!(request.url.expose().as_str(), ANA);
}

#[test]
fn a_delivery_signed_outside_the_window_either_way_is_refused() {
    let body = follow(ANA, "https://social.example/f/1");
    let at = |offset: i64| {
        now()
            .checked_add(SignedDuration::from_secs(offset))
            .unwrap()
    };
    assert_eq!(check(&delivered(&rsa(), &body, at(-300)), &body), Ok(()));
    assert_eq!(check(&delivered(&rsa(), &body, at(300)), &body), Ok(()));
    assert_eq!(
        check(&delivered(&rsa(), &body, at(-301)), &body),
        Err("stale")
    );
    assert_eq!(
        check(&delivered(&rsa(), &body, at(301)), &body),
        Err("early")
    );
    let headers = delivered(&rsa(), &body, at(-600));
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers: &headers,
        body: &body,
    };
    let wide = Inbox::new(HOST).within(SignedDuration::from_mins(-10));
    assert!(wide.check(delivery, &StoppedClock::at(now())).is_ok());
}

/// `headers` as they are received, with `host` as the Host where one is
/// given and no Host where none is. Received headers are held as they
/// arrived, so a Host with spaces at its ends stays so.
fn hosted(headers: &Headers, host: Option<&str>) -> Headers {
    let kept = headers
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("host"))
        .map(|(name, value)| (name.clone(), value.expose().to_string()));
    let host = host.map(|host| ("Host".to_owned(), host.to_owned()));
    Headers::received(kept.chain(host))
}

#[test]
fn a_delivery_for_another_host_or_with_another_body_is_refused() {
    let body = follow(ANA, "https://social.example/f/1");
    let mut headers = delivered(&rsa(), &body, now());
    let padded = hosted(&headers, Some(" INBOX.example\t"));
    assert_eq!(padded.get("host").map(|host| host.expose().len()), Some(15));
    assert_eq!(check(&padded, &body), Ok(()));
    headers.set("Host", "INBOX.example".into());
    assert_eq!(check(&headers, &body), Ok(()));
    headers.set("Host", "elsewhere.example".into());
    assert_eq!(check(&headers, &body), Err("misdirected"));
    let headers = delivered(&rsa(), &body, now());
    let changed = follow(ANA, "https://social.example/f/2");
    assert_eq!(check(&headers, &changed), Err("digest_mismatch"));
    let mut undigested = headers.clone();
    undigested.set("Digest", "MD5=abc".into());
    assert_eq!(check(&undigested, &body), Err("digest_unknown"));
    assert_eq!(check(&hosted(&headers, None), &body), Err("missing"));
}

/// `signature` as the `Signature` header of an otherwise signed delivery.
fn presenting(signature: &str) -> (Headers, Vec<u8>) {
    let body = follow(ANA, "https://social.example/f/1");
    let mut headers = delivered(&rsa(), &body, now());
    headers.set("Signature", signature.into());
    (headers, body)
}

#[test]
fn a_delivery_must_sign_its_target_host_date_and_digest() {
    for (covered, missing) in [
        ("host date digest", "uncovered"),
        ("(request-target) date digest", "uncovered"),
        ("(request-target) host digest", "uncovered"),
        ("(request-target) host date", "uncovered"),
        ("(request-target) host date digest x-missing", "missing"),
    ] {
        let (headers, body) = presenting(&format!(
            r#"keyId="{KEY}",algorithm="rsa-sha256",headers="{covered}",signature="AAE=""#
        ));
        assert_eq!(check(&headers, &body), Err(missing), "{covered}");
    }
    let (headers, body) = presenting(&format!(
        r#"keyId="{KEY}",algorithm="hmac-sha256",headers="(request-target) host date digest",signature="AAE=""#
    ));
    assert_eq!(check(&headers, &body), Err("algorithm"));
    let mut unsigned = headers.clone();
    unsigned.set("Signature", "".into());
    assert_eq!(check(&unsigned, &body), Err("malformed"));
    let bare = Headers::received([("Host", HOST)]);
    assert_eq!(check(&bare, &body), Err("unsigned"));
}

#[test]
fn an_inbox_may_demand_other_names_and_a_body_still_needs_its_digest() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&rsa(), &body, now());
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers: &headers,
        body: &body,
    };
    let clock = StoppedClock::at(now());
    let typed = Inbox::new(HOST).covering(["(request-target)", "Host", "Date", "Content-Type"]);
    assert!(typed.check(delivery, &clock).is_ok());
    let created = Inbox::new(HOST).covering(["(created)"]);
    assert_eq!(
        created
            .check(delivery, &clock)
            .map(drop)
            .map_err(|e| e.kind()),
        Err("uncovered")
    );
    let narrow = Inbox::new(HOST).bounded(Bounds {
        most: 16,
        covered: 16,
    });
    assert_eq!(
        narrow
            .check(delivery, &clock)
            .map(drop)
            .map_err(|e| e.kind()),
        Err("too_long")
    );
    let mut undigested = headers.clone();
    let without = Headers::received(
        undigested
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case("digest"))
            .map(|(name, value)| (name.clone(), value.expose().to_string())),
    );
    undigested = without;
    let relaxed = Inbox::new(HOST).covering(COVERED);
    let delivery = Delivery {
        headers: &undigested,
        ..delivery
    };
    // The signature still covers the digest, which is not there.
    assert_eq!(
        relaxed
            .check(delivery, &clock)
            .map(drop)
            .map_err(|e| e.kind()),
        Err("missing")
    );
}

#[test]
fn a_delivery_whose_signature_is_not_the_key_s_is_forged() {
    let body = follow(ANA, "https://social.example/f/1");
    let mut headers = delivered(&rsa(), &body, now());
    headers.set("Content-Type", "application/ld+json".into());
    assert_eq!(
        verify(&headers, &body, &owned(&rsa(), KEY)).map(drop),
        Err("forged")
    );
    let headers = delivered(&rsa(), &body, now());
    assert_eq!(
        verify(
            &headers,
            &body,
            &owned(&rsa(), "https://social.example/users/ana#other")
        )
        .map(drop),
        Err("misnamed")
    );
    // The header names rsa-sha256, and the key is no RSA key.
    assert_eq!(
        verify(&headers, &body, &owned(&ed25519(), KEY)).map(drop),
        Err("algorithm")
    );
}

#[test]
fn an_activity_must_name_the_key_s_owner_as_its_actor_on_its_origin() {
    let owner = owned(&rsa(), KEY);
    let bob = follow(
        "https://social.example/users/bob",
        "https://social.example/f/1",
    );
    assert_eq!(
        verify(&delivered(&rsa(), &bob, now()), &bob, &owner).map(drop),
        Err("impersonated")
    );
    let elsewhere = follow(ANA, "https://victim.example/f/1");
    assert_eq!(
        verify(&delivered(&rsa(), &elsewhere, now()), &elsewhere, &owner).map(drop),
        Err("impersonated")
    );
    let anonymous = json!({ "@context": STREAMS, "type": "Delete", "actor": ANA }).to_string();
    let anonymous = anonymous.as_bytes();
    assert!(verify(&delivered(&rsa(), anonymous, now()), anonymous, &owner).is_ok());
    let unread = br#"{"type":"Delete","actor":"https://social.example/users/ana"}"#;
    assert_eq!(
        verify(&delivered(&rsa(), unread, now()), unread, &owner).map(drop),
        Err("context")
    );
}

#[test]
fn a_key_of_a_kind_no_delivery_is_signed_with_is_refused() {
    assert_eq!(
        algorithm(KeyKind::Shared).map_err(|e| e.kind()),
        Err("algorithm")
    );
    assert_eq!(
        algorithm(KeyKind::Ec(Curve::P384)),
        Ok(Algorithm::EcdsaP384Sha384)
    );
}

/// The headers `body` is delivered with to the inbox, carrying `digests`,
/// signed by the RSA key over [`COVERED`] and `covered`, as they arrive.
fn digested(digests: &[(&str, String)], covered: &[&str]) -> Headers {
    let mut headers =
        Headers::received([("Host", HOST), ("Date", "Fri, 15 Jan 2027 08:00:00 GMT")]);
    for (name, value) in digests {
        headers.add(*name, value.as_str().into());
    }
    let names: Vec<&str> = COVERED.iter().chain(covered).copied().collect();
    let signature = answered(
        cavage::Input::new(KEY, names)
            .with_algorithm(AlgorithmName::RsaSha256)
            .sign(
                &crypto(),
                Algorithm::RsaPkcs1Sha256,
                SigningKey::Private(rsa().private().unwrap()),
                &cavage::Request {
                    method: "POST",
                    target: INBOX,
                    headers: &headers,
                },
            ),
    )
    .unwrap()
    .unwrap();
    headers.add("Signature", signature.into());
    headers
}

/// `headers` without the header `name`.
fn without(headers: &Headers, name: &str) -> Headers {
    Headers::received(
        headers
            .iter()
            .filter(|(held, _)| !held.eq_ignore_ascii_case(name))
            .map(|(held, value)| (held.clone(), value.expose().to_string())),
    )
}

#[test]
fn a_body_is_named_by_its_content_digest_its_digest_or_both() {
    let body = follow(ANA, "https://social.example/f/1");
    let other = follow(ANA, "https://social.example/f/2");
    let content = |body: &[u8]| ("Content-Digest", Hash::Sha256.field(body));
    let digest = |body: &[u8]| ("Digest", cavage::digest::field(Hash::Sha512, body));
    let owner = owned(&rsa(), KEY);
    let alone = digested(&[content(&body)], &["content-digest"]);
    assert_eq!(verify(&alone, &body, &owner).unwrap().actor(), ANA);
    for covered in ["digest", "content-digest"] {
        let both = digested(&[digest(&body), content(&body)], &[covered]);
        assert_eq!(verify(&both, &body, &owner).unwrap().actor(), ANA);
        for wrong in [
            [digest(&other), content(&body)],
            [digest(&body), content(&other)],
        ] {
            assert_eq!(
                check(&digested(&wrong, &[covered]), &body),
                Err("digest_mismatch"),
                "{covered}"
            );
        }
    }
    assert_eq!(
        check(&digested(&[content(&other)], &["content-digest"]), &body),
        Err("digest_mismatch")
    );
    // A digest the signature does not cover names nothing it signed.
    assert_eq!(
        check(&digested(&[content(&body)], &[]), &body),
        Err("uncovered")
    );
    let covered = digested(&[digest(&body), content(&body)], &["content-digest"]);
    assert_eq!(
        check(&without(&covered, "content-digest"), &body),
        Err("missing")
    );
    assert_eq!(check(&without(&covered, "digest"), &body), Ok(()));
    let neither = without(&without(&covered, "digest"), "content-digest");
    assert_eq!(check(&neither, &body), Err("missing"));
}

#[test]
fn a_content_digest_by_no_algorithm_that_is_checked_or_out_of_its_form_is_refused() {
    let body = follow(ANA, "https://social.example/f/1");
    for (value, kind) in [
        ("md5=:AAAA:".to_owned(), "digest_unknown"),
        ("sha-256=abc".to_owned(), "digest_malformed"),
        ("sha-256=:AAAA:,".to_owned(), "digest_malformed"),
        (format!("sha-256=:{}:", "A".repeat(1024)), "digest_too_long"),
    ] {
        let headers = digested(&[("Content-Digest", value)], &["content-digest"]);
        assert_eq!(check(&headers, &body), Err(kind), "{kind}");
    }
    let unknown = digested(
        &[
            ("Digest", "MD5=AAAA".to_owned()),
            ("Content-Digest", Hash::Sha512.field(&body)),
        ],
        &["content-digest"],
    );
    assert_eq!(check(&unknown, &body), Err("digest_unknown"));
}

#[test]
fn a_digest_sent_on_several_lines_is_read_as_one() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = digested(
        &[
            ("Content-Digest", "md5=:AAAA:".to_owned()),
            ("Content-Digest", Hash::Sha256.field(&body)),
        ],
        &["content-digest"],
    );
    assert_eq!(check(&headers, &body), Ok(()));
}

#[test]
fn a_delivery_with_no_body_is_checked_with_no_digest() {
    let headers = delivered(&rsa(), b"", now());
    assert!(headers.get("digest").is_none());
    assert_eq!(check(&headers, b""), Ok(()));
}

#[test]
fn a_delivery_is_shown_without_the_credentials_of_its_path_and_its_body() {
    let headers = delivered(&rsa(), b"given", now());
    let delivery = Delivery {
        method: "POST",
        path: "/tokens/given/inbox?token=given",
        headers: &headers,
        body: b"given",
    };
    let shown = format!("{delivery:?}");
    assert!(
        shown.starts_with(
            r#"Delivery { method: "POST", path: "/tokens/[REDACTED]/inbox?[REDACTED]", headers: {"#
        ),
        "{shown}"
    );
    assert!(shown.ends_with(", body: 5 bytes }"), "{shown}");
}

#[test]
fn a_signed_delivery_is_shown_without_the_credentials_of_its_target() {
    let headers = delivered(&rsa(), b"", now());
    let delivery = Delivery {
        method: "POST",
        path: "/inbox",
        headers: &headers,
        body: b"",
    };
    let mut signed = Inbox::new(HOST)
        .check(delivery, &StoppedClock::at(now()))
        .unwrap();
    signed.target.push_str("/tokens/given?token=given");
    let shown = format!("{signed:?}");
    assert!(shown.starts_with("Signed { presented: "), "{shown}");
    assert!(shown.contains("delivery: Delivery {"), "{shown}");
    assert!(
        shown.ends_with(r#"target: "https://inbox.example/inbox/tokens/[REDACTED]?[REDACTED]" }"#),
        "{shown}"
    );
}

/// The order of P-256's group (FIPS 186-5).
const ORDER: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// The second signature that holds wherever `der`, one on P-256, does:
/// `s` taken from the order, which whoever sees the first can work out.
fn other(der: &[u8]) -> Vec<u8> {
    let mut fixed = Curve::P256.signature_from_der(der).unwrap();
    let mut borrowed = false;
    for (byte, order) in fixed[32..].iter_mut().zip(ORDER).rev() {
        let (left, under) = order.overflowing_sub(*byte);
        let (left, further) = left.overflowing_sub(u8::from(borrowed));
        borrowed = under || further;
        *byte = left;
    }
    assert!(!borrowed, "`s` is below the order");
    Curve::P256.signature_to_der(&fixed).unwrap()
}

/// `headers` with `signature` in the place of the one they carry.
fn resigned(headers: &Headers, signature: &str) -> Headers {
    let mut headers = headers.clone();
    headers.set("Signature", signature.into());
    headers
}

/// The `Signature` header `headers` carry.
fn carried(headers: &Headers) -> String {
    headers.get("signature").unwrap().expose().to_string()
}

#[test]
fn a_delivery_has_one_name_under_either_of_two_signatures_that_hold() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&ec(), &body, now());
    let presented = cavage::Presented::find(&headers, Bounds::new()).unwrap();
    let second = other(presented.signature());
    assert_ne!(second, presented.signature());
    assert_eq!(other(&second), presented.signature());
    let again = resigned(&headers, &presented.input().header(&second).unwrap());

    let owner = owned(&ec(), KEY);
    let first = verify(&headers, &body, &owner).unwrap();
    let copy = verify(&again, &body, &owner).unwrap();
    assert_eq!(first.name(), copy.name());
}

#[test]
fn nothing_the_signature_does_not_cover_is_in_a_delivery_s_name() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&rsa(), &body, now());
    let name = *verify(&headers, &body, &owned(&rsa(), KEY)).unwrap().name();
    let written = carried(&headers);
    let covered = "(request-target) host date digest content-type";
    assert!(written.contains(covered), "{written}");
    let second = "https://social.example/users/ana#again";
    for (from, to, key_id) in [
        // The actor lists the key under another id as well.
        (KEY, second, second),
        // Another name that leaves the algorithm to the key, and none.
        ("rsa-sha256", "hs2019", KEY),
        (r#"algorithm="rsa-sha256","#, "", KEY),
        // The names it covers, in capitals and further apart.
        (
            covered,
            "(Request-Target)  HOST date Digest content-type ",
            KEY,
        ),
        // A time that is not covered.
        ("keyId=", "created=1799999999,keyId=", KEY),
    ] {
        assert!(written.contains(from), "{from}: {written}");
        let changed = resigned(&headers, &written.replacen(from, to, 1));
        let verified = verify(&changed, &body, &owned(&rsa(), key_id));
        assert_eq!(verified.map(|verified| *verified.name()), Ok(name), "{to}");
    }
    let mut more = headers.clone();
    more.add("X-Forwarded-For", "192.0.2.1".into());
    let spaced = hosted(&more, Some(" inbox.example "));
    let verified = verify(&spaced, &body, &owned(&rsa(), KEY)).unwrap();
    assert_eq!(*verified.name(), name);
}

/// The target is signed as it was sent, so another spelling of it is another
/// target and never a second name.
#[test]
fn a_target_spelled_otherwise_is_not_the_one_that_was_signed() {
    let body = follow(ANA, "https://social.example/f/1");
    let headers = delivered(&rsa(), &body, now());
    let kind = |path| {
        let (method, headers, body) = ("POST", &headers, &body[..]);
        let delivery = Delivery {
            method,
            path,
            headers,
            body,
        };
        let signed = Inbox::new(HOST)
            .check(delivery, &StoppedClock::at(now()))
            .unwrap();
        let (owner, rules) = (owned(&rsa(), KEY), Rules::new());
        let checked = answered(signed.verify(&crypto(), &owner, &rules)).unwrap();
        checked.map(drop).map_err(|error| error.kind())
    };
    assert_eq!(kind("/inbox"), Ok(()));
    for path in ["/%69nbox", "/inbox/", "/inbox?", "/./inbox", "//inbox"] {
        assert_eq!(kind(path), Err("forged"), "{path}");
    }
}

/// A header sent on two lines is signed as one, so it is one delivery
/// however its lines arrive.
#[test]
fn a_covered_header_on_one_line_or_two_gives_one_name() {
    let body = follow(ANA, "https://social.example/f/1");
    let (first, second) = ("md5=:AAAA:".to_owned(), Hash::Sha256.field(&body));
    let apart = digested(
        &[
            ("Content-Digest", first.clone()),
            ("Content-Digest", second.clone()),
        ],
        &["content-digest"],
    );
    let mut joined = without(&apart, "content-digest");
    joined.add("Content-Digest", format!("{first}, {second}").into());
    let owner = owned(&rsa(), KEY);
    let names = [&apart, &joined].map(|headers| {
        let verified = verify(headers, &body, &owner).unwrap();
        *verified.name()
    });
    assert_eq!(names[0], names[1]);
}

#[test]
fn two_deliveries_have_two_names() {
    let owner = owned(&ec(), KEY);
    let name = |id: &str, at: Timestamp| {
        let body = follow(ANA, id);
        let headers = delivered(&ec(), &body, at);
        *verify(&headers, &body, &owner).unwrap().name()
    };
    let first = name("https://social.example/f/1", now());
    let later = now().checked_add(SignedDuration::from_secs(1)).unwrap();
    assert_eq!(name("https://social.example/f/1", now()), first);
    assert_ne!(name("https://social.example/f/2", now()), first);
    assert_ne!(name("https://social.example/f/1", later), first);
}
