use std::future::{Ready, ready as now};

use super::*;
use crate::testing::ready;
use crate::{CryptoError, VerifyingKey};

/// A verifier for which a key's signature of a message is the key's
/// `SubjectPublicKeyInfo` and then the message: what each certificate here
/// is signed with, so that one key's signature is never another's.
struct Fake;

impl Verifier for Fake {
    fn verify(
        &self,
        _: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        let holds: Ready<Result<bool, CryptoError>> = now(Ok(match key {
            VerifyingKey::Public(key) => signature == fake(key, message),
            VerifyingKey::Shared(_) => false,
        }));
        holds
    }
}

/// What [`Fake`] takes for `key`'s signature of `message`.
fn fake(key: &PublicKey, message: &[u8]) -> Vec<u8> {
    [
        key.to_spki(),
        crate::Digest::of(message).as_bytes().to_vec(),
    ]
    .concat()
}

/// A verifier that refuses every key.
struct Refusing;

impl Verifier for Refusing {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        now(Err(CryptoError::Refused { name: None }))
    }
}

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match body.len() {
        short @ 0..0x80 => out.push(u8::try_from(short).unwrap()),
        long @ 0x80..0x100 => out.extend([0x81, u8::try_from(long).unwrap()]),
        long => {
            out.push(0x82);
            out.extend(u16::try_from(long).unwrap().to_be_bytes());
        }
    }
    out.extend_from_slice(body);
    out
}

fn sequence(parts: &[&[u8]]) -> Vec<u8> {
    tlv(0x30, &parts.concat())
}

fn oid(dotted: &str) -> Vec<u8> {
    let arcs: Vec<u64> = dotted.split('.').map(|arc| arc.parse().unwrap()).collect();
    let mut body = Vec::new();
    let first = arcs[0]
        .checked_mul(40)
        .and_then(|top| top.checked_add(arcs[1]));
    for arc in [first.unwrap()]
        .into_iter()
        .chain(arcs[2..].iter().copied())
    {
        let mut groups = vec![(arc & 0x7f) as u8];
        let mut rest = arc >> 7;
        while rest > 0 {
            groups.push((rest & 0x7f) as u8 | 0x80);
            rest >>= 7;
        }
        groups.reverse();
        body.extend(groups);
    }
    tlv(0x06, &body)
}

/// A name of one common name.
fn name(common: &str) -> Vec<u8> {
    sequence(&[&tlv(
        0x31,
        &sequence(&[&oid("2.5.4.3"), &tlv(0x0c, common.as_bytes())]),
    )])
}

fn ed25519_algorithm() -> Vec<u8> {
    sequence(&[&oid("1.3.101.112")])
}

fn utc(written: &str) -> Vec<u8> {
    tlv(0x17, written.as_bytes())
}

fn generalized(written: &str) -> Vec<u8> {
    tlv(0x18, written.as_bytes())
}

/// The Ed25519 key of 32 bytes of `byte`, which no signature here needs to
/// be made with.
fn key(byte: u8) -> PublicKey {
    PublicKey::ed25519(&[byte; 32]).unwrap()
}

fn extension(oid_: &str, critical: bool, value: &[u8]) -> Vec<u8> {
    let flag = if critical {
        tlv(0x01, &[0xff])
    } else {
        Vec::new()
    };
    sequence(&[&oid(oid_), &flag, &tlv(0x04, value)])
}

/// The basic constraints of an authority, with the longest path it allows.
fn authority(longest: Option<u8>) -> Vec<u8> {
    let path = longest.map(|most| tlv(0x02, &[most])).unwrap_or_default();
    extension(
        BASIC_CONSTRAINTS,
        true,
        &sequence(&[&tlv(0x01, &[0xff]), &path]),
    )
}

/// What a certificate is made of, each part as it is written.
#[derive(Clone)]
struct Draft {
    version: Option<Vec<u8>>,
    serial: Vec<u8>,
    algorithm: Vec<u8>,
    outer: Option<Vec<u8>>,
    issuer: Vec<u8>,
    not_before: Vec<u8>,
    not_after: Vec<u8>,
    subject: Vec<u8>,
    key: Vec<u8>,
    extensions: Option<Vec<Vec<u8>>>,
}

impl Draft {
    /// A certificate of version 3 for `subject`'s key `key`, issued by
    /// `issuer`, holding from 2025 to 2035, with no extensions.
    fn new(subject: &str, key: &PublicKey, issuer: &str) -> Self {
        Self {
            version: Some(tlv(0x02, &[2])),
            serial: tlv(0x02, &[1]),
            algorithm: ed25519_algorithm(),
            outer: None,
            issuer: name(issuer),
            not_before: utc("250101000000Z"),
            not_after: utc("350101000000Z"),
            subject: name(subject),
            key: key.to_spki(),
            extensions: None,
        }
    }

    /// The same, with `extensions`, and with none where they are none.
    fn with(mut self, extensions: Vec<Vec<u8>>) -> Self {
        self.extensions = (!extensions.is_empty()).then_some(extensions);
        self
    }

    fn signed_part(&self) -> Vec<u8> {
        let version = self
            .version
            .as_ref()
            .map(|version| tlv(0xa0, version))
            .unwrap_or_default();
        let extensions = self
            .extensions
            .as_ref()
            .map(|list| {
                tlv(
                    0xa3,
                    &sequence(&list.iter().map(Vec::as_slice).collect::<Vec<_>>()),
                )
            })
            .unwrap_or_default();
        sequence(&[
            &version,
            &self.serial,
            &self.algorithm,
            &self.issuer,
            &sequence(&[&self.not_before, &self.not_after]),
            &self.subject,
            &self.key,
            &extensions,
        ])
    }

