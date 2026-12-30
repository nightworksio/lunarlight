use std::future::ready;

use lunarlight_crypto::{CryptoError, PublicKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};

use super::*;
use crate::scheme::Part;
use crate::vendors;
use crate::{Keys, Refused, Verified};

const SECRET: &str = "an invented signing secret";

fn at() -> Timestamp {
    Timestamp::from_second(1_800_000_000).unwrap()
}

/// The pure implementation of the ports, which answers at once.
fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

fn sign_with(
    scheme: &Scheme<'_>,
    key: SendingKey<'_>,
    outgoing: &Outgoing<'_>,
) -> Result<SignedHeaders, Unsigned> {
    answered(sign(&crypto(), scheme, key, outgoing)).unwrap()
}

fn signed(scheme: &Scheme<'_>, outgoing: &Outgoing<'_>) -> Result<SignedHeaders, Unsigned> {
    sign_with(
        scheme,
        SendingKey::Shared(&Key::new(Secret::new(SECRET))),
        outgoing,
    )
}

fn verify(
    scheme: &Scheme<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    now: Timestamp,
) -> Result<Verified, Refused> {
    let clock = StoppedClock::at(now);
    answered(crate::verify(
        &crypto(),
        scheme,
        headers,
        body,
        keys,
        &clock,
    ))
    .unwrap()
}

fn verify_sent(
    scheme: &Scheme<'_>,
    sent: Sent<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    now: Timestamp,
) -> Result<Verified, Refused> {
    answered(crate::verify_sent(
        &crypto(),
        scheme,
        sent,
        headers,
        body,
        keys,
        &StoppedClock::at(now),
    ))
    .unwrap()
}

fn received(headers: &SignedHeaders) -> Headers {
    Headers::received(
        headers
            .headers()
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    )
}

#[test]
fn a_stamped_delivery_carries_its_time_and_is_accepted() {
    let scheme = Scheme::stamped("x-signature");
    let written = signed(&scheme, &Outgoing::new(b"{}", at())).unwrap();
    assert_eq!(written.headers().len(), 1, "{written:?}");
    let (name, value) = &written.headers()[0];
    assert_eq!(name, "x-signature");
    assert!(value.starts_with("t=1800000000,v1="), "{value}");
    let keys = Keys::from(Secret::new(SECRET));
    assert!(verify(&scheme, &received(&written), b"{}", &keys, at()).is_ok());
}

#[test]
fn a_stamp_may_name_its_signature_by_another_label() {
    let scheme = Scheme::stamped_labelled("x-hub-signature", "sha256");
    let written = signed(&scheme, &Outgoing::new(b"{}", at())).unwrap();
    assert_eq!(written.headers().len(), 1, "{written:?}");
    let (name, value) = &written.headers()[0];
    assert_eq!(name, "x-hub-signature");
    assert!(value.starts_with("t=1800000000,sha256="), "{value}");
    let keys = Keys::from(Secret::new(SECRET));
    assert!(verify(&scheme, &received(&written), b"{}", &keys, at()).is_ok());
    let as_v1 = Scheme::stamped("x-hub-signature");
    assert!(verify(&as_v1, &received(&written), b"{}", &keys, at()).is_err());
}

#[test]
fn a_label_no_delivery_can_carry_is_not_signed_under() {
    for label in ["", "t", "v1,v2", "v1=v2"] {
        let scheme = Scheme::stamped_labelled("x-signature", label);
        assert_eq!(
            signed(&scheme, &Outgoing::new(b"{}", at())),
            Err(Unsigned::Label),
            "{label}"
        );
        assert_eq!(Unsigned::Label.kind(), "label");
        assert_eq!(
            Unsigned::Label.to_string(),
            "the scheme names its signatures by a label no delivery can carry"
        );
        let keys = Keys::from(Secret::new(SECRET));
        let headers = Headers::received([("x-signature", "t=1800000000,t=00")]);
        let refused = verify(&scheme, &headers, b"{}", &keys, at()).unwrap_err();
        assert_eq!(refused.kind(), "malformed", "{label}");
    }
}

#[test]
fn a_signature_carried_in_the_body_or_as_credentials_is_not_signed() {
    for carried in [
        Carried::Field("signature"),
        Carried::AuthScheme { name: "Bearer" },
    ] {
        let scheme = Scheme {
            carried,
            ..Scheme::stamped("x-signature")
        };
        assert_eq!(
            signed(&scheme, &Outgoing::new(b"{}", at())),
            Err(Unsigned::Presented),
            "{carried:?}"
        );
    }
}

