use std::future::ready as now;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_secret::Secret;

use super::*;
use crate::testing::{self, ready};
use crate::x509::Reading;

/// A signer for which a key's public half is the one it is handed, and a
/// signature of a message is the SHA-512 of it, drawn out to the length an
/// algorithm's signature has, so a test reads what was signed out of it.
struct Fake {
    public: PublicKey,
    /// The bytes of the signature, where they are not as long as the
    /// algorithm's.
    length: Option<usize>,
    signed: AtomicBool,
}

impl Fake {
    fn of(public: PublicKey) -> Self {
        Self {
            public,
            length: None,
            signed: AtomicBool::new(false),
        }
    }
}

/// The SHA-512 of `message`, then of that, and so on, to `length` bytes.
fn drawn_out(message: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut link = Hash::Sha512.digest(message);
    while out.len() < length {
        out.extend_from_slice(&link);
        link = Hash::Sha512.digest(&link);
    }
    out.truncate(length);
    out
}

impl Signer for Fake {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        self.signed.store(true, Ordering::SeqCst);
        let length = self.length.unwrap_or(match key.kind() {
            KeyKind::Ec(curve) => curve.signature_length(),
            KeyKind::Rsa => 256,
            _ => 64,
        });
        now(key.fitting(algorithm).map(|_| drawn_out(message, length)))
    }

    fn public(
        &self,
        _: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        now(Ok(self.public.clone()))
    }
}

fn private(pkcs8: &str) -> PrivateKey {
    PrivateKey::from_pkcs8(Secret::named("made", testing::base64(pkcs8))).unwrap()
}

fn ed25519() -> (PrivateKey, Fake) {
    (
        private(testing::ED_PKCS8),
        Fake::of(PublicKey::from_pem(testing::ED_SPKI).unwrap()),
    )
}

fn p256() -> (PrivateKey, Fake) {
    (
        private(testing::EC_PKCS8),
        Fake::of(PublicKey::from_pem(testing::EC_SPKI).unwrap()),
    )
}

fn rsa() -> (PrivateKey, Fake) {
    (
        private(testing::RSA_PKCS8),
        Fake::of(PublicKey::from_pem(testing::RSA_SPKI).unwrap()),
    )
}

fn dns(name: &str) -> Named {
    Named::dns(name).unwrap()
}

fn made(asked: &SelfSigned, (key, signer): &(PrivateKey, Fake)) -> Result<Certificate, MadeError> {
    ready(asked.sign(signer, key))
}

/// A general name as RFC 5280 writes it, built here byte by byte.
fn general(tag: u8, value: &[u8]) -> Vec<u8> {
    [&[tag, u8::try_from(value.len()).unwrap()][..], value].concat()
}