    /// The certificate, signed by `by`.
    fn signed(&self, by: &PublicKey) -> Vec<u8> {
        let signed = self.signed_part();
        let signature = [vec![0], fake(by, &signed)].concat();
        let outer = self.outer.clone().unwrap_or_else(|| self.algorithm.clone());
        sequence(&[&signed, &outer, &tlv(0x03, &signature)])
    }

    fn read(&self, by: &PublicKey) -> Result<Certificate, X509Error> {
        Certificate::read(&self.signed(by))
    }

    fn certificate(&self, by: &PublicKey) -> Certificate {
        self.read(by).unwrap()
    }
}

/// An authority: its name, its key and its certificate.
struct Authority {
    name: String,
    key: PublicKey,
    certificate: Certificate,
}

impl Authority {
    /// A root that signed itself.
    fn root(name: &str, byte: u8) -> Self {
        let key = key(byte);
        let certificate = Draft::new(name, &key, name)
            .with(vec![authority(None)])
            .certificate(&key);
        Self {
            name: name.to_owned(),
            key,
            certificate,
        }
    }

    /// An authority this one signed, with `extensions`.
    fn below(&self, name: &str, byte: u8, extensions: Vec<Vec<u8>>) -> Self {
        let key = key(byte);
        let certificate = Draft::new(name, &key, &self.name)
            .with(extensions)
            .certificate(&self.key);
        Self {
            name: name.to_owned(),
            key,
            certificate,
        }
    }

    /// A key's own certificate this authority signed.
    fn certify(&self, extensions: Vec<Vec<u8>>) -> Certificate {
        Draft::new("own", &key(0x77), &self.name)
            .with(extensions)
            .certificate(&self.key)
    }
}

/// A moment all the certificates here hold at.
fn moment() -> Timestamp {
    "2026-06-01T00:00:00Z".parse().unwrap()
}

/// What checking `chain` to `roots` at the test moment answers.
fn checked(chain: &[Certificate], roots: &[&Authority]) -> Result<(), ChainError> {
    let roots: Vec<Certificate> = roots.iter().map(|root| root.certificate.clone()).collect();
    ready(Check::new(&roots, moment()).verify(&Fake, chain))
}

#[test]
fn a_key_certified_by_an_authority_the_root_signed_reads_back_to_it() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = between.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), between.certificate.clone()], &[&root]),
        Ok(())
    );
    assert_eq!(
        checked(
            &[own, between.certificate, root.certificate.clone()],
            &[&root]
        ),
        Ok(())
    );
}

#[test]
fn a_key_the_root_signed_reads_back_to_it_with_the_root_or_without() {
    let root = Authority::root("root", 1);
    let own = root.certify(Vec::new());
    assert_eq!(checked(std::slice::from_ref(&own), &[&root]), Ok(()));
    assert_eq!(checked(&[own, root.certificate.clone()], &[&root]), Ok(()));
}

#[test]
fn a_certificate_carrying_a_roots_name_without_its_signature_anchors_nothing() {
    let root = Authority::root("root", 1);
    let forger = Authority::root("root", 9);
    let own = forger.certify(Vec::new());
    assert_eq!(
        checked(std::slice::from_ref(&own), &[&root]),
        Err(ChainError::NoRoot)
    );
    assert_eq!(
        checked(&[own, forger.certificate], &[&root]),
        Err(ChainError::NoRoot)
    );
    // Of two roots of the same name, the one that signed it anchors it.
    let real = root.certify(Vec::new());
    assert_eq!(
        checked(&[real], &[&Authority::root("root", 9), &root]),
        Ok(())
    );
}

#[test]
fn a_root_alone_is_never_its_own_anchor() {
    let root = Authority::root("root", 1);
    assert_eq!(
        checked(std::slice::from_ref(&root.certificate), &[&root]),
        Err(ChainError::NoRoot)
    );
    // Nor is another issue of it, of the same name and key.
    let again = Draft::new("root", &root.key, "root")
        .with(vec![authority(Some(3))])
        .certificate(&root.key);
    assert_eq!(checked(&[again], &[&root]), Err(ChainError::NoRoot));
}

#[test]
fn a_chain_missing_its_intermediate_is_refused() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = between.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), root.certificate.clone()], &[&root]),
        Err(ChainError::Unlinked)
    );
    assert_eq!(checked(&[own], &[&root]), Err(ChainError::NoRoot));
}

