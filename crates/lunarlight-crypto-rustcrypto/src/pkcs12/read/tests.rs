// The keys are of the families the default features turn on.
#![cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]

use lunarlight_testkit::FakeRandom;
use serde_json::Value;

use super::super::{Bundling, NULL, content_info, mac, oid, safe_contents, shrouded};
use super::*;
use crate::testing::{base64, private};

/// Bundles OpenSSL reads, each of one key and its certificate.
const BUNDLES: &str = include_str!("../../../fixtures/pkcs12.json");

static EVERY: [OldAlgorithm; 3] = [
    OldAlgorithm::Sha1,
    OldAlgorithm::TripleDes,
    OldAlgorithm::Rc2,
];

fn fixture() -> Value {
    serde_json::from_str(BUNDLES).unwrap()
}

fn text<'a>(value: &'a Value, member: &str) -> &'a str {
    value[member].as_str().unwrap()
}

/// The PKCS#8 of the fixture's key.
fn pkcs8() -> Vec<u8> {
    base64(text(&fixture(), "key"))
}

/// The certificate of the fixture's key, and another.
fn certificates() -> [Certificate; 2] {
    ["certificate", "other"]
        .map(|member| Certificate::read(&base64(text(&fixture(), member))).unwrap())
}

fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

/// What reading `bundle` under the password `p` answers, with `change` made
/// to how it is read.
fn read_with(
    bundle: Vec<u8>,
    change: impl Fn(Unbundling<'_>) -> Unbundling<'_>,
) -> Result<Unbundled, UnbundleError> {
    let password = Secret::new("p".to_owned());
    let bundle = Secret::named("BUNDLE", bundle);
    crypto().unbundled(&bundle, &change(Unbundling::new(&password)))
}

/// What reading `bundle` under the password `p` answers.
fn read(bundle: Vec<u8>) -> Result<Unbundled, UnbundleError> {
    read_with(bundle, |reading| reading)
}

/// The refusal of `bundle` read under the password `p`.
fn refused(bundle: Vec<u8>) -> UnbundleError {
    read(bundle).unwrap_err()
}

fn wrapped(parts: &[&[u8]]) -> Vec<u8> {
    der::write(Tag::SEQUENCE, parts)
}

fn octets(held: &[u8]) -> Vec<u8> {
    der::write(Tag::OCTET_STRING, &[held])
}

/// The `MacData` of `safe` under the password `p`, its salt `salt`, taken
/// with `iterations` and saying `counted` of them.
fn mac_data(safe: &[u8], iterations: u32, counted: &[u8]) -> Vec<u8> {
    let tag = octets(&mac("p", b"salt", iterations, safe));
    let algorithm = wrapped(&[&oid(SHA256), NULL]);
    wrapped(&[&wrapped(&[&algorithm, &tag]), &octets(b"salt"), counted])
}

/// The bundle around the `AuthenticatedSafe` `safe`, its MAC of one
/// iteration.
fn around(safe: &[u8]) -> Vec<u8> {
    let content = content_info(DATA, &octets(safe));
    wrapped(&[&der::integer(&[3]), &content, &mac_data(safe, 1, &[])])
}

/// The bundle of one part that is not encrypted, of the bags `bags`.
fn of_bags(bags: &[Vec<u8>]) -> Vec<u8> {
    let bags: Vec<&[u8]> = bags.iter().map(Vec::as_slice).collect();
    let part = content_info(DATA, &octets(&wrapped(&bags)));
    around(&wrapped(&[&part]))
}

/// A bag of the type `named` around `value`.
fn bag(named: &[u8], value: &[u8]) -> Vec<u8> {
    let contents = safe_contents(named, value, &[]);
    der::whole(&contents, Tag::SEQUENCE).unwrap().to_vec()
}

fn certificate_bag(der: &[u8]) -> Vec<u8> {
    let held = der::write(Tag::explicit(0), &[&octets(der)]);
    bag(CERT_BAG, &wrapped(&[&oid(X509_CERTIFICATE), &held]))
}

/// The bundle of one shrouded key bag, its value `algorithm` and `sealed`.
fn of_shrouded(algorithm: &[u8], sealed: &[u8]) -> Vec<u8> {
    let value = wrapped(&[algorithm, &octets(sealed)]);
    of_bags(&[bag(SHROUDED_KEY_BAG, &value)])
}

/// The bundle of a key shrouded under PBES2, its derivation's function
/// `function` and parameters `derivation`, and its cipher `scheme` with the
/// parameters `iv`.
fn of_pbes2(function: &[u8], derivation: &[u8], scheme: &[u8], iv: &[u8]) -> Vec<u8> {
    let parameters = wrapped(&[
        &wrapped(&[&oid(function), derivation]),
        &wrapped(&[&oid(scheme), iv]),
    ]);
    of_shrouded(&wrapped(&[&oid(PBES2), &parameters]), &[0; 16])
}

#[test]
fn a_bundle_is_read_by_its_password_under_what_is_allowed_alone() {
    let fixture = fixture();
    for bundle in fixture["bundles"].as_array().unwrap() {
        let name = text(bundle, "name");
        let allowed: Vec<OldAlgorithm> = bundle["allowed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|named| {
                let found = EVERY.iter().find(|old| *named == old.name());
                *found.unwrap()
            })
            .collect();
        let der = base64(text(bundle, "bundle"));
        let taken = read_with(der.clone(), |reading| {
            reading.allowing(if allowed.is_empty() { &[] } else { &EVERY })
        })
        .unwrap();
        let key = taken.key().unwrap();
        assert_eq!(*key.pkcs8_der().expose(), pkcs8(), "{name}");
        assert_eq!(key.name(), Some("BUNDLE"), "{name}");
        assert_eq!(taken.certificates(), &certificates()[..1], "{name}");
        // Every one it takes is asked for by its own name.
        for old in &allowed {
            let others: Vec<OldAlgorithm> = allowed
                .iter()
                .copied()
                .filter(|other| other != old)
                .collect();
            let password = Secret::new("p".to_owned());
            let reading = Unbundling::new(&password).allowing(&others);
            assert_eq!(
                crypto()
                    .unbundled(&Secret::new(der.clone()), &reading)
                    .unwrap_err(),
                UnbundleError::OldAlgorithm(*old),
                "{name}"
            );
        }
        let mut altered = der;
        let middle = altered.len() / 2;
        altered[middle] ^= 1;
        assert!(read_with(altered, |reading| reading.allowing(&EVERY)).is_err());
    }
}

