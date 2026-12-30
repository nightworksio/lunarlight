use std::fmt;

use lunarlight_encoding::encode_base64url;

use super::*;
use crate::testing::{
    EC_PKCS8, EC_SPKI, ED_PKCS8, ED_SPKI, RFC7515_A1, RFC7515_A2, RFC7515_A3, RFC7517_A1,
    RFC7517_A2, RFC7517_A3, RFC8037, RSA_PKCS8, RSA_SPKI, base64, base64url, jwk, member,
};

fn reason<T: fmt::Debug>(answer: Result<T, KeyError>) -> Reason {
    answer.unwrap_err().reason()
}

fn read(text: &str) -> Result<Jwk, KeyError> {
    Jwk::read(text.as_bytes())
}

#[test]
fn a_private_jwk_is_written_into_the_pkcs8_openssl_writes_for_its_numbers() {
    for (fixture, der, spki, kind) in [
        (RFC7515_A2, RSA_PKCS8, RSA_SPKI, KeyKind::Rsa),
        (RFC7515_A3, EC_PKCS8, EC_SPKI, KeyKind::Ec(Curve::P256)),
        (RFC8037, ED_PKCS8, ED_SPKI, KeyKind::Ed25519),
    ] {
        let key = read(&jwk(fixture)).unwrap();
        assert_eq!(key.kind(), kind);
        let private = key.private().unwrap();
        assert_eq!((private.kind(), private.name()), (kind, None));
        assert_eq!(*private.pkcs8_der().expose(), base64(der));
        assert_eq!(key.public(), Some(&PublicKey::from_pem(spki).unwrap()));
        assert!(matches!(key.signing(), Some(SigningKey::Private(_))));
        assert!(matches!(key.verifying(), VerifyingKey::Public(_)));
        assert!(key.shared().is_none());
    }
}

#[test]
fn a_jwk_kept_as_a_secret_names_its_key_and_shows_no_part_of_it() {
    let text = jwk(RFC8037);
    let key = Jwk::read_secret(&Secret::named("SIGNING_JWK", text)).unwrap();
    assert_eq!(key.private().unwrap().name(), Some("SIGNING_JWK"));
    let shown = format!("{key:?}");
    assert!(shown.contains("[REDACTED:SIGNING_JWK]"), "{shown}");
    assert!(!shown.contains("nWGxne"), "{shown}");
    let error = Jwk::read_secret(&Secret::named("SIGNING_JWK", "{}".to_owned())).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::Json, Some("SIGNING_JWK"))
    );
    let error = Jwk::read_secret(&Secret::named("K", " ".repeat(MOST_TEXT_BYTES + 1))).unwrap_err();
    assert_eq!(
        (error.reason(), error.name()),
        (Reason::TooLarge, Some("K"))
    );
}