#[test]
fn a_certificate_made_is_read_back_as_it_was_asked_for() {
    let pair = ed25519();
    let names = [
        dns("example.org"),
        dns("*.example.org"),
        Named::from(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1))),
        Named::Address(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1))),
    ];
    let asked = SelfSigned::new(names)
        .unwrap()
        .holding(1_800_000_000, 1_900_000_000)
        .unwrap();
    let certificate = made(&asked, &pair).unwrap();

    assert_eq!(certificate.version(), 3);
    assert_eq!(certificate.issuer(), certificate.subject());
    assert_eq!(certificate.subject().text("2.5.4.3"), Some("example.org"));
    assert_eq!(certificate.not_before(), 1_800_000_000);
    assert_eq!(certificate.not_after(), 1_900_000_000);
    assert_eq!(certificate.key(), &pair.1.public);
    assert_eq!(
        certificate.signed_with(&pair.1.public),
        Some(Algorithm::Ed25519)
    );
    // What the signer signed is the signed part, and what it answered is
    // the signature.
    assert_eq!(
        certificate.sealed.signature,
        Hash::Sha512.digest(&certificate.sealed.bytes)
    );
    assert!(certificate.understood());
    assert!(!certificate.may_sign_certificates());
    assert!(!certificate.negative_serial());
    let serial = certificate.serial();
    assert_eq!(serial.len(), 20);
    assert_eq!(serial[0] & 0xc0, 0x40);

    let written: Vec<(&str, bool)> = certificate
        .extensions()
        .iter()
        .map(|extension| (extension.oid(), extension.critical()))
        .collect();
    assert_eq!(
        written,
        [
            ("2.5.29.19", true),
            ("2.5.29.15", true),
            ("2.5.29.37", false),
            ("2.5.29.17", false),
            ("2.5.29.14", false),
        ]
    );
    let constraints = certificate.basic_constraints().unwrap();
    assert!(!constraints.authority());
    assert_eq!(constraints.longest_path(), None);
    assert_eq!(
        certificate.purposes(),
        Some(["1.3.6.1.5.5.7.3.1".to_owned()].as_slice())
    );
    assert_eq!(
        certificate.extension("2.5.29.15").unwrap().value(),
        [0x03, 0x02, 0x07, 0x80]
    );
    let alternatives = [
        general(0x82, b"example.org"),
        general(0x82, b"*.example.org"),
        general(0x87, &[192, 0, 2, 1]),
        general(
            0x87,
            &[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        ),
    ]
    .concat();
    assert_eq!(
        certificate.extension("2.5.29.17").unwrap().value(),
        der::write(Tag::SEQUENCE, &[&alternatives])
    );
    let key_bits = subject_key(&pair.1.public.to_spki()).unwrap().to_vec();
    assert_eq!(
        certificate.extension("2.5.29.14").unwrap().value(),
        der::write(Tag::OCTET_STRING, &[&Hash::Sha256.digest(&key_bits)[..20]])
    );
    // A strict reading takes it as a lenient one does.
    assert_eq!(
        Certificate::read_as(certificate.der(), Reading::Strict).as_ref(),
        Ok(&certificate)
    );
}

#[test]
fn the_same_asking_makes_the_same_certificate_and_any_change_another_serial() {
    let pair = ed25519();
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    let first = made(&asked, &pair).unwrap();
    assert_eq!(made(&asked, &pair).unwrap(), first);
    for other in [
        asked.clone().holding(1, LAST_SECOND).unwrap(),
        asked.clone().with_common_name("another").unwrap(),
        asked.clone().for_purposes(&[Purpose::Client]),
        SelfSigned::new([dns("example.net")]).unwrap(),
    ] {
        assert_ne!(made(&other, &pair).unwrap().serial(), first.serial());
    }
}

#[test]
fn the_defaults_hold_from_the_epoch_to_the_last_date_for_a_server() {
    let certificate = made(&SelfSigned::new([dns("localhost")]).unwrap(), &ed25519()).unwrap();
    assert_eq!(certificate.not_before(), 0);
    assert_eq!(certificate.not_after(), LAST_SECOND);
    assert_eq!(
        certificate.purposes(),
        Some(["1.3.6.1.5.5.7.3.1".to_owned()].as_slice())
    );
}

#[test]
fn the_dates_are_written_as_rfc_5280_writes_them() {
    let cases: [(i64, Tag, &str); 9] = [
        (FIRST_SECOND, Tag::GENERALIZED_TIME, "00000101000000Z"),
        (-631_152_001, Tag::GENERALIZED_TIME, "19491231235959Z"),
        (-631_152_000, Tag::UTC_TIME, "500101000000Z"),
        (-1, Tag::UTC_TIME, "691231235959Z"),
        (0, Tag::UTC_TIME, "700101000000Z"),
        (951_782_400, Tag::UTC_TIME, "000229000000Z"),
        (2_524_607_999, Tag::UTC_TIME, "491231235959Z"),
        (2_524_608_000, Tag::GENERALIZED_TIME, "20500101000000Z"),
        (LAST_SECOND, Tag::GENERALIZED_TIME, "99991231235959Z"),
    ];
    let pair = ed25519();
    for (second, tag, text) in cases {
        assert_eq!(
            moment(second),
            Some(der::write(tag, &[text.as_bytes()])),
            "{second}"
        );
        let asked = SelfSigned::new([dns("example.org")])
            .unwrap()
            .holding(second, LAST_SECOND)
            .unwrap();
        assert_eq!(made(&asked, &pair).unwrap().not_before(), second);
    }
    assert_eq!(moment(FIRST_SECOND - 1), None);
    assert_eq!(moment(LAST_SECOND + 1), None);
    assert_eq!(moment(i64::MAX), None);
}

