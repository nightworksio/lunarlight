use std::future::ready;

use super::*;
use crate::jws::Compact;
use crate::testing::{
    EC_PKCS8, EC_SEC1, ED_PKCS8, RFC7515_A3, RSA_PKCS8, base64, json, ready as answered,
};

/// A signer that signs every message as `signed:` and the message, so a
/// test reads what was signed out of the signature.
struct Constant;

impl Signer for Constant {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        assert_eq!(algorithm, Algorithm::EcdsaP256Sha256);
        ready(
            key.fitting(algorithm)
                .map(|_| [b"signed:".as_slice(), message].concat()),
        )
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused {
            name: key.name().map(str::to_owned),
        }))
    }
}

/// A signer that refuses every key, as one does whose halves differ.
struct Refusing;

impl Signer for Refusing {
    fn sign(
        &self,
        _: Algorithm,
        key: SigningKey<'_>,
        _: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Err(CryptoError::Refused {
            name: key.name().map(str::to_owned),
        }))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused {
            name: key.name().map(str::to_owned),
        }))
    }
}

/// The member `name` of RFC 7515 A.3's JWK.
fn coordinate(name: &str) -> String {
    json(RFC7515_A3)["jwk"][name].as_str().unwrap().to_owned()
}

/// RFC 7515 A.3's public point, in base64url.
fn point() -> String {
    let mut point = vec![0x04];
    point.extend(URL_SAFE_NO_PAD.decode(coordinate("x")).unwrap());
    point.extend(URL_SAFE_NO_PAD.decode(coordinate("y")).unwrap());
    URL_SAFE_NO_PAD.encode(point)
}

/// RFC 7515 A.3's key, from the pair, named `vapid`.
fn key() -> VapidKey {
    VapidKey::from_base64url(&point(), &Secret::named("vapid", coordinate("d"))).unwrap()
}

fn pkcs8(body: &str) -> PrivateKey {
    PrivateKey::from_pkcs8(Secret::named("pem", base64(body))).unwrap()
}