#[test]
fn an_intermediate_that_is_no_authority_signs_nothing() {
    let root = Authority::root("root", 1);
    let impostor = root.below("impostor", 2, Vec::new());
    let own = impostor.certify(Vec::new());
    assert_eq!(
        checked(&[own.clone(), impostor.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
    let constrained = extension(BASIC_CONSTRAINTS, true, &sequence(&[]));
    let not = root.below("not", 3, vec![constrained]);
    assert_eq!(
        checked(&[not.certify(Vec::new()), not.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
}

#[test]
fn an_authority_whose_key_may_not_sign_certificates_signs_none() {
    let root = Authority::root("root", 1);
    // A digital signature only: bit 0.
    let signing = extension(KEY_USAGE, true, &tlv(0x03, &[7, 0x80]));
    let narrow = root.below("narrow", 2, vec![authority(None), signing]);
    assert!(!narrow.certificate.may_sign_certificates());
    assert_eq!(
        checked(&[narrow.certify(Vec::new()), narrow.certificate], &[&root]),
        Err(ChainError::NotAnAuthority)
    );
    // Certificates: bit 5.
    let certifying = extension(KEY_USAGE, true, &tlv(0x03, &[2, 0x04]));
    let wide = root.below("wide", 3, vec![authority(None), certifying]);
    assert!(wide.certificate.may_sign_certificates());
    assert_eq!(
        checked(&[wide.certify(Vec::new()), wide.certificate], &[&root]),
        Ok(())
    );
}

#[test]
fn an_authority_held_to_no_authorities_below_it_signs_no_authority() {
    let root = Authority::root("root", 1);
    let narrow = root.below("narrow", 2, vec![authority(Some(0))]);
    let under = narrow.below("under", 3, vec![authority(None)]);
    let own = under.certify(Vec::new());
    assert_eq!(
        checked(
            &[own, under.certificate, narrow.certificate.clone()],
            &[&root]
        ),
        Err(ChainError::PathTooLong)
    );
    let direct = narrow.certify(Vec::new());
    assert_eq!(checked(&[direct, narrow.certificate], &[&root]), Ok(()));
    let one = root.below("one", 4, vec![authority(Some(1))]);
    let under = one.below("under", 5, vec![authority(Some(0))]);
    let own = under.certify(Vec::new());
    assert_eq!(
        checked(&[own, under.certificate, one.certificate], &[&root]),
        Ok(())
    );
}

#[test]
fn a_chain_to_another_root_is_refused() {
    let root = Authority::root("root", 1);
    let other = Authority::root("other", 2);
    let own = other.certify(Vec::new());
    assert_eq!(
        checked(&[own, other.certificate], &[&root]),
        Err(ChainError::NoRoot)
    );
    assert_eq!(
        checked(&[root.certify(Vec::new())], &[]),
        Err(ChainError::NoRoot)
    );
}

#[test]
fn certificates_out_of_date_are_refused_and_the_keys_own_dates_can_be_set_aside() {
    let root = Authority::root("root", 1);
    let mut draft = Draft::new("own", &key(7), "root");
    draft.not_after = utc("251231235959Z");
    let own = draft.certificate(&root.key);
    let roots = [root.certificate.clone()];
    let check = Check::new(&roots, moment());
    let chain = [own, root.certificate.clone()];
    assert_eq!(
        ready(check.verify(&Fake, &chain)),
        Err(ChainError::OutOfDate)
    );
    let lenient = check.ignoring_the_keys_dates();
    assert_eq!(ready(lenient.verify(&Fake, &chain)), Ok(()));
    let long_ago: Timestamp = "2000-01-01T00:00:00Z".parse().unwrap();
    let before = Check::new(&roots, long_ago).ignoring_the_keys_dates();
    assert_eq!(
        ready(before.verify(&Fake, &chain)),
        Err(ChainError::OutOfDate)
    );
}

#[test]
fn a_certificate_holds_from_its_first_moment_to_its_last() {
    let certificate = Draft::new("own", &key(7), "root").certificate(&key(1));
    let first: Timestamp = "2025-01-01T00:00:00Z".parse().unwrap();
    let last: Timestamp = "2035-01-01T00:00:00Z".parse().unwrap();
    let second = jiff::SignedDuration::from_secs(1);
    assert_eq!(
        (certificate.not_before(), certificate.not_after()),
        (first.as_second(), last.as_second())
    );
    assert!(certificate.holds_at(first) && certificate.holds_at(last));
    assert!(!certificate.holds_at(first - second));
    assert!(!certificate.holds_at(last + second));
}

#[test]
fn nothing_that_is_not_a_short_chain_is_checked() {
    let root = Authority::root("root", 1);
    assert_eq!(checked(&[], &[&root]), Err(ChainError::Empty));
    let between = root.below("between", 2, vec![authority(None)]);
    let long = vec![between.certificate; MOST_CHAIN + 1];
    assert_eq!(checked(&long, &[&root]), Err(ChainError::TooLong));
}

#[test]
fn a_certificate_carrying_a_critical_extension_nothing_here_reads_is_refused() {
    let root = Authority::root("root", 1);
    let unknown = extension("1.2.3.4", true, &[0x05, 0x00]);
    let own = root.certify(vec![unknown]);
    assert!(!own.understood());
    assert_eq!(
        checked(&[own], &[&root]),
        Err(ChainError::CriticalExtension)
    );
    let known = extension("1.2.3.4", false, &[0x05, 0x00]);
    assert_eq!(checked(&[root.certify(vec![known])], &[&root]), Ok(()));
}

#[test]
fn a_certificate_marking_a_constraint_nothing_here_holds_to_critical_is_refused() {
    let root = Authority::root("root", 1);
    let subtree = sequence(&[&tlv(0x82, b"example.com")]);
    let constraints = [
        ("2.5.29.30", sequence(&[&tlv(0xa0, &subtree)])),
        ("2.5.29.36", sequence(&[&tlv(0x80, &[0])])),
        ("2.5.29.54", tlv(0x02, &[0])),
    ];
    for (named, content) in constraints {
        let own = root.certify(vec![extension(named, false, &content)]);
        assert_eq!(checked(&[own], &[&root]), Ok(()), "{named}");
        let own = root.certify(vec![extension(named, true, &content)]);
        assert_eq!(
            checked(&[own], &[&root]),
            Err(ChainError::CriticalExtension),
            "{named}"
        );
    }
    for understood in UNDERSTOOD.iter().skip(3) {
        let own = root.certify(vec![extension(understood, true, &[0x05, 0x00])]);
        assert!(own.understood(), "{understood}");
    }
}

#[test]
fn a_certificate_signed_under_another_algorithm_than_its_signed_part_names_is_refused() {
    let mut draft = Draft::new("own", &key(7), "root");
    draft.outer = Some(sequence(&[&oid("1.2.840.10045.4.3.2")]));
    assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed));
}

#[test]
fn a_certificate_signed_under_an_algorithm_not_accepted_is_refused() {
    let root = Authority::root("root", 1);
    let roots = [root.certificate.clone()];
    let mut draft = Draft::new("own", &key(7), "root");
    // ECDSA by an Ed25519 key is no algorithm at all.
    draft.algorithm = sequence(&[&oid("1.2.840.10045.4.3.2")]);
    let own = draft.certificate(&root.key);
    assert_eq!(own.signed_with(&root.key), None);
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Fake, std::slice::from_ref(&own))),
        Err(ChainError::NoRoot)
    );
    let between = root.below("between", 2, vec![authority(None)]);
    let mut draft = Draft::new("own", &key(7), "between");
    draft.algorithm = sequence(&[&oid("1.2.840.10045.4.3.2")]);
    let chain = [draft.certificate(&between.key), between.certificate.clone()];
    assert_eq!(
        ready(check.verify(&Fake, &chain)),
        Err(ChainError::UnacceptedAlgorithm)
    );
    // Ed25519 accepted no more.
    let own = between.certify(Vec::new());
    let chain = [own, between.certificate];
    let narrow = check.accepting(&[Algorithm::EcdsaP256Sha256]);
    assert_eq!(
        ready(narrow.verify(&Fake, &chain)),
        Err(ChainError::UnacceptedAlgorithm)
    );
    assert!(!ACCEPTED.contains(&Algorithm::RsaPkcs1Sha1));
}

#[test]
fn a_signature_that_does_not_hold_or_that_the_verifier_refuses_signs_nothing() {
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let forged = Draft::new("own", &key(7), "between").certificate(&key(3));
    assert_eq!(
        checked(&[forged, between.certificate.clone()], &[&root]),
        Err(ChainError::Unsigned)
    );
    let roots = [root.certificate.clone()];
    let chain = [between.certify(Vec::new()), between.certificate];
    let check = Check::new(&roots, moment());
    assert_eq!(
        ready(check.verify(&Refusing, &chain)),
        Err(ChainError::Unsigned)
    );
}

#[test]
fn the_algorithms_certificates_are_signed_under_are_read_with_their_keys() {
    let rsa = PublicKey::from_spki(&crate::testing::der_of(crate::testing::RSA_SPKI)).unwrap();
    let p256 = PublicKey::from_spki(&crate::testing::der_of(crate::testing::EC_SPKI)).unwrap();
    let cases = [
        ("1.2.840.113549.1.1.5", &rsa, Some(Algorithm::RsaPkcs1Sha1)),
        (
            "1.2.840.113549.1.1.11",
            &rsa,
            Some(Algorithm::RsaPkcs1Sha256),
        ),
        (
            "1.2.840.113549.1.1.12",
            &rsa,
            Some(Algorithm::RsaPkcs1Sha384),
        ),
        (
            "1.2.840.113549.1.1.13",
            &rsa,
            Some(Algorithm::RsaPkcs1Sha512),
        ),
        (
            "1.2.840.10045.4.3.2",
            &p256,
            Some(Algorithm::EcdsaP256Sha256),
        ),
        (
            "1.2.840.10045.4.3.3",
            &p256,
            Some(Algorithm::EcdsaP256Sha384),
        ),
        ("1.2.840.113549.1.1.11", &p256, None),
        ("1.2.840.113549.1.1.10", &rsa, None),
    ];
    for (named, signer, algorithm) in cases {
        let mut draft = Draft::new("own", &key(7), "root");
        draft.algorithm = sequence(&[&oid(named)]);
        assert_eq!(
            draft.certificate(signer).signed_with(signer),
            algorithm,
            "{named}"
        );
    }
    let mut draft = Draft::new("own", &key(7), "root");
    draft.algorithm = sequence(&[&oid("1.2.840.113549.1.1.11"), &tlv(0x05, &[])]);
    assert_eq!(
        draft.certificate(&rsa).signed_with(&rsa),
        Some(Algorithm::RsaPkcs1Sha256)
    );
    // A `NULL` with content, and parameters where none are taken.
    draft.algorithm = sequence(&[&oid("1.2.840.113549.1.1.11"), &tlv(0x05, &[0])]);
    assert_eq!(draft.read(&rsa), Err(X509Error::Malformed));
    draft.algorithm = sequence(&[&oid("1.2.840.10045.4.3.2"), &tlv(0x05, &[])]);
    assert_eq!(draft.read(&rsa), Err(X509Error::Malformed));
    for (named, kind) in [
        ("2.16.840.1.101.3.4.3.17", KeyKind::MlDsa44),
        ("2.16.840.1.101.3.4.3.18", KeyKind::MlDsa65),
        ("2.16.840.1.101.3.4.3.19", KeyKind::MlDsa87),
    ] {
        let signed = Signed::of(&oid(named)).unwrap();
        assert!(signed.algorithm(kind).is_some(), "{named}");
        assert_eq!(signed.algorithm(KeyKind::Ed25519), None, "{named}");
    }
    let p384 = Signed::algorithm(Signed::EcdsaSha256, KeyKind::Ec(Curve::P384));
    assert_eq!(p384, Some(Algorithm::EcdsaP384Sha256));
    let p384 = Signed::algorithm(Signed::EcdsaSha384, KeyKind::Ec(Curve::P384));
    assert_eq!(p384, Some(Algorithm::EcdsaP384Sha384));
}

#[test]
fn a_certificate_is_read_as_it_is_written() {
    let root = key(1);
    let draft = Draft::new("own", &key(7), "root").with(vec![
        extension("1.2.3.4", false, &[0x05, 0x00]),
        extension(
            EXTENDED_KEY_USAGE,
            false,
            &sequence(&[&oid("1.3.6.1.5.5.7.3.2")]),
        ),
    ]);
    let der = draft.signed(&root);
    let certificate = Certificate::read(&der).unwrap();
    assert_eq!(certificate.der(), der);
    assert_eq!(certificate.version(), 3);
    assert_eq!(certificate.serial(), [1]);
    assert_eq!(certificate.issuer().text("2.5.4.3"), Some("root"));
    assert_eq!(certificate.subject().text("2.5.4.3"), Some("own"));
    assert_eq!(certificate.subject().text("2.5.4.10"), None);
    assert_eq!(certificate.subject().der(), name("own"));
    assert!(!certificate.subject().is_empty());
    assert_eq!(certificate.key(), &key(7));
    assert_eq!(certificate.extensions().len(), 2);
    let extension = certificate.extension("1.2.3.4").unwrap();
    assert_eq!((extension.oid(), extension.critical()), ("1.2.3.4", false));
    assert_eq!(extension.value(), [0x05, 0x00]);
    assert_eq!(certificate.extension("1.2.3.5"), None);
    assert_eq!(
        certificate.purposes(),
        Some(["1.3.6.1.5.5.7.3.2".to_owned()].as_slice())
    );
    assert_eq!(certificate.basic_constraints(), None);
    let attribute = &certificate.subject().attributes()[0];
    assert_eq!(
        (attribute.oid(), attribute.tag()),
        ("2.5.4.3", Tag::UTF8_STRING)
    );
    assert_eq!(attribute.value(), b"own");
}

#[test]
fn the_text_of_a_name_is_read_from_its_string_types_alone() {
    let attribute = |tag: u8, value: &[u8]| {
        let mut draft = Draft::new("own", &key(7), "root");
        draft.subject = sequence(&[&tlv(0x31, &sequence(&[&oid("2.5.4.6"), &tlv(tag, value)]))]);
        draft
            .certificate(&key(1))
            .subject()
            .text("2.5.4.6")
            .map(str::to_owned)
    };
    assert_eq!(attribute(0x13, b"NL"), Some("NL".to_owned()));
    assert_eq!(attribute(0x16, b"NL"), Some("NL".to_owned()));
    assert_eq!(attribute(0x0c, &[0xff]), None);
    assert_eq!(attribute(0x1e, b"\0N"), None);
    let mut draft = Draft::new("own", &key(7), "root");
    draft.subject = sequence(&[]);
    assert!(draft.certificate(&key(1)).subject().is_empty());
    // A relative name of no attribute, and an attribute with more after it.
    draft.subject = sequence(&[&tlv(0x31, &[])]);
    assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed));
    draft.subject = sequence(&[&tlv(
        0x31,
        &sequence(&[&oid("2.5.4.6"), &tlv(0x13, b"NL"), &tlv(0x13, b"BE")]),
    )]);
    assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed));
}