#[test]
fn dates_outside_what_is_written_or_out_of_order_are_refused() {
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    for (from, to) in [
        (FIRST_SECOND - 1, 0),
        (0, LAST_SECOND + 1),
        (10, 9),
        (i64::MIN, i64::MAX),
    ] {
        assert_eq!(
            asked.clone().holding(from, to),
            Err(MadeError::Dates),
            "{from}..{to}"
        );
    }
    assert!(asked.clone().holding(5, 5).is_ok());
    assert!(asked.holding(FIRST_SECOND, LAST_SECOND).is_ok());
}

#[test]
fn a_name_in_dns_is_one_a_host_is_named_by() {
    let longest_label = "a".repeat(63);
    let longest = [
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61),
    ]
    .join(".");
    assert_eq!(longest.len(), 253);
    for taken in [
        "localhost",
        "example.org",
        "*.example.org",
        "xn--caf-dma.example",
        "a-b.c-d",
        "1.example",
        "EXAMPLE.org",
        &longest_label,
        &longest,
    ] {
        assert_eq!(
            Named::dns(taken),
            Ok(Named::Dns(taken.to_owned())),
            "{taken}"
        );
    }
    let too_long_label = "a".repeat(64);
    let too_long = format!("{longest}a");
    for refused in [
        "",
        "*",
        "example.org.",
        ".example.org",
        "exa mple.org",
        "-example.org",
        "example-.org",
        "a..b",
        "a.*.b",
        "*.*.example",
        "**.example",
        "café.example",
        "under_score.example",
        "192.0.2.1:443",
        "192.0.2.1",
        "*.10",
        "api.0x7f",
        &too_long_label,
        &too_long,
    ] {
        assert_eq!(Named::dns(refused), Err(MadeError::Name), "{refused}");
    }
}

#[test]
fn a_certificate_made_out_to_nothing_is_refused() {
    assert_eq!(SelfSigned::new([]), Err(MadeError::NoName));
}

