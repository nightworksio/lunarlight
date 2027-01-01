use std::future::ready;

use super::*;
use crate::VerifyingKey;
use crate::testing::{Constant, RFC7515_A1, RFC7515_A2, RFC8037, jwk, member, ready as answered};

/// A verifier that holds a signature of `good` and refuses Ed25519, so a
/// test sees what was handed to it and each of its answers.
struct Fake;

impl Verifier for Fake {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        let answer = if algorithm == Algorithm::Ed25519 {
            Err(CryptoError::Unsupported { algorithm })
        } else {
            assert!(matches!(key, VerifyingKey::Shared(_)));
            Ok(signature == b"good" && message.ends_with(b".e30"))
        };
        ready(answer)
    }
}

/// A token of `header` and `payload` as JSON, and `signature`.
fn token(header: &str, payload: &str, signature: &[u8]) -> String {
    compact(
        &signing_input(header.as_bytes(), payload.as_bytes()),
        signature,
    )
}

/// The set of the shared key of RFC 7515 A.1, named `id` where given.
fn shared(id: Option<&str>, more: &str) -> JwkSet {
    let k = member(&jwk(RFC7515_A1), "k");
    let kid = id.map(|id| format!(r#","kid":"{id}""#)).unwrap_or_default();
    let text = format!(r#"{{"keys":[{{"kty":"oct","k":"{k}"{kid}}}{more}]}}"#);
    JwkSet::read(text.as_bytes()).unwrap()
}

/// What a token says of itself is read where it is signed and says it as
/// a JSON object, whatever signs it.
#[test]
fn the_claims_a_signed_token_makes_are_read_unverified() {
    let claims = |token: &str| Compact::read(token).and_then(|read| read.unverified_claims());
    let said = claims(&token(r#"{"alg":"none"}"#, r#"{"aud":"x","n":1}"#, b"s")).unwrap();
    assert_eq!(said.get("aud"), Some(&Value::from("x")));
    assert_eq!(said.len(), 2);
    for refused in [
        token(r#"{"alg":"HS256"}"#, r#"{"aud":"x"}"#, b""),
        token(r#"{"alg":"HS256"}"#, r#"["x"]"#, b"s"),
        token(r#"{"alg":"HS256"}"#, "1", b"s"),
        token(r#"{"alg":"HS256"}"#, "{", b"s"),
        token(r#"{"alg":"HS256"}"#, "", b"s"),
    ] {
        assert_eq!(claims(&refused), Err(JwsError::Malformed), "{refused}");
    }
}

/// Of two values under one name one reader keeps the first and another the
/// last, so a token that holds two says nothing.
#[test]
fn claims_that_name_a_member_twice_are_refused_however_deep() {
    let claims = |payload: &str| {
        let token = token(r#"{"alg":"none"}"#, payload, b"s");
        Compact::read(&token).and_then(|read| read.unverified_claims())
    };
    // A colon and an escaped quote in a string, and one name in two objects.
    let said = claims(r#"{"a":{"a":":","b:":"\":"},"b":[{"a":1},{"a":"\\"}]}"#).unwrap();
    assert_eq!(said.len(), 2);
    assert_eq!(claims("{}"), Ok(Map::new()));
    for refused in [
        r#"{"aud":"x","aud":"x"}"#,
        r#"{"aud":"x","\u0061ud":"y"}"#,
        r#"{"a":{"b":1,"b":2}}"#,
        r#"{"a":[{"b":1,"b":2}]}"#,
        r#"{"a":{"b":1,"b":2},"a":1}"#,
    ] {
        assert_eq!(claims(refused), Err(JwsError::Malformed), "{refused}");
    }
}

/// A header that names a member twice is read by nobody, however deep it
/// does: which `alg` or `kid` counts would be the reader's choice.
#[test]
fn a_header_that_names_a_member_twice_is_refused() {
    for refused in [
        r#"{"alg":"none","alg":"HS256"}"#,
        r#"{"alg":"HS256","\u0061lg":"HS256"}"#,
        r#"{"alg":"HS256","jwk":{"kty":"oct","kty":"oct"}}"#,
    ] {
        let token = token(refused, "{}", b"s");
        let read = Compact::read(&token).map(drop);
        assert_eq!(read, Err(JwsError::Malformed), "{refused}");
    }
}

#[test]
fn the_signing_input_and_the_token_are_written_in_base64url() {
    let input = signing_input(b"{\"alg\":\"HS256\"}", &[0xfb, 0xff]);
    assert_eq!(input, "eyJhbGciOiJIUzI1NiJ9.-_8");
    assert_eq!(compact(&input, &[0xfa]), "eyJhbGciOiJIUzI1NiJ9.-_8.-g");
}

#[test]
fn a_token_is_signed_through_the_signer_and_held_as_a_secret() {
    let set = shared(None, "");
    let key = set.only().unwrap().signing().unwrap();
    let signed = answered(sign(&Constant, Algorithm::HmacSha256, key, b"{}", b"{}")).unwrap();
    assert_eq!(
        signed.expose(),
        &format!("e30.e30.{}", encode_base64url(b"signed:e30.e30"))
    );
    assert!(!format!("{signed:?}").contains("e30"));
    let refused = answered(sign(&Constant, Algorithm::Ed25519, key, b"{}", b"{}"));
    assert_eq!(refused.unwrap_err().kind(), "wrong_key");
}

#[test]
fn a_published_token_is_read_into_its_parts() {
    for fixture in [RFC7515_A1, RFC7515_A2, RFC8037] {
        let input = member(fixture, "input");
        let written = format!("{input}.{}", member(fixture, "signature"));
        let read = Compact::read(&written).unwrap();
        assert_eq!(read.signing_input(), input);
        let (head, body) = input.split_once('.').unwrap();
        assert_eq!(read.payload(), decode_base64url(body).unwrap());
        assert_eq!(
            read.signature(),
            decode_base64url(&member(fixture, "signature")).unwrap()
        );
        let named = Algorithm::from_jws(&member(fixture, "algorithm")).unwrap();
        assert_eq!(read.algorithm(&Algorithm::ALL), Ok(named), "{head}");
        assert_eq!(read.key_id(), None);
    }
}

#[test]
fn a_token_out_of_its_form_is_malformed() {
    let good = token(r#"{"alg":"HS256"}"#, "{}", b"good");
    assert!(Compact::read(&good).is_ok());
    for written in [
        "",
        "e30",
        "e30.e30",
        "e30.e30.e30.e30",
        "e30=.e30.Z29vZA",
        "e30.e30=.Z29vZA",
        "e30.e30.Z29vZA=",
        "e30.e3+.Z29vZA",
        "e31.e30.Z29vZA",
        "W10.e30.Z29vZA",
        "bm9wZQ.e30.Z29vZA",
        &token(r#"{"alg":"HS256","kid":1}"#, "{}", b"good"),
        &token(r#"{"alg":"HS256","kid":null}"#, "{}", b"good"),
        &token(r#"{"alg":"HS256","kid":["one"]}"#, "{}", b"good"),
    ] {
        assert_eq!(
            Compact::read(written).unwrap_err(),
            JwsError::Malformed,
            "{written}"
        );
    }
    assert!(Compact::read_within(&good, good.len()).is_ok());
    assert_eq!(
        Compact::read_within(&good, good.len() - 1).unwrap_err(),
        JwsError::Malformed
    );
    let too_long = token(r#"{"alg":"HS256"}"#, &"7".repeat(MOST_COMPACT_BYTES), b"");
    assert_eq!(Compact::read(&too_long).unwrap_err(), JwsError::Malformed);
}

#[test]
fn the_algorithm_is_one_the_caller_accepts_and_nothing_is_critical() {
    let accepted = [Algorithm::RsaPkcs1Sha256, Algorithm::Ed25519];
    for (header, expected) in [
        (r#"{"alg":"RS256"}"#, Ok(Algorithm::RsaPkcs1Sha256)),
        (r#"{"alg":"EdDSA"}"#, Ok(Algorithm::Ed25519)),
        (r#"{"alg":"Ed25519"}"#, Ok(Algorithm::Ed25519)),
        (r#"{"alg":"HS256"}"#, Err(JwsError::Algorithm)),
        (r#"{"alg":"none"}"#, Err(JwsError::Algorithm)),
        (r#"{"alg":"rs256"}"#, Err(JwsError::Algorithm)),
        (r#"{"alg":7}"#, Err(JwsError::Algorithm)),
        ("{}", Err(JwsError::Algorithm)),
        (r#"{"alg":"RS256","crit":[]}"#, Err(JwsError::Critical)),
        (
            r#"{"alg":"RS256","crit":["exp"],"exp":1}"#,
            Err(JwsError::Critical),
        ),
        // Asked first, so an extension is told whatever the algorithm is.
        (r#"{"alg":"HS256","crit":["b64"]}"#, Err(JwsError::Critical)),
    ] {
        let written = token(header, "{}", b"");
        let read = Compact::read(&written).unwrap();
        assert_eq!(read.algorithm(&accepted), expected, "{header}");
    }
}

#[test]
fn the_key_is_the_one_named_or_the_only_one_and_fits_the_algorithm() {
    let named = token(r#"{"alg":"HS256","kid":"one"}"#, "{}", b"");
    let unnamed = token(r#"{"alg":"HS256"}"#, "{}", b"");
    let elsewhere = token(r#"{"alg":"HS256","kid":"gone"}"#, "{}", b"");
    let read = |written| Compact::read(written).unwrap();
    let hs = Algorithm::HmacSha256;
    let one = shared(Some("one"), "");
    assert_eq!(read(&named).key(&one, hs).unwrap().id(), Some("one"));
    assert_eq!(read(&unnamed).key(&one, hs).unwrap().id(), Some("one"));
    assert_eq!(
        read(&elsewhere).key(&one, hs).unwrap_err(),
        JwsError::UnknownKey
    );
    assert_eq!(
        read(&named)
            .key(&one, Algorithm::RsaPkcs1Sha256)
            .unwrap_err(),
        JwsError::UnfitKey
    );
    let x = member(&jwk(RFC8037), "x");
    let skipping = shared(
        Some("one"),
        &format!(r#",{{"kty":"OKP","crv":"X25519","x":"{x}","kid":"gone"}}"#),
    );
    assert_eq!(
        read(&elsewhere).key(&skipping, hs).unwrap_err(),
        JwsError::UnusableKey
    );
    assert_eq!(
        read(&unnamed).key(&skipping, hs).unwrap().id(),
        Some("one"),
        "a member passed over does not count",
    );
    let two = shared(
        Some("one"),
        &format!(r#",{{"kty":"OKP","crv":"Ed25519","x":"{x}","kid":"two"}}"#),
    );
    assert_eq!(
        read(&unnamed).key(&two, hs).unwrap_err(),
        JwsError::UnknownKey
    );
    let k = member(&jwk(RFC7515_A1), "k");
    for member in [r#""use":"enc""#, r#""alg":"HS384""#] {
        let text = format!(r#"{{"keys":[{{"kty":"oct","k":"{k}",{member}}}]}}"#);
        let set = JwkSet::read(text.as_bytes()).unwrap();
        assert_eq!(
            read(&unnamed).key(&set, hs).unwrap_err(),
            JwsError::UnfitKey,
            "{member}"
        );
    }
}

#[test]
fn a_signature_is_checked_through_the_verifier() {
    let set = shared(None, "");
    let key = set.only().unwrap();
    let good = token(r#"{"alg":"HS256"}"#, "{}", b"good");
    let bad = token(r#"{"alg":"HS256"}"#, "{}", b"bad");
    let read = |written| Compact::read(written).unwrap();
    let hs = Algorithm::HmacSha256;
    assert_eq!(answered(read(&good).verify(&Fake, hs, key)), Ok(()));
    assert_eq!(
        answered(read(&bad).verify(&Fake, hs, key)),
        Err(JwsError::WrongSignature)
    );
    assert_eq!(
        answered(read(&good).verify(&Fake, Algorithm::Ed25519, key)),
        Err(JwsError::UnfitKey),
        "a key that does not fit is not handed to the verifier",
    );
    let longest = token(r#"{"alg":"HS256"}"#, "{}", &[0; MOST_SIGNATURE_BYTES]);
    let long = token(r#"{"alg":"HS256"}"#, "{}", &[0; MOST_SIGNATURE_BYTES + 1]);
    assert_eq!(
        answered(read(&longest).verify(&Fake, hs, key)),
        Err(JwsError::WrongSignature),
        "the longest signature there is is checked",
    );
    assert_eq!(
        answered(read(&long).verify(&Fake, hs, key)),
        Err(JwsError::Malformed),
        "a longer one is no signature, whatever the key",
    );
    let x = member(&jwk(RFC8037), "x");
    let text = format!(r#"{{"keys":[{{"kty":"OKP","crv":"Ed25519","x":"{x}"}}]}}"#);
    let ed = JwkSet::read(text.as_bytes()).unwrap();
    assert_eq!(
        answered(read(&good).verify(&Fake, Algorithm::Ed25519, ed.only().unwrap())),
        Err(JwsError::UnusableKey),
        "a verifier that refuses is a key that cannot be used",
    );
}

/// A verifier that holds a signature of `good`, whatever the key.
struct Good;

impl Verifier for Good {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(signature == b"good"))
    }
}

/// A key a token names is asked its size before its signature: one below
/// the floor is a key that cannot be used, and one between it and the bits
/// the caller asks for a key it does not take.
#[test]
fn a_signature_is_checked_by_the_key_of_a_set_that_is_long_enough() {
    let rsa = |n: &[u8]| {
        let n = encode_base64url(n);
        let text = format!(r#"{{"keys":[{{"kty":"RSA","kid":"one","n":"{n}","e":"AQAB"}}]}}"#);
        JwkSet::read(text.as_bytes()).unwrap()
    };
    let signed = |signature| token(r#"{"alg":"RS256","kid":"one"}"#, "{}", signature);
    let check = |written: &str, keys: &JwkSet, fewest| {
        let read = Compact::read(written).unwrap();
        let rs = Algorithm::RsaPkcs1Sha256;
        answered(read.verify_among(&Good, keys, rs, 2041, fewest))
    };
    let (good, bad) = (signed(b"good"), signed(b"bad"));
    // A modulus of 256 bytes whose first is 1 has 2041 bits.
    let mut shortest = [0xC5; 256];
    shortest[0] = 1;
    let (shortest, longer) = (rsa(&shortest), rsa(&[0xC5; 384]));
    assert_eq!(check(&good, &shortest, 2041), Ok(()));
    assert_eq!(check(&bad, &shortest, 2041), Err(JwsError::WrongSignature));
    assert_eq!(check(&good, &shortest, 3072), Err(JwsError::UnfitKey));
    assert_eq!(check(&good, &longer, 3072), Ok(()));
    let short = rsa(&[0xC5; 255]);
    assert_eq!(check(&good, &short, 2041), Err(JwsError::UnusableKey));
    assert_eq!(check(&good, &short, 3072), Err(JwsError::UnusableKey));
    let other = token(r#"{"alg":"RS256","kid":"two"}"#, "{}", b"good");
    assert_eq!(check(&other, &longer, 2041), Err(JwsError::UnknownKey));
    // A shared key has no public half to measure.
    let hs = token(r#"{"alg":"HS256"}"#, "{}", b"good");
    let read = Compact::read(&hs).unwrap();
    let keys = shared(None, "");
    assert_eq!(
        answered(read.verify_among(&Good, &keys, Algorithm::HmacSha256, 2041, 2041)),
        Err(JwsError::UnusableKey)
    );
}

#[test]
fn a_token_shows_its_algorithm_and_key_and_nothing_it_says() {
    let written = token(
        r#"{"alg":"HS256","kid":"one"}"#,
        r#"{"sub":"someone"}"#,
        b"good",
    );
    let shown = format!("{:?}", Compact::read(&written).unwrap());
    assert!(shown.contains("HS256") && shown.contains("one"), "{shown}");
    assert!(
        !shown.contains("someone") && !shown.contains("eyJ"),
        "{shown}"
    );
}

#[test]
fn each_refusal_has_its_name_and_a_sentence() {
    for (error, kind) in [
        (JwsError::Malformed, "malformed"),
        (JwsError::Algorithm, "algorithm"),
        (JwsError::Critical, "critical"),
        (JwsError::UnknownKey, "unknown_key"),
        (JwsError::UnfitKey, "unfit_key"),
        (JwsError::UnusableKey, "unusable_key"),
        (JwsError::WrongSignature, "wrong_signature"),
    ] {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().starts_with("the "), "{error}");
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("crypto.jws.{kind}")
        );
    }
}