#[test]
fn a_bundle_written_here_is_read_as_what_it_was_written_of() {
    let key = private("server", text(&fixture(), "key"));
    let [certificate, _] = certificates();
    let password = Secret::new("Caf\u{e9} \u{1f600}".to_owned());
    let crypto = crypto();
    let bundle = crypto
        .bundled(&certificate, &key, &Bundling::new(&password).named("db"))
        .unwrap();
    let taken = crypto
        .unbundled(&bundle, &Unbundling::new(&password))
        .unwrap();
    assert_eq!(taken.key().unwrap().name(), Some("server"));
    let shown = format!("{taken:?}");
    assert!(shown.contains("REDACTED"), "{shown}");
    let (read, chain) = taken.into_parts();
    assert_eq!(read.unwrap().pkcs8_der().expose(), key.pkcs8_der().expose());
    assert_eq!(chain, [certificate]);

    // Its three derivations take 10,000 iterations each, and one fewer in
    // all than that is not enough.
    let reading = Unbundling::new(&password);
    assert!(crypto.unbundled(&bundle, &reading.within(30_000)).is_ok());
    assert_eq!(
        crypto
            .unbundled(&bundle, &reading.within(29_999))
            .unwrap_err(),
        UnbundleError::Iterations
    );
    for wrong in ["", "Cafe \u{1f600}"] {
        let wrong = Secret::new(wrong.to_owned());
        assert_eq!(
            crypto
                .unbundled(&bundle, &Unbundling::new(&wrong))
                .unwrap_err(),
            UnbundleError::WrongPassword
        );
    }
    let shown = format!("{reading:?}");
    assert!(!shown.contains("Caf"), "{shown}");
}

#[test]
fn the_key_s_own_certificate_is_first_and_must_be_there() {
    let [own, other] = certificates();
    let (key, own_bag, other_bag) = (
        bag(KEY_BAG, &pkcs8()),
        certificate_bag(own.der()),
        certificate_bag(other.der()),
    );
    let bags = [
        other_bag.clone(),
        own_bag.clone(),
        other_bag.clone(),
        key.clone(),
    ];
    let taken = read(of_bags(&bags)).unwrap();
    assert_eq!(taken.certificates(), [own, other.clone(), other.clone()]);

    let alone = read(of_bags(std::slice::from_ref(&key))).unwrap();
    assert!(alone.key().is_some());
    assert_eq!(alone.certificates(), Vec::<Certificate>::new());
    let keyless = read(of_bags(std::slice::from_ref(&other_bag))).unwrap();
    assert!(keyless.key().is_none());
    assert_eq!(keyless.certificates(), [other]);

    assert_eq!(
        refused(of_bags(&[key.clone(), other_bag])),
        UnbundleError::Unpaired
    );
    assert_eq!(
        refused(of_bags(&[key.clone(), key])),
        UnbundleError::SeveralKeys
    );
}