#[test]
fn forgejo_writes_gitea_s_header_beside_its_own() {
    let written = signed(&vendors::FORGEJO_GITEA, &Outgoing::new(b"{}", at())).unwrap();
    let names: Vec<&str> = written
        .headers()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["x-forgejo-signature", "x-gitea-signature"]);
    assert_eq!(written.headers()[0].1, written.headers()[1].1);
}

#[test]
fn a_scheme_that_signs_nothing_is_not_signed() {
    for scheme in [
        vendors::GITLAB_TOKEN,
        vendors::GOOGLE_ADS,
        vendors::MATRIX_APPSERVICE,
    ] {
        assert_eq!(
            signed(&scheme, &Outgoing::new(b"{}", at())),
            Err(Unsigned::Presented)
        );
    }
}

#[test]
fn a_text_encoding_writes_no_signature() {
    let scheme = Scheme::body("x-signature", "", Hash::Sha256, Encoding::Text);
    assert_eq!(
        signed(&scheme, &Outgoing::new(b"", at())),
        Err(Unsigned::Encoding)
    );
}

#[test]
fn a_key_of_the_wrong_kind_is_refused() {
    let private = PrivateKey::from_ed25519(&Secret::new(vec![7; 32])).unwrap();
    let outgoing = Outgoing::new(b"", at());
    assert_eq!(
        sign_with(
            &vendors::GITHUB,
            SendingKey::Private(&private, None),
            &outgoing
        ),
        Err(Unsigned::WrongKey)
    );
    assert_eq!(
        signed(&vendors::DISCORD, &outgoing),
        Err(Unsigned::WrongKey)
    );
    assert!(
        sign_with(
            &vendors::DISCORD,
            SendingKey::Private(&private, None),
            &outgoing
        )
        .is_ok()
    );
    assert_eq!(
        sign_with(
            &vendors::STANDARD_WEBHOOKS_ASYMMETRIC,
            SendingKey::Private(&private, None),
            &outgoing.id("msg_1")
        ),
        Err(Unsigned::NoKeyId)
    );
}

#[test]
fn a_key_the_scheme_cannot_read_is_refused() {
    let outgoing = Outgoing::new(b"", at()).id("msg_1");
    for secret in ["", "whsec_not base64!"] {
        let key = Key::new(Secret::new(secret));
        assert_eq!(
            sign_with(
                &vendors::STANDARD_WEBHOOKS,
                SendingKey::Shared(&key),
                &outgoing
            ),
            Err(Unsigned::UnusableKey),
            "{secret:?}"
        );
    }
}

#[test]
fn an_id_that_cannot_be_signed_is_refused() {
    let outgoing = Outgoing::new(b"", at());
    for id in [None, Some(""), Some("a.b")] {
        let outgoing = id.map_or(outgoing, |id| outgoing.id(id));
        assert_eq!(
            signed(&vendors::STANDARD_WEBHOOKS, &outgoing),
            Err(Unsigned::NoId),
            "{id:?}"
        );
    }
    let key = Key::new(Secret::new("whsec_c2VjcmV0"));
    let written = sign_with(
        &vendors::STANDARD_WEBHOOKS,
        SendingKey::Shared(&key),
        &outgoing.id("msg_1"),
    )
    .unwrap();
    let names: Vec<&str> = written
        .headers()
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        ["webhook-signature", "webhook-timestamp", "webhook-id"]
    );
}

#[test]
fn an_id_a_header_cannot_hold_is_refused_and_one_it_can_is_written_as_it_is() {
    let key = Key::new(Secret::new("whsec_c2VjcmV0"));
    let sign = |id| {
        sign_with(
            &vendors::STANDARD_WEBHOOKS,
            SendingKey::Shared(&key),
            &Outgoing::new(b"{}", at()).id(id),
        )
    };
    for id in [
        "msg_1\r\nx-injected: 1",
        "msg_1\n",
        "\rmsg_1",
        "msg\u{0}1",
        "msg\u{1}1",
        "msg\u{7f}1",
        " msg_1",
        "msg_1\t",
        "msg_\u{e9}",
    ] {
        assert_eq!(sign(id), Err(Unsigned::Unwritable), "{id:?}");
    }
    // An id that cannot be signed is refused as that first.
    assert_eq!(sign("a.b\n"), Err(Unsigned::NoId));
    for id in ["msg 1", "msg\t1"] {
        let written = sign(id).unwrap();
        assert_eq!(
            written.headers()[2],
            ("webhook-id".to_owned(), id.to_owned())
        );
    }
    // An id no scheme signs is not written, and so not held to the rule.
    assert!(signed(&vendors::GITHUB, &Outgoing::new(b"", at()).id("a\nb")).is_ok());
}