#[test]
fn an_oct_jwk_is_a_shared_key() {
    let key = read(&jwk(RFC7515_A1)).unwrap();
    assert_eq!(key.kind(), KeyKind::Shared);
    let shared = key.shared().unwrap();
    assert_eq!(*shared.secret().expose(), base64url(&json_k(RFC7515_A1)));
    assert!(key.public().is_none() && key.private().is_none());
    assert!(matches!(key.signing(), Some(SigningKey::Shared(_))));
    assert!(matches!(key.verifying(), VerifyingKey::Shared(_)));
    assert!(key.fits(Algorithm::HmacSha256));
    assert!(!key.fits(Algorithm::Ed25519));
    let named = Jwk::read_secret(&Secret::named("HMAC", jwk(RFC7515_A1))).unwrap();
    assert_eq!(named.shared().unwrap().name(), Some("HMAC"));
    assert_eq!(reason(read(r#"{"kty":"oct","k":""}"#)), Reason::Invalid);
    assert_eq!(reason(read(r#"{"kty":"oct"}"#)), Reason::Json);
}

fn json_k(fixture: &str) -> String {
    crate::testing::json(fixture)["jwk"]["k"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn rfc_7517_s_public_set_is_read_with_what_each_key_is_for() {
    let set = JwkSet::read(RFC7517_A1.as_bytes()).unwrap();
    assert_eq!((set.len(), set.skipped(), set.is_empty()), (2, 0, false));
    let ec = set.find("1").unwrap();
    assert_eq!(
        (ec.kind(), ec.usage(), ec.algorithm()),
        (KeyKind::Ec(Curve::P256), Some("enc"), None)
    );
    assert!(
        !ec.fits(Algorithm::EcdsaP256Sha256),
        "a key for encryption signs nothing"
    );
    let rsa = set.find("2011-04-29").unwrap();
    assert_eq!(
        (rsa.kind(), rsa.usage(), rsa.algorithm()),
        (KeyKind::Rsa, None, Some("RS256"))
    );
    assert_eq!(rsa.id(), Some("2011-04-29"));
    assert_eq!(rsa.public().unwrap().bits(), 2048);
    assert!(rsa.fits(Algorithm::RsaPkcs1Sha256));
    assert!(!rsa.fits(Algorithm::RsaPssSha256), "its alg names another");
    assert!(!rsa.fits(Algorithm::Ed25519));
    assert!(rsa.signing().is_none() && rsa.private().is_none());
    assert!(set.find("3").is_none());
    let ids: Vec<Option<&str>> = set.iter().map(Jwk::id).collect();
    assert_eq!(ids, [Some("1"), Some("2011-04-29")]);
    assert_eq!((&set).into_iter().count(), 2);
}

#[test]
fn rfc_7517_s_private_set_holds_the_public_set_s_keys() {
    let public = JwkSet::read(RFC7517_A1.as_bytes()).unwrap();
    let private = JwkSet::read(RFC7517_A2.as_bytes()).unwrap();
    for (with, without) in private.iter().zip(&public) {
        assert_eq!(with.public(), without.public());
        assert_eq!(with.private().map(PrivateKey::kind), Some(without.kind()));
    }
}

#[test]
fn rfc_7517_s_symmetric_set_is_two_shared_keys() {
    let set = JwkSet::read(RFC7517_A3.as_bytes()).unwrap();
    assert_eq!(set.len(), 2);
    let first = set.iter().next().unwrap();
    assert_eq!((first.algorithm(), first.id()), (Some("A128KW"), None));
    assert!(
        !first.fits(Algorithm::HmacSha256),
        "its alg names a key wrap"
    );
    assert_eq!(first.shared().unwrap().secret().expose().len(), 16);
    let hmac = set
        .find("HMAC key used in JWS spec Appendix A.1 example")
        .unwrap();
    assert!(hmac.fits(Algorithm::HmacSha256));
}

#[test]
fn a_key_fits_an_algorithm_its_alg_names_and_its_use_allows() {
    let x = member(&crate::testing::json(RFC8037)["jwk"].to_string(), "x");
    let key = |members: &str| {
        read(&format!(
            r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}"{members}}}"#
        ))
        .unwrap()
    };
    assert!(key("").fits(Algorithm::Ed25519));
    assert!(key(r#","alg":"EdDSA""#).fits(Algorithm::Ed25519));
    assert!(key(r#","alg":"Ed25519""#).fits(Algorithm::Ed25519));
    assert!(!key(r#","alg":"ES256""#).fits(Algorithm::Ed25519));
    assert!(!key(r#","alg":"unknown""#).fits(Algorithm::Ed25519));
    assert!(key(r#","use":"sig""#).fits(Algorithm::Ed25519));
    assert!(!key(r#","use":"enc""#).fits(Algorithm::Ed25519));
    assert!(key(r#","kid":"a","alg":"EdDSA","use":"sig","ext":true"#).fits(Algorithm::Ed25519));
}

#[test]
fn a_jwk_that_is_not_a_key_read_here_is_refused_for_what_it_lacks() {
    let ed = member(&crate::testing::json(RFC8037)["jwk"].to_string(), "x");
    let cases = [
        ("not json".to_owned(), Reason::Json),
        ("[]".to_owned(), Reason::Json),
        ("{}".to_owned(), Reason::Json),
        (r#"{"kty":1}"#.to_owned(), Reason::Json),
        (
            r#"{"kty":"RSA","n":"AQAB","e":"AQAB","kid":7}"#.to_owned(),
            Reason::Json,
        ),
        (
            r#"{"kty":"RSA","n":"AQAB","e":"AQAB","alg":null}"#.to_owned(),
            Reason::Json,
        ),
        (
            r#"{"kty":"RSA","n":"AQAB","e":"AQAB","use":[]}"#.to_owned(),
            Reason::Json,
        ),
        (r#"{"kty":"DSA"}"#.to_owned(), Reason::Unsupported),
        (
            r#"{"kty":"rsa","n":"AQAB","e":"AQAB"}"#.to_owned(),
            Reason::Unsupported,
        ),
        (r#"{"kty":"RSA","n":"AQAB"}"#.to_owned(), Reason::Json),
        (r#"{"kty":"RSA","e":"AQAB"}"#.to_owned(), Reason::Json),
        (
            r#"{"kty":"RSA","n":"AQAB=","e":"AQAB"}"#.to_owned(),
            Reason::Encoding,
        ),
        (
            r#"{"kty":"RSA","n":"AQ+B","e":"AQAB"}"#.to_owned(),
            Reason::Encoding,
        ),
        (
            r#"{"kty":"RSA","n":"AQAC","e":"AR"}"#.to_owned(),
            Reason::Encoding,
        ),
        (
            r#"{"kty":"RSA","n":"AAAA","e":"AQAB"}"#.to_owned(),
            Reason::Invalid,
        ),
        (r#"{"kty":"RSA","n":"AQAB","e":1}"#.to_owned(), Reason::Json),
        (
            r#"{"kty":"OKP","crv":"X25519","x":"AQAB"}"#.to_owned(),
            Reason::Unsupported,
        ),
        (r#"{"kty":"OKP","x":"AQAB"}"#.to_owned(), Reason::Json),
        (
            format!(
                r#"{{"kty":"OKP","crv":"Ed25519","x":"{}"}}"#,
                encode_base64url(&[7; 31])
            ),
            Reason::Invalid,
        ),
        (r#"{"kty":"OKP","crv":"Ed25519"}"#.to_owned(), Reason::Json),
        (
            format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{ed}","d":"AQAB"}}"#),
            Reason::Invalid,
        ),
        (
            format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{ed}","d":"AQ=="}}"#),
            Reason::Encoding,
        ),
    ];
    for (text, refused) in cases {
        assert_eq!(reason(read(&text)), refused, "{text}");
    }
    assert_eq!(
        reason(Jwk::read(&vec![b' '; MOST_TEXT_BYTES + 1])),
        Reason::TooLarge
    );
    let mut most = jwk(RFC8037).into_bytes();
    most.resize(MOST_TEXT_BYTES, b' ');
    assert!(Jwk::read(&most).is_ok(), "a text of the most bytes is read");
}

/// The members of the private RSA key of RFC 7515 A.2, as `"name":"value"`
/// pairs, without those named in `without`.
fn rsa_members(without: &[&str]) -> String {
    let jwk = crate::testing::json(RFC7515_A2)["jwk"].clone();
    jwk.as_object()
        .unwrap()
        .iter()
        .filter(|(name, _)| !without.contains(&name.as_str()))
        .map(|(name, value)| format!("\"{name}\":{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn a_private_rsa_jwk_is_read_with_its_primes_and_no_more() {
    assert!(
        read(&format!("{{{}}}", rsa_members(&[])))
            .unwrap()
            .private()
            .is_some()
    );
    for missing in ["p", "q", "dp", "dq", "qi"] {
        let text = format!("{{{}}}", rsa_members(&[missing]));
        assert_eq!(reason(read(&text)), Reason::Unsupported, "{missing}");
    }
    let only_d = format!("{{{}}}", rsa_members(&["p", "q", "dp", "dq", "qi"]));
    assert_eq!(reason(read(&only_d)), Reason::Unsupported);
    let more = format!(r#"{{{},"oth":[]}}"#, rsa_members(&[]));
    assert_eq!(reason(read(&more)), Reason::Unsupported);
    let bad = format!(r#"{{{},"dq":"AQ="}}"#, rsa_members(&["dq"]));
    assert_eq!(reason(read(&bad)), Reason::Encoding);
    let typed = format!(r#"{{{},"qi":7}}"#, rsa_members(&["qi"]));
    assert_eq!(reason(read(&typed)), Reason::Json);
    // The numbers are bounded together, as the key they make is.
    let long = encode_base64url(&vec![1; crate::MOST_KEY_BYTES]);
    let large = format!(r#"{{{},"d":"{long}"}}"#, rsa_members(&["d"]));
    assert_eq!(reason(read(&large)), Reason::TooLarge);
    let public = read(&format!(
        "{{{}}}",
        rsa_members(&["d", "p", "q", "dp", "dq", "qi"])
    ))
    .unwrap();
    assert!(public.private().is_none());
}

/// The members of the private EC key of RFC 7515 A.3, as pairs, with `with`
/// in place of those it names.
fn ec_text(with: &[(&str, &str)]) -> String {
    let jwk = crate::testing::json(RFC7515_A3)["jwk"].clone();
    let mut object = jwk.as_object().unwrap().clone();
    for (name, value) in with {
        if value.is_empty() {
            object.remove(*name);
        } else {
            object.insert((*name).to_owned(), serde_json::from_str(value).unwrap());
        }
    }
    Value::Object(object).to_string()
}

#[test]
fn an_ec_jwk_has_its_coordinates_and_its_private_value_at_the_curve_s_length() {
    assert!(read(&ec_text(&[])).unwrap().private().is_some());
    assert!(read(&ec_text(&[("d", "")])).unwrap().private().is_none());
    let short = r#""AQAB""#;
    for (with, refused) in [
        (vec![("crv", r#""P-521""#)], Reason::Unsupported),
        (vec![("crv", "")], Reason::Json),
        (vec![("crv", "5")], Reason::Json),
        (vec![("x", short)], Reason::Invalid),
        (vec![("y", short)], Reason::Invalid),
        (vec![("x", "")], Reason::Json),
        (vec![("y", "")], Reason::Json),
        (vec![("d", short)], Reason::Invalid),
        (vec![("crv", r#""P-384""#)], Reason::Invalid),
    ] {
        let text = ec_text(&with);
        assert_eq!(reason(read(&text)), refused, "{with:?}");
    }
    let x = base64url(&member(&jwk(RFC7515_A3), "x"));
    let wide = encode_base64url(&[&x[..], &x[..16]].concat());
    let p384 = format!(r#"{{"kty":"EC","crv":"P-384","x":"{wide}","y":"{wide}"}}"#);
    let key = read(&p384).unwrap();
    assert_eq!(key.kind(), KeyKind::Ec(Curve::P384));
    assert!(key.fits(Algorithm::EcdsaP384Sha384));
    // Each coordinate is held to the length, not the two together: one a
    // byte short beside one a byte long is refused.
    let y = base64url(&member(&jwk(RFC7515_A3), "y"));
    let short_x = format!(r#""{}""#, encode_base64url(&x[1..]));
    let long_y = format!(r#""{}""#, encode_base64url(&[&[0], &y[..]].concat()));
    let uneven = ec_text(&[("x", &short_x), ("y", &long_y)]);
    assert_eq!(reason(read(&uneven)), Reason::Invalid);
}

#[test]
fn a_set_passes_over_the_keys_it_cannot_read_and_counts_them() {
    let x = member(&jwk(RFC8037), "x");
    let text = format!(
        r#"{{"keys":[{{"kty":"OKP","crv":"X25519","x":"{x}","kid":"agree"}},7,{{"kty":"OKP","crv":"Ed25519","x":"{x}","kid":"a"}},{{"kty":"OKP","crv":"Ed25519","x":"{x}","kid":"a","use":"enc"}}]}}"#
    );
    let set = JwkSet::read(text.as_bytes()).unwrap();
    assert_eq!((set.len(), set.skipped()), (2, 2));
    assert_eq!(set.find("a").unwrap().usage(), None, "the first of that id");
    assert!(set.find("agree").is_none());
    assert!(set.skips("agree"), "a key passed over is known by its id");
    assert!(!set.skips("a") && !set.skips("other"));
    assert!(set.only().is_none(), "two keys were read");
    let empty = JwkSet::read(br#"{"keys":[]}"#).unwrap();
    assert!(empty.is_empty() && empty.only().is_none());
    let one = format!(
        r#"{{"keys":[{{"kty":"OKP","crv":"Ed448","x":"{x}"}},{{"kty":"OKP","crv":"Ed25519","x":"{x}","kid":"a"}}]}}"#
    );
    let set = JwkSet::read(one.as_bytes()).unwrap();
    assert_eq!(
        set.only().and_then(Jwk::id),
        Some("a"),
        "of those that were read"
    );
    assert!(!set.skips(""), "a member without an id is known by none");
}

#[test]
fn a_set_is_an_object_with_a_list_of_keys_within_its_limits() {
    for text in ["[]", "{}", r#"{"keys":{}}"#, "nope", r#"{"keys":null}"#] {
        assert_eq!(
            reason(JwkSet::read(text.as_bytes())),
            Reason::Json,
            "{text}"
        );
    }
    let x = member(&jwk(RFC8037), "x");
    let one = format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}"}}"#);
    let three = format!(r#"{{"keys":[{one},{one},{one}]}}"#);
    let limits = |bytes, keys| Limits::new().bytes(bytes).keys(keys);
    assert_eq!(
        JwkSet::read_within(three.as_bytes(), limits(three.len(), 3))
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        reason(JwkSet::read_within(
            three.as_bytes(),
            limits(three.len(), 2)
        )),
        Reason::TooLarge
    );
    assert_eq!(
        reason(JwkSet::read_within(
            three.as_bytes(),
            limits(three.len() - 1, 3)
        )),
        Reason::TooLarge
    );
    assert_eq!(Limits::default(), Limits::new());
    assert_eq!(Limits::new().most_bytes(), 256 * 1024);
    assert_eq!(Limits::new().most_keys(), 64);
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let nested = format!(r#"{{"keys":[{deep}]}}"#);
    assert_eq!(
        reason(JwkSet::read(nested.as_bytes())),
        Reason::Json,
        "too deep to parse"
    );
}

#[test]
fn rfc_7517_s_public_set_is_written_with_its_members_in_the_order_of_their_names() {
    let set = JwkSet::read(RFC7517_A1.as_bytes()).unwrap();
    let written = set.to_json();
    let ec = r#"{"crv":"P-256","kid":"1","kty":"EC","use":"enc","x":"MKBCTNIcKUSDii11ySs3526iDZ8AiTo7Tu6KPAqv7D4","y":"4Etl6SRW2YiLUrN5vfvVHuhp7x8PxltmWWlbbM4IFyM"}"#;
    assert!(written.starts_with(&format!(
        r#"{{"keys":[{ec},{{"alg":"RS256","e":"AQAB","kid":"2011-04-29","kty":"RSA","n":"0vx7ago"#
    )));
    assert!(written.ends_with(r#"JzKnqDKgw"}]}"#));
    let again = JwkSet::read(written.as_bytes()).unwrap();
    assert_eq!(
        again.to_json(),
        written,
        "a written set reads back as itself"
    );
}

#[test]
fn a_private_set_is_written_as_its_public_halves_alone() {
    let public = JwkSet::read(RFC7517_A1.as_bytes()).unwrap();
    let private = JwkSet::read(RFC7517_A2.as_bytes()).unwrap();
    let written = private.to_json();
    for member in ["\"d\"", "\"p\"", "\"q\"", "\"dp\"", "\"dq\"", "\"qi\""] {
        assert!(!written.contains(member), "{member} is written");
    }
    let keys: Vec<_> = JwkSet::read(written.as_bytes())
        .unwrap()
        .iter()
        .map(|key| key.public().cloned())
        .collect();
    let expected: Vec<_> = public.iter().map(|key| key.public().cloned()).collect();
    assert_eq!(keys, expected);
}

#[test]
fn a_shared_key_is_never_published() {
    let set = JwkSet::read(RFC7517_A3.as_bytes()).unwrap();
    assert_eq!(set.to_json(), r#"{"keys":[]}"#);
    assert!(set.iter().all(|key| key.to_public_json().is_none()));
    assert_eq!(JwkSet::default().to_json(), r#"{"keys":[]}"#);
}

#[test]
fn a_key_is_published_with_the_id_algorithm_and_use_it_is_given() {
    let key = PublicKey::from_pem(ED_SPKI).unwrap();
    let bare = Jwk::public_of(key.clone()).unwrap();
    assert_eq!(bare.to_public_json(), key.to_jwk());
    assert_eq!(
        (bare.id(), bare.algorithm(), bare.usage()),
        (None, None, None)
    );
    let named = bare
        .with_id("a \"quoted\"\nkey é")
        .with_algorithm(Algorithm::Ed25519)
        .with_usage("sig");
    let x = encode_x(&key);
    assert_eq!(
        named.to_public_json().unwrap(),
        format!(
            r#"{{"alg":"EdDSA","crv":"Ed25519","kid":"a \"quoted\"\nkey é","kty":"OKP","use":"sig","x":"{x}"}}"#
        )
    );
    assert!(named.fits(Algorithm::Ed25519));
    let unnamed = Jwk::public_of(key)
        .unwrap()
        .with_algorithm(Algorithm::EcdsaP256Sha384);
    assert_eq!(unnamed.algorithm(), None, "JWS gives it no name");
}

/// The `x` of an Ed25519 key's JWK.
fn encode_x(key: &PublicKey) -> String {
    let jwk: serde_json::Value = serde_json::from_str(&key.to_jwk().unwrap()).unwrap();
    jwk["x"].as_str().unwrap().to_owned()
}

#[test]
fn a_set_is_made_of_keys_in_the_order_they_are_given() {
    let ec = Jwk::public_of(PublicKey::from_pem(EC_SPKI).unwrap())
        .unwrap()
        .with_id("ec");
    let rsa = Jwk::public_of(PublicKey::from_pem(RSA_SPKI).unwrap())
        .unwrap()
        .with_id("rsa");
    let set = JwkSet::of([ec.clone()]).with(rsa.clone());
    assert_eq!(
        set.to_json(),
        format!(
            r#"{{"keys":[{},{}]}}"#,
            ec.to_public_json().unwrap(),
            rsa.to_public_json().unwrap()
        )
    );
    let ids: Vec<_> = set.iter().map(Jwk::id).collect();
    assert_eq!(ids, [Some("ec"), Some("rsa")]);
    assert_eq!(set.skipped(), 0);
}

#[test]
fn an_ml_dsa_key_has_no_jwk_to_publish() {
    let key = PublicKey::ml_dsa(KeyKind::MlDsa44, &[7; crate::ML_DSA_44_LENGTH]).unwrap();
    assert!(Jwk::public_of(key).is_none());
}

/// Bytes read as the text they are read as `serde_json` reads bytes: what
/// is not UTF-8, in a string or out of one, is no JSON, and what is reads
/// to the same value.
#[test]
fn json_is_read_from_bytes_as_serde_json_reads_bytes() {
    let cases: [&[u8]; 8] = [
        br#"{"kty":"oct","k":"AAAA"}"#,
        b"{\"kty\":\"oct\",\"k\":\"\xff\"}",
        b"{\"kty\":\"oct\",\"k\":\"\xc3\"}",
        b"\xef\xbb\xbf{}",
        b"{} \xff",
        br#"{"a":"\ud800"}"#,
        br#"[1,2.5e3,"\u00e9"]"#,
        b"",
    ];
    for bytes in cases {
        let from_bytes = serde_json::from_slice::<Value>(bytes).ok();
        assert_eq!(read_json(bytes), from_bytes, "{bytes:?}");
    }
    assert_eq!(read_json(br#"{"a":1}"#), Some(serde_json::json!({"a": 1})));
    assert_eq!(read_json(br#"{"a":1,"a":1}"#), None);
    // A name written twice is one name however it is escaped, and at any
    // depth.
    assert_eq!(read_json(br#"{"a":1,"\u0061":2}"#), None);
    assert_eq!(read_json(br#"[{"b":{"a":1,"a":2}}]"#), None);
    // A colon in a string is no member.
    assert_eq!(
        read_json(br#"{"a":"b:c"}"#),
        Some(serde_json::json!({"a": "b:c"}))
    );
    assert_eq!(
        reason(Jwk::read(b"{\"kty\":\"oct\",\"k\":\"\xff\"}")),
        Reason::Json
    );
    assert_eq!(reason(JwkSet::read(b"{\"keys\":[\"\xff\"]}")), Reason::Json);
    // Of two values under one name another reader may keep the first.
    let twice = r#"{"kty":"oct","k":"AAAA","k":"AAAB"}"#;
    assert_eq!(reason(Jwk::read(twice.as_bytes())), Reason::Json);
    let set = format!(r#"{{"keys":[{twice}]}}"#);
    assert_eq!(reason(JwkSet::read(set.as_bytes())), Reason::Json);
    let set = br#"{"keys":[],"keys":[]}"#;
    assert_eq!(reason(JwkSet::read(set)), Reason::Json);
}