#[test]
fn a_key_no_public_half_is_worked_out_of_is_refused_as_the_ports_refuse_it() {
    // An RSA key of eight bits, which reads and signs nothing.
    let pkcs1 = [
        0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01, 0x05,
        0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02, 0x01, 0x13,
    ];
    let toy = PrivateKey::from_pkcs1(&Secret::new(pkcs1.to_vec())).unwrap();
    let [own, _] = certificates();
    let bags = [
        bag(KEY_BAG, toy.pkcs8_der().expose()),
        certificate_bag(own.der()),
    ];
    let refusal = refused(of_bags(&bags));
    let name = Some("BUNDLE".to_owned());
    assert_eq!(
        refusal,
        UnbundleError::Crypto(CryptoError::Refused { name })
    );
    assert_eq!(refusal.kind(), "refused");
    // With no certificate to pair it with, its public half is not asked.
    assert!(read(of_bags(&bags[..1])).is_ok());
}

#[test]
fn a_bundle_is_read_within_its_bounds() {
    // Past the bytes, it is refused before a byte is read.
    let long = vec![0; MOST_PKCS12_BYTES];
    assert_eq!(refused(long.clone()), UnbundleError::Malformed);
    assert_eq!(refused([long, vec![0]].concat()), UnbundleError::TooLarge);

    let [own, _] = certificates();
    let own = certificate_bag(own.der());
    let most = read(of_bags(&vec![own.clone(); MOST_PKCS12_BAGS])).unwrap();
    assert_eq!(most.certificates().len(), MOST_PKCS12_BAGS);
    assert_eq!(
        refused(of_bags(&vec![own.clone(); MOST_PKCS12_BAGS + 1])),
        UnbundleError::TooLarge
    );

    let nested = |deep: usize| {
        (1..deep).fold(own.clone(), |inside, _| {
            bag(SAFE_CONTENTS_BAG, &wrapped(&[&inside]))
        })
    };
    let deepest = read(of_bags(&[nested(MOST_PKCS12_DEPTH)])).unwrap();
    assert_eq!(deepest.certificates().len(), 1);
    assert_eq!(
        refused(of_bags(&[nested(MOST_PKCS12_DEPTH + 1)])),
        UnbundleError::TooLarge
    );
}

#[test]
fn the_iterations_are_from_one_to_those_that_are_left() {
    let safe = wrapped(&[]);
    let content = content_info(DATA, &octets(&safe));
    let counted = |iterations: u32, written: &[u8]| {
        let mac = mac_data(&safe, iterations, written);
        wrapped(&[&der::integer(&[3]), &content, &mac])
    };
    let within =
        |bundle: Vec<u8>, most: u32| read_with(bundle, |reading| reading.within(most)).map(drop);
    // Left out, there is one; written, there are as many as it says.
    assert_eq!(within(counted(1, &[]), 1), Ok(()));
    assert_eq!(within(counted(1, &[]), 0), Err(UnbundleError::Iterations));
    assert_eq!(within(counted(1, &der::integer(&[1])), 1), Ok(()));
    assert_eq!(within(counted(300, &der::integer(&[1, 44])), 300), Ok(()));
    assert_eq!(
        within(counted(300, &der::integer(&[1, 44])), 299),
        Err(UnbundleError::Iterations)
    );
    assert_eq!(
        within(counted(2, &der::integer(&[3])), 9),
        Err(UnbundleError::WrongPassword)
    );
    for written in [&[0][..], &[1, 0, 0, 0, 1], &[0xff; 20]] {
        assert_eq!(
            within(counted(1, &der::integer(written)), u32::MAX),
            Err(UnbundleError::Iterations),
            "{written:x?}"
        );
    }
    let past = MOST_PKCS12_READ_ITERATIONS + 1;
    assert_eq!(
        refused(counted(1, &der::integer(&past.to_be_bytes()))),
        UnbundleError::Iterations
    );
    let negative = der::write(Tag::INTEGER, &[&[0xff]]);
    assert_eq!(refused(counted(1, &negative)), UnbundleError::Malformed);
}