#[test]
fn a_certificate_of_version_1_is_read_and_one_of_version_2_is_not() {
    let mut draft = Draft::new("own", &key(7), "root");
    draft.version = None;
    assert_eq!(draft.certificate(&key(1)).version(), 1);
    // Extensions are version 3's.
    let extended = draft.clone().with(vec![extension("1.2.3.4", false, &[])]);
    assert_eq!(extended.read(&key(1)), Err(X509Error::Malformed));
    for written in [
        tlv(0x02, &[0]),
        tlv(0x02, &[1]),
        tlv(0x02, &[3]),
        tlv(0x04, &[2]),
    ] {
        draft.version = Some(written);
        assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed));
    }
}

#[test]
fn a_serial_number_is_positive_and_at_most_twenty_bytes() {
    let mut draft = Draft::new("own", &key(7), "root");
    draft.serial = tlv(0x02, &[[0x7f].as_slice(), &[0xff; 19]].concat());
    assert_eq!(draft.certificate(&key(1)).serial().len(), 20);
    draft.serial = tlv(0x02, &[[0x00, 0x80].as_slice(), &[0xff; 19]].concat());
    assert_eq!(draft.certificate(&key(1)).serial().len(), 20);
    for serial in [
        [[0x01].as_slice(), &[0; 20]].concat(),
        vec![0x00],
        vec![0x80],
        vec![0x00, 0x01],
    ] {
        draft.serial = tlv(0x02, &serial);
        assert_eq!(draft.read(&key(1)), Err(X509Error::Malformed), "{serial:?}");
    }
}