#[test]
fn the_common_name_is_the_callers_or_the_first_name_in_dns_that_fits() {
    let pair = ed25519();
    let named = |asked: SelfSigned| {
        made(&asked, &pair)
            .unwrap()
            .subject()
            .text("2.5.4.3")
            .map(str::to_owned)
    };
    let address = Named::from(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let long = format!("{}.example", "a".repeat(60));
    assert_eq!(
        named(SelfSigned::new([address.clone(), dns(&long), dns("example.org")]).unwrap()),
        Some("example.org".to_owned())
    );
    assert_eq!(
        named(
            SelfSigned::new([dns("example.org")])
                .unwrap()
                .with_common_name("Café du Nord")
                .unwrap()
        ),
        Some("Café du Nord".to_owned())
    );
    let sixty_four = "é".repeat(64);
    assert!(
        SelfSigned::new([dns("example.org")])
            .unwrap()
            .with_common_name(&sixty_four)
            .is_ok()
    );
    for refused in ["", "a\u{7}b", "line\nbreak", &"a".repeat(65)] {
        assert_eq!(
            SelfSigned::new([dns("example.org")])
                .unwrap()
                .with_common_name(refused),
            Err(MadeError::CommonName),
            "{refused:?}"
        );
    }
}

#[test]
fn a_certificate_of_no_common_name_has_an_empty_subject_and_its_names_critical() {
    let pair = ed25519();
    let long = format!("{}.example", "a".repeat(60));
    for names in [
        vec![Named::from(IpAddr::V6(Ipv6Addr::LOCALHOST))],
        vec![dns(&long)],
    ] {
        let certificate = made(&SelfSigned::new(names).unwrap(), &pair).unwrap();
        assert!(certificate.subject().is_empty());
        assert_eq!(certificate.subject().der(), [0x30, 0x00]);
        assert!(certificate.extension("2.5.29.17").unwrap().critical());
        assert!(certificate.understood());
    }
}

#[test]
fn the_purposes_are_those_named_in_one_order_and_none_leaves_them_out() {
    let pair = ed25519();
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    let both = made(
        &asked
            .clone()
            .for_purposes(&[Purpose::Client, Purpose::Server]),
        &pair,
    )
    .unwrap();
    assert_eq!(
        both.purposes(),
        Some(
            [
                "1.3.6.1.5.5.7.3.1".to_owned(),
                "1.3.6.1.5.5.7.3.2".to_owned()
            ]
            .as_slice()
        )
    );
    let none = made(&asked.for_purposes(&[]), &pair).unwrap();
    assert_eq!(none.purposes(), None);
    assert_eq!(none.extension("2.5.29.37"), None);
}

#[test]
fn each_kind_of_key_signs_under_its_own_algorithm_by_default() {
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    let pair = p256();
    let certificate = made(&asked, &pair).unwrap();
    assert_eq!(
        certificate.signed_with(&pair.1.public),
        Some(Algorithm::EcdsaP256Sha256)
    );
    // An ECDSA signature is written as X.509 writes it, in DER.
    let fixed = drawn_out(&certificate.sealed.bytes, 64);
    assert_eq!(
        Curve::P256.signature_from_der(&certificate.sealed.signature),
        Some(fixed)
    );

    let pair = rsa();
    let certificate = made(&asked, &pair).unwrap();
    assert_eq!(
        certificate.signed_with(&pair.1.public),
        Some(Algorithm::RsaPkcs1Sha256)
    );
    assert_eq!(
        certificate.sealed.signature,
        drawn_out(&certificate.sealed.bytes, 256)
    );
    // An RSA key enciphers a key too, as TLS 1.2 exchanges one with it.
    assert_eq!(
        certificate.extension("2.5.29.15").unwrap().value(),
        [0x03, 0x02, 0x05, 0xa0]
    );
}

#[test]
fn a_p384_key_signs_under_ecdsa_on_p384_with_sha_384_by_default() {
    let point = [[4].as_slice(), &[1; 96]].concat();
    let key = PrivateKey::from_ec(Curve::P384, &Secret::new(vec![7; 48]), &point).unwrap();
    let pair = (key, Fake::of(PublicKey::ec(Curve::P384, &point).unwrap()));
    let certificate = made(&SelfSigned::new([dns("example.org")]).unwrap(), &pair).unwrap();
    assert_eq!(
        certificate.signed_with(&pair.1.public),
        Some(Algorithm::EcdsaP384Sha384)
    );
    let fixed = drawn_out(&certificate.sealed.bytes, 96);
    assert_eq!(
        Curve::P384.signature_from_der(&certificate.sealed.signature),
        Some(fixed)
    );
}

#[test]
fn another_algorithm_is_taken_where_it_fits_the_key_and_signs_certificates_here() {
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    let pair = p256();
    let certificate = made(
        &asked.clone().signed_under(Algorithm::EcdsaP256Sha384),
        &pair,
    )
    .unwrap();
    assert_eq!(
        certificate.signed_with(&pair.1.public),
        Some(Algorithm::EcdsaP256Sha384)
    );
    let pair = rsa();
    for algorithm in [Algorithm::RsaPkcs1Sha384, Algorithm::RsaPkcs1Sha512] {
        let certificate = made(&asked.clone().signed_under(algorithm), &pair).unwrap();
        assert_eq!(certificate.signed_with(&pair.1.public), Some(algorithm));
    }
    for refused in [
        Algorithm::RsaPssSha256,
        Algorithm::RsaPkcs1Sha1,
        Algorithm::HmacSha256,
        Algorithm::Ed25519,
    ] {
        assert_eq!(
            made(&asked.clone().signed_under(refused), &pair),
            Err(MadeError::Algorithm),
            "{refused:?}"
        );
    }
    assert_eq!(
        made(&asked.signed_under(Algorithm::MlDsa44), &ed25519()),
        Err(MadeError::Algorithm)
    );
}

#[test]
fn a_signer_that_refuses_or_signs_wrongly_makes_nothing() {
    let asked = SelfSigned::new([dns("example.org")]).unwrap();
    let key = private(testing::ED_PKCS8);
    let refused = ready(asked.sign(&testing::Refusing, &key));
    assert_eq!(
        refused,
        Err(MadeError::Signing(CryptoError::Refused {
            name: Some("made".to_owned())
        }))
    );
    assert_eq!(refused.unwrap_err().kind(), "refused");

    let (key, mut signer) = p256();
    signer.length = Some(63);
    assert_eq!(
        ready(asked.sign(&signer, &key)),
        Err(MadeError::Signing(CryptoError::Refused {
            name: Some("made".to_owned())
        }))
    );
}

#[test]
fn a_certificate_larger_than_is_read_is_refused_before_it_is_signed() {
    let label = "a".repeat(63);
    let name = |at: usize| {
        let first = format!("{at:03}{}", "a".repeat(60));
        dns(&format!("{first}.{label}.{label}.{}", "b".repeat(61)))
    };
    let asked = SelfSigned::new((0..70).map(name)).unwrap();
    let pair = ed25519();
    assert_eq!(
        made(&asked, &pair),
        Err(MadeError::Unread(X509Error::TooLarge))
    );
    assert!(!pair.1.signed.load(Ordering::SeqCst));
}

#[test]
fn a_signed_part_that_alone_fills_what_is_read_is_refused_before_it_is_signed() {
    let pair = ed25519();
    let algorithm = identifier(Algorithm::Ed25519).unwrap();
    let label = "a".repeat(63);
    let full = move |at: usize| {
        dns(&format!(
            "{at:03}{}.{label}.{label}.{}",
            "a".repeat(60),
            "b".repeat(61)
        ))
    };
    // A last name of `length` bytes, in labels of 63 at most, after a
    // first that is the common name whatever the last is.
    let last = |length: usize| {
        let name: String = (1..=length)
            .map(|at| if at % 64 == 0 { '.' } else { 'c' })
            .collect();
        Named::dns(&name).ok()
    };
    let asked = (0..70)
        .flat_map(|fulls| (1..=253).map(move |length| (fulls, length)))
        .filter_map(|(fulls, length)| {
            let named = [dns("cn.example")]
                .into_iter()
                .chain((0..fulls).map(&full))
                .chain(last(length));
            SelfSigned::new(named.collect::<Vec<_>>()).ok()
        })
        .find(|asked| {
            asked
                .to_be_signed(&algorithm, &pair.1.public, None)
                .map(|tbs| tbs.len())
                == Ok(MOST_CERTIFICATE_BYTES)
        })
        .unwrap();
    assert_eq!(
        made(&asked, &pair),
        Err(MadeError::Unread(X509Error::TooLarge))
    );
    assert!(!pair.1.signed.load(Ordering::SeqCst));
}

#[test]
fn every_refusal_is_named_and_says_why() {
    let refusals = [
        (MadeError::NoName, "no_name"),
        (MadeError::Name, "name"),
        (MadeError::Network, "network"),
        (MadeError::CommonName, "common_name"),
        (MadeError::Dates, "dates"),
        (MadeError::Algorithm, "algorithm"),
        (MadeError::NotAnAuthority, "not_an_authority"),
        (MadeError::UnreadableConstraints, "unreadable_constraints"),
        (MadeError::Unpaired, "unpaired"),
        (MadeError::OutsideConstraints, "outside_constraints"),
        (MadeError::Unread(X509Error::TooLarge), "too_large"),
        (
            MadeError::Signing(CryptoError::Refused { name: None }),
            "refused",
        ),
    ];
    for (refusal, kind) in refusals {
        assert_eq!(refusal.kind(), kind);
        assert_ne!(refusal.to_string(), "");
        let id = match refusal {
            MadeError::Unread(_) => "crypto.made.unread".to_owned(),
            MadeError::Signing(_) => "crypto.made.signing".to_owned(),
            _ => format!("crypto.made.{kind}"),
        };
        assert_eq!(lunarlight_said::Says::said(&refusal).id(), id);
        let caused = std::error::Error::source(&refusal).is_some();
        assert_eq!(
            caused,
            matches!(refusal, MadeError::Unread(_) | MadeError::Signing(_))
        );
    }
}