#[test]
fn a_bundle_laid_out_otherwise_is_refused() {
    let safe = wrapped(&[]);
    let (three, content) = (der::integer(&[3]), content_info(DATA, &octets(&safe)));
    let mac = mac_data(&safe, 1, &[]);
    assert!(read(wrapped(&[&three, &content, &mac])).is_ok());
    let hashed = |algorithm: &[u8], tag: &[u8], more: &[u8]| {
        let info = wrapped(&[algorithm, tag, more]);
        wrapped(&[&three, &content, &wrapped(&[&info, &octets(b"salt")])])
    };
    let tag = octets(&super::super::mac("p", b"salt", 1, &safe));
    let sha256 = wrapped(&[&oid(SHA256)]);
    assert!(read(hashed(&sha256, &tag, &[])).is_ok());
    for malformed in [
        Vec::new(),
        [wrapped(&[&three, &content, &mac]), vec![0]].concat(),
        wrapped(&[&der::integer(&[4]), &content, &mac]),
        wrapped(&[&three, &content, &mac, NULL]),
        wrapped(&[&three, &wrapped(&[&oid(DATA)]), &mac]),
        wrapped(&[&three, &content_info(DATA, NULL), &mac]),
        wrapped(&[
            &three,
            &content,
            &wrapped(&[&wrapped(&[&sha256, &tag]), &octets(b"salt"), NULL]),
        ]),
        hashed(&sha256, &tag, NULL),
        hashed(&sha256, NULL, &[]),
        hashed(&wrapped(&[&oid(SHA256), &octets(b"")]), &tag, &[]),
    ] {
        assert_eq!(
            refused(malformed.clone()),
            UnbundleError::Malformed,
            "{malformed:x?}"
        );
    }
    assert_eq!(
        refused(wrapped(&[&three, &content])),
        UnbundleError::Unauthenticated
    );
    // Signed with a key, whether or not a MAC is there too.
    let signed = content_info(&[0x2a, 0x03], &octets(&safe));
    assert_eq!(
        refused(wrapped(&[&three, &signed])),
        UnbundleError::Unsupported
    );
    // A MAC over another hash, and one cut a byte short.
    let md5 = wrapped(&[&oid(&[0x2a, 0x03]), NULL]);
    assert_eq!(refused(hashed(&md5, &tag, &[])), UnbundleError::Unsupported);
    let short = octets(&super::super::mac("p", b"salt", 1, &safe)[..31]);
    assert_eq!(
        refused(hashed(&sha256, &short, &[])),
        UnbundleError::WrongPassword
    );
}

#[test]
fn what_is_no_key_and_no_certificate_refuses_the_bundle() {
    let held = der::write(Tag::explicit(0), &[&octets(b"")]);
    let crl = &[
        0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x0a, 0x01, 0x04,
    ];
    let sdsi = wrapped(&[&oid(&[0x2a, 0x03]), &held]);
    for unsupported in [bag(crl, NULL), bag(CERT_BAG, &sdsi)] {
        assert_eq!(refused(of_bags(&[unsupported])), UnbundleError::Unsupported);
    }
    let enveloped = content_info(&[0x2a, 0x03], &wrapped(&[]));
    assert_eq!(
        refused(around(&wrapped(&[&enveloped]))),
        UnbundleError::Unsupported
    );

    let key = refused(of_bags(&[bag(KEY_BAG, &wrapped(&[]))]));
    assert!(matches!(&key, UnbundleError::UnreadableKey(error) if error.name() == Some("BUNDLE")));
    assert!(matches!(
        refused(of_bags(&[certificate_bag(&[])])),
        UnbundleError::UnreadableCertificate(X509Error::Malformed)
    ));
    let typed = oid(X509_CERTIFICATE);
    let after = wrapped(&[&typed, &held, NULL]);
    let bare = der::write(Tag::explicit(0), &[NULL]);
    for malformed in [
        wrapped(&[]),
        wrapped(&[&oid(KEY_BAG), &held, NULL]),
        bag(CERT_BAG, &after),
        bag(CERT_BAG, &wrapped(&[&typed, &bare])),
        bag(SAFE_CONTENTS_BAG, NULL),
        bag(
            SHROUDED_KEY_BAG,
            &wrapped(&[&wrapped(&[&typed]), &octets(b""), NULL]),
        ),
    ] {
        assert_eq!(
            refused(of_bags(std::slice::from_ref(&malformed))),
            UnbundleError::Malformed,
            "{malformed:x?}"
        );
    }
    // A set of attributes after a bag's value is read past.
    let named = [bag(KEY_BAG, &pkcs8()), der::write(Tag::SET, &[])];
    let inner = der::whole(&named[0], Tag::SEQUENCE).unwrap();
    assert!(read(of_bags(&[wrapped(&[inner, &named[1]])])).is_ok());
}