#[test]
fn the_dates_are_read_as_rfc_5280_writes_them() {
    let read = |not_before: Vec<u8>| {
        let mut draft = Draft::new("own", &key(7), "root");
        draft.not_before = not_before;
        draft.read(&key(1)).map(|certificate| {
            Timestamp::from_second(certificate.not_before()).map_or_else(
                |_| certificate.not_before().to_string(),
                |moment| moment.to_string(),
            )
        })
    };
    let at = |text: &str| Ok(text.to_owned());
    assert_eq!(read(utc("500101000000Z")), at("1950-01-01T00:00:00Z"));
    assert_eq!(read(utc("491231235959Z")), at("2049-12-31T23:59:59Z"));
    assert_eq!(
        read(generalized("20500101000000Z")),
        at("2050-01-01T00:00:00Z")
    );
    // The moment RFC 5280 gives a certificate with no end, which is past
    // the last a `Timestamp` holds.
    assert_eq!(read(generalized("99991231235959Z")), at("253402300799"));
    assert_eq!(
        read(generalized("00000101000000Z")),
        at("0000-01-01T00:00:00Z")
    );
    for wrong in [
        utc("5001010000Z"),
        utc("500101000000"),
        utc("500101000000+0000"),
        utc("500101000000z"),
        utc("5001010000 0Z"),
        utc("501301000000Z"),
        utc("500132000000Z"),
        utc("500101240000Z"),
        utc("500101006000Z"),
        utc("500101000060Z"),
        utc("Z"),
        generalized("20500101000000.5Z"),
        generalized("205001010000Z"),
        tlv(0x04, b"500101000000Z"),
    ] {
        assert_eq!(read(wrong.clone()), Err(X509Error::Malformed), "{wrong:?}");
    }
}