fn subject() -> Subject {
    Subject::new("mailto:push@example.com").unwrap()
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

#[test]
fn a_key_is_read_with_the_point_it_carries() {
    let from_pkcs8 = VapidKey::new(pkcs8(EC_PKCS8)).unwrap();
    let from_sec1 =
        VapidKey::new(PrivateKey::from_sec1(&Secret::named("sec1", base64(EC_SEC1))).unwrap())
            .unwrap();
    for read in [&from_pkcs8, &from_sec1] {
        assert_eq!(read.application_server_key(), point());
        assert_eq!(read.public(), key().public());
        assert_eq!(read.private().kind(), KeyKind::Ec(Curve::P256));
    }
}

#[test]
fn a_key_of_another_kind_signs_no_token() {
    for body in [RSA_PKCS8, ED_PKCS8] {
        assert_eq!(pkcs8(body).ec_point(), None);
        assert_eq!(VapidKey::new(pkcs8(body)).unwrap_err(), VapidError::Curve);
    }
}

#[test]
fn a_key_written_without_its_point_is_unpaired() {
    let scalar = URL_SAFE_NO_PAD.decode(coordinate("d")).unwrap();
    let mut key = vec![0x30, 0x25, 0x02, 0x01, 0x01, 0x04, 0x20];
    key.extend(&scalar);
    let mut der = vec![0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07];
    der.extend([0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08]);
    der.extend([0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x27]);
    der.extend(key);
    let private = PrivateKey::from_pkcs8(Secret::new(der)).unwrap();
    assert_eq!(VapidKey::new(private).unwrap_err(), VapidError::Unpaired);
}

#[test]
fn the_pair_is_written_into_a_key_that_carries_its_point() {
    let key = key();
    assert_eq!(key.application_server_key(), point());
    assert_eq!(key.private().name(), Some("vapid"));
    assert_eq!(
        key.private().ec_point(),
        Some(URL_SAFE_NO_PAD.decode(point()).unwrap())
    );
    assert_eq!(
        VapidKey::new(key.private().clone()).unwrap().public(),
        key.public()
    );
}

#[test]
fn a_pair_that_is_not_one_is_refused_naming_the_secret_where_it_is_the_scalar() {
    let scalar = Secret::named("vapid", coordinate("d"));
    let refused = |public: &str, private: &Secret<String>| {
        let error = VapidKey::from_base64url(public, private).unwrap_err();
        (error.reason(), error.name().map(str::to_owned))
    };
    assert_eq!(refused("not base64url!", &scalar), (Reason::Encoding, None));
    assert_eq!(refused("BAAA", &scalar), (Reason::Invalid, None));
    let compressed = URL_SAFE_NO_PAD.encode([0x02; 33]);
    assert_eq!(refused(&compressed, &scalar), (Reason::Unsupported, None));
    let named = Some("vapid".to_owned());
    let bad = Secret::named("vapid", "not base64url!".to_owned());
    assert_eq!(refused(&point(), &bad), (Reason::Encoding, named.clone()));
    let short = Secret::named("vapid", URL_SAFE_NO_PAD.encode([1; 31]));
    assert_eq!(refused(&point(), &short), (Reason::Invalid, named));
    let unnamed = Secret::new(URL_SAFE_NO_PAD.encode([1; 33]));
    assert_eq!(refused(&point(), &unnamed), (Reason::Invalid, None));
}

#[test]
fn a_key_shows_its_public_half_and_never_its_private_one() {
    let key = key();
    let shown = format!("{key:?}");
    assert!(shown.starts_with("VapidKey { public: "), "{shown}");
    assert!(shown.contains(&point()), "{shown}");
    assert!(!shown.contains(&coordinate("d")), "{shown}");
    assert_eq!(key.to_string(), key.private().to_string());
    assert!(!key.to_string().contains(&coordinate("d")));
}

#[test]
fn a_contact_is_a_mailbox_or_a_site() {
    for text in [
        "mailto:push@example.com",
        "mailto:a@b",
        "https://example.com",
        "https://example.com:8443/contact?about=push#form",
        "https://[::1]",
    ] {
        assert_eq!(Subject::new(text).unwrap().as_str(), text);
    }
    let longest = format!("mailto:{}@example.com", "a".repeat(MOST_SUBJECT_BYTES - 19));
    assert_eq!(longest.len(), MOST_SUBJECT_BYTES);
    assert!(Subject::new(&longest).is_ok());
    for text in [
        String::new(),
        "mailto:".to_owned(),
        "mailto:@example.com".to_owned(),
        "mailto:push@".to_owned(),
        "mailto:push.example.com".to_owned(),
        "MAILTO:push@example.com".to_owned(),
        "push@example.com".to_owned(),
        "http://example.com".to_owned(),
        "HTTPS://example.com".to_owned(),
        "https://".to_owned(),
        "https:///contact".to_owned(),
        "https://user@example.com".to_owned(),
        "https://exa mple.com".to_owned(),
        "mailto:\"push\"@example.com".to_owned(),
        "https://example.com/\\".to_owned(),
        "https://example.com/{x}".to_owned(),
        "mailto:pu\u{e9}@example.com".to_owned(),
        format!("{longest}m"),
    ] {
        assert_eq!(Subject::new(&text), Err(VapidError::Subject), "{text}");
    }
}

#[test]
fn the_claims_are_written_as_rfc_8292_writes_its_example() {
    let claims = Claims::new(
        "https://push.example.net",
        &subject(),
        at(1_453_480_568),
        LIFETIME,
    )
    .unwrap();
    assert_eq!(claims.audience(), "https://push.example.net");
    assert_eq!(claims.expires(), 1_453_523_768);
    assert_eq!(claims.subject(), &subject());
    assert_eq!(
        claims.payload(),
        r#"{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}"#
    );
}

#[test]
fn the_audience_is_an_origin_over_https() {
    let claims = |audience: &str| Claims::new(audience, &subject(), at(0), LIFETIME);
    assert!(claims("https://localhost:8443").is_ok());
    assert!(claims("https://[::1]").is_ok());
    let longest = format!("https://{}", "a".repeat(MOST_AUDIENCE_BYTES - 8));
    assert!(claims(&longest).is_ok());
    for audience in [
        "https://push.example.net/",
        "https://push.example.net/wpush/v2/abc",
        "https://push.example.net?a",
        "https://push.example.net#a",
        "http://push.example.net",
        "https://",
        "https://user@push.example.net",
        "https://push example.net",
        "https://push.example.net\"",
        "push.example.net",
        &format!("{longest}a"),
    ] {
        assert_eq!(claims(audience), Err(VapidError::Audience), "{audience}");
    }
}

#[test]
fn a_token_lasts_a_second_to_a_day() {
    let expires = |lifetime: Duration| {
        Claims::new("https://push.example.net", &subject(), at(1000), lifetime)
            .map(|claims| claims.expires())
    };
    assert_eq!(expires(Duration::from_secs(1)), Ok(1001));
    assert_eq!(expires(Duration::from_millis(1999)), Ok(1001));
    assert_eq!(expires(MOST_LIFETIME), Ok(1000 + 86_400));
    for lifetime in [
        Duration::ZERO,
        Duration::from_millis(999),
        MOST_LIFETIME + Duration::from_nanos(1),
        Duration::MAX,
    ] {
        assert_eq!(expires(lifetime), Err(VapidError::Lifetime), "{lifetime:?}");
    }
}

#[test]
fn now_is_rounded_down_to_its_second() {
    let expires = |now: Timestamp| {
        Claims::new(
            "https://push.example.net",
            &subject(),
            now,
            Duration::from_secs(1),
        )
        .unwrap()
        .expires()
    };
    assert_eq!(expires(Timestamp::new(1, 500_000_000).unwrap()), 2);
    assert_eq!(expires(Timestamp::new(-1, -500_000_000).unwrap()), -1);
    assert_eq!(expires(Timestamp::new(-1, 0).unwrap()), 0);
}

#[test]
fn a_token_is_the_header_and_the_claims_signed_with_es256() {
    let key = key();
    let claims = Claims::new(
        "https://push.example.net",
        &subject(),
        at(1_453_480_568),
        LIFETIME,
    )
    .unwrap();
    let token = answered(token(&Constant, &key, &claims)).unwrap();
    let read = Compact::read(token.expose()).unwrap();
    assert_eq!(read.member("typ"), Some("JWT"));
    assert_eq!(read.member("alg"), Some("ES256"));
    assert_eq!(read.payload(), claims.payload().as_bytes());
    let expected = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(HEADER),
        URL_SAFE_NO_PAD.encode(claims.payload())
    );
    assert_eq!(read.signing_input(), expected);
    assert_eq!(read.signature(), format!("signed:{expected}").as_bytes());
    assert!(!format!("{token:?}").contains(&expected));
}