#[test]
fn an_encrypted_part_is_read_as_the_bags_it_holds_or_refused() {
    let [own, _] = certificates();
    let bags = wrapped(&[&certificate_bag(own.der())]);
    let (algorithm, sealed) = shrouded(b"p", b"salt", [7; 16], 1, &bags);
    let field = der::write(Tag::implicit(0), &[&sealed]);
    let part = |version: u8, typed: &[u8], field: &[u8], more: &[u8], last: &[u8]| {
        let information = wrapped(&[&oid(typed), &algorithm, field, more]);
        let data = wrapped(&[&der::integer(&[version]), &information, last]);
        around(&wrapped(&[&content_info(ENCRYPTED_DATA, &data)]))
    };
    let taken = read(part(0, DATA, &field, &[], &[])).unwrap();
    assert_eq!(taken.certificates(), [own]);
    for malformed in [
        part(2, DATA, &field, &[], &[]),
        part(0, DATA, &octets(&sealed), &[], &[]),
        part(0, DATA, &field, NULL, &[]),
        part(0, DATA, &field, &[], NULL),
    ] {
        assert_eq!(refused(malformed), UnbundleError::Malformed);
    }
    assert_eq!(
        refused(part(0, &[0x2a, 0x03], &field, &[], &[])),
        UnbundleError::Unsupported
    );
    let cut = der::write(Tag::implicit(0), &[&sealed[1..]]);
    assert_eq!(
        refused(part(0, DATA, &cut, &[], &[])),
        UnbundleError::Undeciphered
    );
}

#[test]
fn the_parameters_of_pbes2_are_those_it_is_read_with() {
    let hash = |named: &[u8]| wrapped(&[&oid(named), NULL]);
    let salted = |rest: &[&[u8]]| {
        let salt = octets(b"salt");
        let one = der::integer(&[1]);
        let parts: Vec<&[u8]> = [salt.as_slice(), &one]
            .into_iter()
            .chain(rest.iter().copied())
            .collect();
        wrapped(&parts)
    };
    let iv = octets(&[0; 16]);
    let sha256 = hash(HMAC_WITH_SHA256);
    let usual = salted(&[&sha256]);
    // As they are written here, they are read, and what they encrypt is
    // sixteen zeros, which are no key's.
    assert_eq!(
        refused(of_pbes2(PBKDF2, &usual, AES256_CBC, &iv)),
        UnbundleError::Undeciphered
    );
    let stated = |length: u8| salted(&[&der::integer(&[length]), &sha256]);
    for (length, scheme) in [(16, AES128_CBC), (24, AES192_CBC), (32, AES256_CBC)] {
        assert_eq!(
            refused(of_pbes2(PBKDF2, &stated(length), scheme, &iv)),
            UnbundleError::Undeciphered
        );
        assert_eq!(
            refused(of_pbes2(PBKDF2, &stated(length + 1), scheme, &iv)),
            UnbundleError::Malformed
        );
    }
    for malformed in [
        of_pbes2(PBKDF2, NULL, AES256_CBC, &iv),
        of_pbes2(PBKDF2, &usual, AES256_CBC, NULL),
        of_pbes2(PBKDF2, &usual, AES256_CBC, &[]),
        of_pbes2(PBKDF2, &salted(&[&sha256, NULL]), AES256_CBC, &iv),
        of_pbes2(
            PBKDF2,
            &salted(&[&wrapped(&[&oid(HMAC_WITH_SHA256), &octets(b"")])]),
            AES256_CBC,
            &iv,
        ),
        of_shrouded(&wrapped(&[&oid(PBES2)]), &[0; 16]),
    ] {
        assert_eq!(refused(malformed), UnbundleError::Malformed);
    }
    let other = [0x2a, 0x03];
    for unsupported in [
        of_pbes2(&other, &usual, AES256_CBC, &iv),
        of_pbes2(PBKDF2, &usual, &other, &iv),
        of_pbes2(PBKDF2, &salted(&[&hash(&other)]), AES256_CBC, &iv),
        of_shrouded(&wrapped(&[&oid(&other), NULL]), &[0; 16]),
    ] {
        assert_eq!(refused(unsupported), UnbundleError::Unsupported);
    }
    // SHA-1 is asked before triple DES, and is what is meant where no hash
    // is named.
    let old = of_pbes2(
        PBKDF2,
        &salted(&[&hash(HMAC_WITH_SHA1)]),
        TRIPLE_DES_CBC,
        &iv,
    );
    let unnamed = of_pbes2(PBKDF2, &salted(&[]), TRIPLE_DES_CBC, &iv);
    for bundle in [old, unnamed] {
        let allowing = |allowed: &'static [OldAlgorithm]| {
            read_with(bundle.clone(), |reading| reading.allowing(allowed)).unwrap_err()
        };
        assert_eq!(
            allowing(&[]),
            UnbundleError::OldAlgorithm(OldAlgorithm::Sha1)
        );
        assert_eq!(
            allowing(&[OldAlgorithm::Sha1]),
            UnbundleError::OldAlgorithm(OldAlgorithm::TripleDes)
        );
        // The IV is as long as AES's block, and not as triple DES's.
        assert_eq!(allowing(&EVERY), UnbundleError::Undeciphered);
    }
}