#[test]
fn extensions_are_read_once_each_and_never_none() {
    let draft = Draft::new("own", &key(7), "root");
    let twice = draft.clone().with(vec![
        extension("1.2.3.4", false, &[]),
        extension("1.2.3.4", true, &[]),
    ]);
    assert_eq!(twice.read(&key(1)), Err(X509Error::Malformed));
    let mut none = draft.clone();
    none.extensions = Some(Vec::new());
    assert_eq!(none.read(&key(1)), Err(X509Error::Malformed));
    let many = (0..=MOST_PARTS).map(|at| extension(&format!("1.2.3.{at}"), false, &[]));
    let too_many = draft.clone().with(many.collect());
    assert_eq!(too_many.read(&key(1)), Err(X509Error::TooLarge));
    let most = (0..MOST_PARTS).map(|at| extension(&format!("1.2.3.{at}"), false, &[]));
    assert!(draft.clone().with(most.collect()).read(&key(1)).is_ok());
    // A `critical` written as `FALSE` is read; one written as neither is not.
    let written = sequence(&[&oid("1.2.3.4"), &tlv(0x01, &[0]), &tlv(0x04, &[])]);
    let read = draft.clone().with(vec![written]).certificate(&key(1));
    assert!(!read.extensions()[0].critical());
    let wrong = sequence(&[&oid("1.2.3.4"), &tlv(0x01, &[1]), &tlv(0x04, &[])]);
    assert_eq!(
        draft.clone().with(vec![wrong]).read(&key(1)),
        Err(X509Error::Malformed)
    );
    let after = sequence(&[&oid("1.2.3.4"), &tlv(0x04, &[]), &tlv(0x05, &[])]);
    assert_eq!(
        draft.with(vec![after]).read(&key(1)),
        Err(X509Error::Malformed)
    );
}

#[test]
fn the_extensions_read_here_are_refused_where_they_are_written_wrongly() {
    let draft = Draft::new("own", &key(7), "root");
    let read = |extension: Vec<u8>| draft.clone().with(vec![extension]).read(&key(1));
    let constraints = |content: &[&[u8]]| extension(BASIC_CONSTRAINTS, false, &sequence(content));
    let held = read(constraints(&[
        &tlv(0x01, &[0xff]),
        &tlv(0x02, &[0x7f, 0xff, 0xff, 0xff]),
    ]));
    let held = held.unwrap().basic_constraints().unwrap();
    assert_eq!(
        (held.authority(), held.longest_path()),
        (true, Some(0x7fff_ffff))
    );
    let none = read(constraints(&[])).unwrap().basic_constraints().unwrap();
    assert_eq!((none.authority(), none.longest_path()), (false, None));
    for wrong in [
        constraints(&[&tlv(0x02, &[0])]),
        constraints(&[&tlv(0x01, &[0x00])]),
        constraints(&[&tlv(0x01, &[0xff]), &tlv(0x02, &[0xff])]),
        constraints(&[&tlv(0x01, &[0xff]), &tlv(0x02, &[1, 0, 0, 0, 0])]),
        constraints(&[&tlv(0x01, &[0xff]), &tlv(0x02, &[0]), &tlv(0x05, &[])]),
        extension(BASIC_CONSTRAINTS, false, &tlv(0x04, &[])),
        extension(KEY_USAGE, false, &tlv(0x03, &[0])),
        extension(KEY_USAGE, false, &tlv(0x03, &[8, 0x80])),
        extension(KEY_USAGE, false, &tlv(0x04, &[0, 0x80])),
        extension(EXTENDED_KEY_USAGE, false, &sequence(&[])),
        extension(EXTENDED_KEY_USAGE, false, &sequence(&[&tlv(0x05, &[])])),
    ] {
        assert_eq!(read(wrong.clone()), Err(X509Error::Malformed), "{wrong:?}");
    }
    let many: Vec<Vec<u8>> = (0..=MOST_PARTS)
        .map(|at| oid(&format!("1.2.{at}")))
        .collect();
    let purposes = sequence(&many.iter().map(Vec::as_slice).collect::<Vec<_>>());
    assert_eq!(
        read(extension(EXTENDED_KEY_USAGE, false, &purposes)),
        Err(X509Error::Malformed)
    );
}