#[test]
fn a_signer_that_refuses_the_key_signs_no_token() {
    let claims = Claims::new("https://push.example.net", &subject(), at(0), LIFETIME).unwrap();
    assert_eq!(
        answered(token(&Refusing, &key(), &claims)).unwrap_err(),
        CryptoError::Refused {
            name: Some("vapid".to_owned())
        }
    );
}

#[test]
fn the_authorization_carries_the_token_and_the_public_half() {
    let key = key();
    let header = authorization(&Secret::new("a.b.c".to_owned()), &key);
    assert_eq!(header.expose(), &format!("vapid t=a.b.c, k={}", point()));
    assert!(!format!("{header:?}").contains("a.b.c"));
}

#[test]
fn each_refusal_has_its_name_and_says_what_is_wrong() {
    let cases = [
        (VapidError::Curve, "curve", "P-256"),
        (VapidError::Unpaired, "unpaired", "public half"),
        (VapidError::Subject, "subject", "mailto:"),
        (VapidError::Audience, "audience", "origin"),
        (VapidError::Lifetime, "lifetime", "24 hours"),
    ];
    for (error, kind, says) in cases {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().contains(says), "{error}");
    }
    assert!(VapidError::Subject.to_string().contains("512 bytes"));
    assert!(VapidError::Audience.to_string().contains("512 bytes"));
}