#[test]
fn a_key_s_id_or_a_scheme_a_header_cannot_hold_is_refused() {
    let key = Key::new(Secret::new(SECRET)).with_id("k1\r\nx-injected: 1");
    let sent = Sent::new("POST", "https://hooks.example/sms");
    let outgoing = Outgoing::new(b"a=1", at()).sent(sent);
    assert_eq!(
        sign_with(&vendors::TWILIO, SendingKey::Shared(&key), &outgoing),
        Err(Unsigned::Unwritable)
    );
    // An id that the header of settings would read as settings of its own.
    for id in ["k1,algorithm=HMAC_SHA1", "k1=k2", ",", "="] {
        let key = Key::new(Secret::new(SECRET)).with_id(id);
        assert_eq!(
            sign_with(&vendors::TWILIO, SendingKey::Shared(&key), &outgoing),
            Err(Unsigned::Unwritable),
            "{id:?}"
        );
    }
    let outgoing = Outgoing::new(b"a=1", at());
    for scheme in [
        Scheme::body("x-signature\r\nx-injected", "", Hash::Sha256, Encoding::Hex),
        Scheme::body("x signature", "", Hash::Sha256, Encoding::Hex),
        Scheme::body("", "", Hash::Sha256, Encoding::Hex),
        Scheme::body("x-signature", "sha256=\n", Hash::Sha256, Encoding::Hex),
        Scheme::body("x-signature", " sha256=", Hash::Sha256, Encoding::Hex),
        Scheme::stamped("x-signature\n"),
        Scheme::stamped_labelled("x-signature", "v1\r\nx-injected: 1"),
    ] {
        assert_eq!(signed(&scheme, &outgoing), Err(Unsigned::Unwritable));
    }
    let spaced = Scheme::body("x-signature", "sha256 ", Hash::Sha256, Encoding::Hex);
    assert!(signed(&spaced, &outgoing).is_ok());
}

#[test]
fn a_scheme_that_signs_the_address_needs_it() {
    let outgoing = Outgoing::new(b"a=1", at());
    assert_eq!(
        signed(&vendors::TWILIO, &outgoing),
        Err(Unsigned::Unaddressed)
    );
    let sent = Sent::new("POST", "https://hooks.example/sms");
    let written = signed(&vendors::TWILIO, &outgoing.sent(sent)).unwrap();
    let keys = Keys::from(Secret::new(SECRET));
    assert!(
        verify_sent(
            &vendors::TWILIO,
            sent,
            &received(&written),
            b"a=1",
            &keys,
            at()
        )
        .is_ok()
    );
}

#[test]
fn a_twilio_key_with_an_id_is_named_and_signs_with_sha_256() {
    let key = Key::new(Secret::new(SECRET)).with_id("webhooks_sharedkey_1");
    let sent = Sent::new("POST", "https://hooks.example/sms");
    let outgoing = Outgoing::new(b"a=1", at()).sent(sent);
    let written = sign_with(&vendors::TWILIO, SendingKey::Shared(&key), &outgoing).unwrap();
    assert_eq!(
        written.headers()[1],
        (
            "x-twilio-webhooks-signature-settings".to_owned(),
            "key=webhooks_sharedkey_1,algorithm=HMAC_SHA256".to_owned()
        )
    );
    let keys: Keys = [key].into_iter().collect();
    assert!(
        verify_sent(
            &vendors::TWILIO,
            sent,
            &received(&written),
            b"a=1",
            &keys,
            at()
        )
        .is_ok()
    );
}

#[test]
fn a_shared_key_s_id_is_signed_where_the_scheme_covers_it() {
    let covering = Scheme {
        content: &[Part::KeyId, Part::Text("."), Part::Body],
        ..vendors::GITHUB
    };
    let key = Key::new(Secret::new(SECRET));
    let named = key.clone().with_id("k1");
    let outgoing = Outgoing::new(b"a=1", at());
    let written = sign_with(&covering, SendingKey::Shared(&named), &outgoing).unwrap();
    let alike = signed(&vendors::GITHUB, &Outgoing::new(b"k1.a=1", at())).unwrap();
    assert_eq!(written.headers(), alike.headers());
    assert_eq!(
        sign_with(&covering, SendingKey::Shared(&key), &outgoing),
        Err(Unsigned::NoKeyId)
    );
}