#[test]
fn nothing_that_is_not_one_certificate_is_read() {
    let draft = Draft::new("own", &key(7), "root");
    let der = draft.signed(&key(1));
    assert!(Certificate::read(&der).is_ok());
    let mut trailing = der.clone();
    trailing.push(0);
    for wrong in [
        trailing,
        b"not a certificate".to_vec(),
        Vec::new(),
        der[..der.len() - 1].to_vec(),
        sequence(&[&draft.signed_part(), &ed25519_algorithm()]),
        sequence(&[
            &draft.signed_part(),
            &ed25519_algorithm(),
            &tlv(0x03, &[1, 0]),
        ]),
        sequence(&[&draft.signed_part(), &tlv(0x05, &[]), &tlv(0x03, &[0])]),
        sequence(&[&tlv(0x05, &[]), &ed25519_algorithm(), &tlv(0x03, &[0])]),
    ] {
        assert_eq!(Certificate::read(&wrong), Err(X509Error::Malformed));
    }
    let mut keyless = draft.clone();
    keyless.key = tlv(0x05, &[]);
    assert_eq!(keyless.read(&key(1)), Err(X509Error::Malformed));
    keyless.key = sequence(&[&sequence(&[&oid("1.2.3.4")]), &tlv(0x03, &[0, 1])]);
    assert_eq!(keyless.read(&key(1)), Err(X509Error::UnreadableKey));
    let mut nameless = draft.clone();
    nameless.issuer = tlv(0x05, &[]);
    assert_eq!(nameless.read(&key(1)), Err(X509Error::Malformed));
    let mut undated = draft.clone();
    undated.not_after = Vec::new();
    assert_eq!(undated.read(&key(1)), Err(X509Error::Malformed));
    let mut unnamed = draft;
    unnamed.algorithm = sequence(&[&tlv(0x05, &[])]);
    assert_eq!(unnamed.read(&key(1)), Err(X509Error::Malformed));
}

#[test]
fn a_certificate_is_read_within_its_bounds() {
    let mut draft = Draft::new("own", &key(7), "root");
    let one = tlv(0x31, &sequence(&[&oid("2.5.4.3"), &tlv(0x0c, b"a")]));
    draft.subject = tlv(0x30, &one.repeat(MOST_PARTS));
    assert!(draft.read(&key(1)).is_ok());
    draft.subject = tlv(0x30, &one.repeat(MOST_PARTS + 1));
    assert_eq!(draft.read(&key(1)), Err(X509Error::TooLarge));
    let mut long = Draft::new("own", &key(7), "root");
    long.extensions = Some(vec![extension(
        "1.2.3.4",
        false,
        &vec![0; MOST_CERTIFICATE_BYTES],
    )]);
    assert_eq!(long.read(&key(1)), Err(X509Error::TooLarge));
}

#[test]
fn the_unique_identifiers_of_version_2_are_read_past() {
    let draft = Draft::new("own", &key(7), "root");
    let signed = draft.signed_part();
    let content = der::whole(&signed, Tag::SEQUENCE).unwrap();
    let with = tlv(
        0x30,
        &[content, &tlv(0x81, &[0, 1]), &tlv(0x82, &[0, 2])].concat(),
    );
    let signature = [vec![0], fake(&key(1), &with)].concat();
    let der = sequence(&[&with, &ed25519_algorithm(), &tlv(0x03, &signature)]);
    assert_eq!(Certificate::read(&der).map(|read| read.version()), Ok(3));
}

#[test]
fn an_object_identifier_is_read_in_its_one_spelling() {
    assert_eq!(dotted(&[0x2a, 0x86, 0x48]), Some("1.2.840".to_owned()));
    assert_eq!(dotted(&[0x88, 0x37, 0x03]), Some("2.999.3".to_owned()));
    assert_eq!(dotted(&[0x27]), Some("0.39".to_owned()));
    assert_eq!(dotted(&[0x50]), Some("2.0".to_owned()));
    let largest = [0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];
    assert_eq!(
        dotted(&[[0x2a].as_slice(), &largest].concat()),
        Some(format!("1.2.{}", u64::MAX))
    );
    for wrong in [
        vec![],
        vec![0x2a, 0x80, 0x01],
        vec![0x80, 0x01],
        vec![0x2a, 0x86],
        [[0x2a].as_slice(), &[0x82], &[0xff; 8], &[0x7f]].concat(),
    ] {
        assert_eq!(dotted(&wrong), None, "{wrong:?}");
    }
}

#[test]
fn every_refusal_has_a_name_and_says_what_it_is() {
    let errors = [
        X509Error::TooLarge,
        X509Error::Malformed,
        X509Error::UnreadableKey,
    ];
    let kinds: Vec<&str> = errors.iter().map(|error| error.kind()).collect();
    assert_eq!(kinds, ["too_large", "malformed", "unreadable_key"]);
    assert!(errors.iter().all(|error| !error.to_string().is_empty()));
    let chains = [
        ChainError::Empty,
        ChainError::TooLong,
        ChainError::CriticalExtension,
        ChainError::OutOfDate,
        ChainError::Unlinked,
        ChainError::NotAnAuthority,
        ChainError::PathTooLong,
        ChainError::UnacceptedAlgorithm,
        ChainError::Unsigned,
        ChainError::NoRoot,
    ];
    let kinds: Vec<&str> = chains.iter().map(|error| error.kind()).collect();
    assert_eq!(
        kinds,
        [
            "empty",
            "too_long",
            "critical_extension",
            "out_of_date",
            "unlinked",
            "not_an_authority",
            "path_too_long",
            "unaccepted_algorithm",
            "unsigned",
            "no_root"
        ]
    );
    let said: std::collections::HashSet<String> = chains.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), chains.len());
}