#[test]
fn the_parameters_of_an_old_scheme_are_a_salt_and_a_count() {
    let (salt, one) = (octets(b"salt"), der::integer(&[1]));
    let scheme = |parameters: &[u8]| {
        of_shrouded(&wrapped(&[&oid(SHA1_AND_40_BIT_RC2), parameters]), &[0; 16])
    };
    let whole = scheme(&wrapped(&[&salt, &one]));
    assert_eq!(
        refused(whole.clone()),
        UnbundleError::OldAlgorithm(OldAlgorithm::Rc2)
    );
    // One iteration for the MAC, one for the key and one for the IV.
    for (most, refusal) in [
        (3, UnbundleError::Undeciphered),
        (2, UnbundleError::Iterations),
        (1, UnbundleError::Iterations),
    ] {
        let read = read_with(whole.clone(), |reading| {
            reading.allowing(&[OldAlgorithm::Rc2]).within(most)
        });
        assert_eq!(read.unwrap_err(), refusal, "{most}");
    }
    for malformed in [
        NULL.to_vec(),
        wrapped(&[&salt]),
        wrapped(&[&salt, &one, &one]),
    ] {
        assert_eq!(refused(scheme(&malformed)), UnbundleError::Malformed);
    }
}

#[test]
fn a_refusal_is_named_says_why_and_shows_its_cause() {
    let unread = PrivateKey::from_pkcs8(Secret::new(Vec::new())).unwrap_err();
    let refusals = [
        (UnbundleError::TooLarge, "too_large"),
        (UnbundleError::Malformed, "malformed"),
        (UnbundleError::Unauthenticated, "unauthenticated"),
        (
            UnbundleError::OldAlgorithm(OldAlgorithm::TripleDes),
            "old_algorithm",
        ),
        (UnbundleError::Unsupported, "unsupported"),
        (UnbundleError::Iterations, "iterations"),
        (UnbundleError::WrongPassword, "wrong_password"),
        (UnbundleError::Undeciphered, "undeciphered"),
        (UnbundleError::UnreadableKey(unread), "unreadable_key"),
        (
            UnbundleError::UnreadableCertificate(X509Error::Malformed),
            "unreadable_certificate",
        ),
        (UnbundleError::SeveralKeys, "several_keys"),
        (UnbundleError::Unpaired, "unpaired"),
        (
            UnbundleError::Crypto(CryptoError::Refused { name: None }),
            "refused",
        ),
    ];
    let mut said = std::collections::HashSet::new();
    for (refusal, kind) in refusals {
        assert_eq!(refusal.kind(), kind);
        assert!(said.insert(refusal.to_string()), "{refusal}");
        assert_eq!(
            std::error::Error::source(&refusal).is_some(),
            matches!(
                refusal,
                UnbundleError::UnreadableKey(_)
                    | UnbundleError::UnreadableCertificate(_)
                    | UnbundleError::Crypto(_)
            )
        );
    }
    let old = UnbundleError::OldAlgorithm(OldAlgorithm::TripleDes);
    assert!(old.to_string().contains("triple_des"), "{old}");
    assert_eq!(EVERY.map(OldAlgorithm::name), ["sha1", "triple_des", "rc2"]);
}