#[test]
fn a_time_before_1970_is_written_by_no_scheme() {
    let before = Timestamp::from_second(-1).unwrap();
    assert_eq!(
        signed(&vendors::STRIPE, &Outgoing::new(b"", before)),
        Err(Unsigned::Time)
    );
    assert_eq!(
        signed(&vendors::HUBSPOT, &Outgoing::new(b"", before)),
        Err(Unsigned::Time)
    );
    assert!(signed(&vendors::GITHUB, &Outgoing::new(b"", before)).is_ok());
    // However little of a second or of a millisecond a time is short of 1970.
    for short in [-500_000_000, -1] {
        let before = Timestamp::new(0, short).unwrap();
        for scheme in [&vendors::STRIPE, &vendors::HUBSPOT] {
            assert_eq!(
                signed(scheme, &Outgoing::new(b"", before)),
                Err(Unsigned::Time)
            );
        }
    }
    let written = signed(
        &vendors::HUBSPOT,
        &Outgoing::new(b"", at()).sent(Sent::new("POST", "https://a.example/")),
    )
    .unwrap();
    assert_eq!(written.headers()[1].1, "1800000000000");
    // 1970 itself is written, as a count of nothing.
    let written = signed(&vendors::STRIPE, &Outgoing::new(b"", Timestamp::UNIX_EPOCH)).unwrap();
    assert!(written.headers()[0].1.starts_with("t=0,"), "{written:?}");
}

#[test]
fn each_refusal_has_a_kind_and_a_sentence() {
    let all = [
        Unsigned::Presented,
        Unsigned::WrongKey,
        Unsigned::UnusableKey,
        Unsigned::Unaddressed,
        Unsigned::NoId,
        Unsigned::NoKeyId,
        Unsigned::Time,
        Unsigned::Encoding,
        Unsigned::Label,
        Unsigned::Unwritable,
    ];
    let mut kinds: Vec<&str> = all.iter().map(|unsigned| unsigned.kind()).collect();
    for unsigned in all {
        assert_ne!(unsigned.to_string(), "");
    }
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), all.len());
}

/// A signer that refuses every key, as one does that does not sign
/// with Ed25519 at all.
struct Refusing;

impl Signer for Refusing {
    fn sign(
        &self,
        algorithm: lunarlight_crypto::Algorithm,
        _key: SigningKey<'_>,
        _message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }

    fn public(
        &self,
        _key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(Err(CryptoError::Refused { name: None }))
    }
}

#[test]
fn a_key_the_signer_refuses_signs_nothing_and_a_shared_key_never_asks_it() {
    let private = PrivateKey::from_ed25519(&Secret::new(vec![7; 32])).unwrap();
    let outgoing = Outgoing::new(b"{}", at());
    let refused = sign(
        &Refusing,
        &vendors::DISCORD,
        SendingKey::Private(&private, None),
        &outgoing,
    );
    assert_eq!(answered(refused).unwrap(), Err(Unsigned::UnusableKey));
    assert!(answered(Refusing.public(&private)).unwrap().is_err());
    let key = Key::new(Secret::new(SECRET));
    let shared = sign(
        &Refusing,
        &vendors::GITHUB,
        SendingKey::Shared(&key),
        &outgoing,
    );
    assert!(answered(shared).unwrap().is_ok());
}

#[test]
fn the_shared_signer_signs_a_shared_key_as_any_signer_does_and_nothing_else() {
    let outgoing = Outgoing::new(b"{}", at()).id("msg_1");
    let key = Key::new(Secret::new(SECRET));
    let shared = sign(
        &SharedOnly,
        &vendors::GITHUB,
        SendingKey::Shared(&key),
        &outgoing,
    );
    let through = sign_with(&vendors::GITHUB, SendingKey::Shared(&key), &outgoing);
    assert_eq!(answered(shared).unwrap(), through);
    let private = PrivateKey::from_ed25519(&Secret::new(vec![7; 32])).unwrap();
    let refused = sign(
        &SharedOnly,
        &vendors::DISCORD,
        SendingKey::Private(&private, None),
        &outgoing,
    );
    assert_eq!(answered(refused).unwrap(), Err(Unsigned::UnusableKey));
    let algorithm = lunarlight_crypto::Algorithm::Ed25519;
    let asked = SharedOnly.sign(algorithm, SigningKey::Private(&private), b"");
    assert_eq!(
        answered(asked).unwrap(),
        Err(CryptoError::Unsupported { algorithm })
    );
    assert!(answered(SharedOnly.public(&private)).unwrap().is_err());
}