/// A token signed, as [`Fake`] checks it, by `signer`, whose header carries
/// `header`'s members.
fn token(header: &serde_json::Value, signer: &PublicKey) -> String {
    let input = crate::jws::signing_input(header.to_string().as_bytes(), b"{\"sub\":\"me\"}");
    crate::jws::compact(&input, &fake(signer, input.as_bytes()))
}

fn x5c(chain: &[&Certificate]) -> serde_json::Value {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    chain
        .iter()
        .map(|certificate| STANDARD.encode(certificate.der()))
        .collect()
}

/// What checking `token` by its `x5c` to `root` under `EdDSA` answers.
fn chained(token: &str, root: &Authority) -> Result<Certificate, crate::jws::JwsError> {
    let roots = [root.certificate.clone()];
    let check = Check::new(&roots, moment());
    let read = crate::jws::Compact::read(token)?;
    ready(read.verify_chained(&Fake, Algorithm::Ed25519, &check))
}

#[test]
fn a_token_is_checked_by_the_key_its_certificates_vouch_for() {
    use crate::jws::JwsError;
    use serde_json::json;
    let root = Authority::root("root", 1);
    let between = root.below("between", 2, vec![authority(None)]);
    let own = between.certify(Vec::new());
    let chain = x5c(&[&own, &between.certificate]);
    let signed = token(&json!({"alg": "EdDSA", "x5c": chain}), own.key());
    assert_eq!(chained(&signed, &root), Ok(own.clone()));
    // Signed by another key than the certificate's.
    let forged = token(&json!({"alg": "EdDSA", "x5c": chain}), &key(3));
    assert_eq!(chained(&forged, &root), Err(JwsError::WrongSignature));
    // To another root.
    let other = Authority::root("other", 4);
    let refused = chained(&signed, &other);
    assert_eq!(refused, Err(JwsError::Chain(ChainError::NoRoot)));
    assert_eq!(refused.unwrap_err().kind(), "no_root");
    // Under an algorithm the key is not for.
    let roots = [root.certificate.clone()];
    let check = Check::new(&roots, moment());
    let read = crate::jws::Compact::read(&signed).unwrap();
    let unfit = ready(read.verify_chained(&Fake, Algorithm::EcdsaP256Sha256, &check));
    assert_eq!(unfit, Err(JwsError::UnfitKey));
    let refusing = ready(read.verify_chained(&Refusing, Algorithm::Ed25519, &check));
    assert_eq!(refusing, Err(JwsError::Chain(ChainError::Unsigned)));
}

#[test]
fn a_token_whose_certificates_are_not_written_as_x5c_writes_them_is_refused() {
    use crate::jws::JwsError;
    use base64::Engine as _;
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
    use serde_json::json;
    let root = Authority::root("root", 1);
    let own = root.certify(Vec::new());
    let unpadded = STANDARD_NO_PAD.encode(own.der());
    assert_ne!(
        unpadded,
        STANDARD.encode(own.der()),
        "the DER needs padding"
    );
    let cases = [
        (json!({"alg": "EdDSA"}), JwsError::UnknownKey),
        (
            json!({"alg": "EdDSA", "x5c": STANDARD.encode(own.der())}),
            JwsError::Malformed,
        ),
        (json!({"alg": "EdDSA", "x5c": []}), JwsError::Malformed),
        (json!({"alg": "EdDSA", "x5c": [7]}), JwsError::Malformed),
        (
            json!({"alg": "EdDSA", "x5c": [unpadded]}),
            JwsError::Malformed,
        ),
        (
            json!({"alg": "EdDSA", "x5c": ["bm90IGEgY2VydGlmaWNhdGU="]}),
            JwsError::Malformed,
        ),
        (
            json!({"alg": "EdDSA", "x5c": vec![STANDARD.encode(own.der()); MOST_CHAIN + 1]}),
            JwsError::Malformed,
        ),
    ];
    for (header, refusal) in cases {
        let signed = token(&header, own.key());
        assert_eq!(chained(&signed, &root), Err(refusal), "{header}");
    }
    let most = json!({"alg": "EdDSA", "x5c": vec![STANDARD.encode(own.der()); MOST_CHAIN]});
    let signed = token(&most, own.key());
    let read = crate::jws::Compact::read_within(&signed, 64 * 1024).unwrap();
    assert_eq!(read.certificates().map(|chain| chain.len()), Ok(MOST_CHAIN));
    assert_eq!(
        JwsError::Chain(ChainError::OutOfDate).to_string(),
        format!(
            "the token's certificates do not vouch for its key: {}",
            ChainError::OutOfDate
        )
    );
}

#[test]
fn a_token_signature_longer_than_any_is_refused_once_its_chain_holds() {
    use crate::jws::{JwsError, MOST_SIGNATURE_BYTES, compact, signing_input};
    use serde_json::json;
    let root = Authority::root("root", 1);
    let own = root.certify(Vec::new());
    let header = json!({"alg": "EdDSA", "x5c": x5c(&[&own])});
    let signed = signing_input(header.to_string().as_bytes(), b"{}");
    let long = compact(&signed, &vec![0; MOST_SIGNATURE_BYTES + 1]);
    assert_eq!(chained(&long, &root), Err(JwsError::Malformed));
}
