use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_secret::Secret;

use super::*;
use crate::testing;
use crate::x509::Authority as Issuing;
use crate::{PrivateKey, Signer, SigningKey};

/// A signer of the Ed25519 key of RFC 8037, whose signature is what
/// [`Fake`] takes for that key's.
struct Signs {
    public: PublicKey,
    signed: AtomicBool,
}

impl Signs {
    fn new() -> Self {
        Self {
            public: PublicKey::from_pem(testing::ED_SPKI).unwrap(),
            signed: AtomicBool::new(false),
        }
    }
}

impl Signer for Signs {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        self.signed.store(true, Ordering::SeqCst);
        now(key.fitting(algorithm).map(|_| fake(&self.public, message)))
    }

    fn public(
        &self,
        _: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        now(Ok(self.public.clone()))
    }
}

fn private() -> PrivateKey {
    let pkcs8 = testing::base64(testing::ED_PKCS8);
    PrivateKey::from_pkcs8(Secret::named("AUTHORITY_KEY", pkcs8)).unwrap()
}

/// The certificate of the authority `subject`, of the key [`Signs`] signs
/// with, carrying `extensions`.
fn issuer(subject: &str, extensions: Vec<Vec<u8>>) -> Certificate {
    let public = Signs::new().public;
    Draft::new(subject, &public, subject)
        .with(extensions)
        .certificate(&public)
}

/// The constraints that permit `example.org` alone.
fn on_example_org() -> Vec<u8> {
    let subtree = sequence(&[&tlv(0x82, b"example.org")]);
    extension(NAME_CONSTRAINTS, true, &sequence(&[&tlv(0xa0, &subtree)]))
}

fn asked(name: &str) -> SelfSigned {
    let asked = SelfSigned::new([Named::dns(name).unwrap()]).unwrap();
    asked.holding(1_735_689_600, 2_000_000_000).unwrap()
}

#[test]
fn a_certificate_issued_is_the_authority_s_and_its_chain_holds() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let authority = issuer("ca", vec![authority(None), on_example_org()]);
    let issued = ready(Issuing::new(&authority, &key).unwrap().issue(
        &signer,
        &asked("db.example.org"),
        &certified,
    ))
    .unwrap();
    assert_eq!(issued.key(), &certified);
    assert_eq!(issued.issuer().der(), authority.subject().der());
    assert_eq!(issued.subject().text("2.5.4.3"), Some("db.example.org"));
    assert_eq!(issued.not_before(), 1_735_689_600);
    assert_eq!(issued.not_after(), 2_000_000_000);
    assert!(!issued.basic_constraints().unwrap().authority());
    let oids: Vec<&str> = issued.extensions().iter().map(Extension::oid).collect();
    assert_eq!(
        oids,
        [
            "2.5.29.19",
            "2.5.29.15",
            "2.5.29.37",
            "2.5.29.17",
            "2.5.29.14",
            "2.5.29.35"
        ]
    );
    assert_eq!(
        ready(Check::new(std::slice::from_ref(&authority), moment()).verify(&Fake, &[issued])),
        Ok(())
    );
}

#[test]
fn the_authority_s_key_is_named_by_its_own_identifier_or_by_one_derived() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let bits = signer.public.to_spki();
    let derived = crate::Hash::Sha256.digest(&bits[bits.len() - 32..])[..20].to_vec();
    let carried = |value: Vec<u8>| extension(SUBJECT_KEY_IDENTIFIER, false, &value);
    let mut serials = Vec::new();
    for (extensions, identifier) in [
        (vec![authority(None)], derived.clone()),
        (
            vec![authority(None), carried(tlv(0x04, b"its own"))],
            b"its own".to_vec(),
        ),
        (vec![authority(None), carried(tlv(0x04, &[]))], Vec::new()),
        (vec![authority(None), carried(tlv(0x05, b"a"))], derived),
    ] {
        let authority = issuer("ca", extensions);
        let issuing = Issuing::new(&authority, &key).unwrap();
        let issued = ready(issuing.issue(&signer, &asked("example.org"), &certified)).unwrap();
        let named = issued.extension("2.5.29.35").unwrap();
        assert!(!named.critical());
        assert_eq!(named.value(), sequence(&[&tlv(0x80, &identifier)]));
        serials.push(issued.serial().to_vec());
    }
    // The serial is taken over the identifier too, and over nothing else
    // that differs here.
    assert_ne!(serials[0], serials[1]);
    assert_eq!(serials[0], serials[3]);
}

#[test]
fn a_name_outside_the_authority_s_constraints_is_refused_before_anything_is_signed() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let authority = issuer("ca", vec![authority(None), on_example_org()]);
    let issuing = Issuing::new(&authority, &key).unwrap();
    let outside = ready(issuing.issue(&signer, &asked("example.net"), &certified));
    assert_eq!(outside, Err(MadeError::OutsideConstraints));

    // A subject is a name of attributes, which an excluded one of every
    // name leaves no room for.
    let nameless = extension(
        NAME_CONSTRAINTS,
        true,
        &sequence(&[&tlv(0xa1, &sequence(&[&tlv(0xa4, &sequence(&[]))]))]),
    );
    let authority = issuer("ca", vec![super::authority(None), nameless]);
    let issuing = Issuing::new(&authority, &key).unwrap();
    let outside = ready(issuing.issue(&signer, &asked("example.org"), &certified));
    assert_eq!(outside, Err(MadeError::OutsideConstraints));
    assert!(!signer.signed.load(Ordering::SeqCst));
}

#[test]
fn more_names_than_are_read_are_refused() {
    let (key, signer) = (private(), Signs::new());
    let authority = issuer("ca", vec![authority(None)]);
    let issuing = Issuing::new(&authority, &key).unwrap();
    let named =
        |count: usize| SelfSigned::new((0..count).map(|_| Named::dns("a").unwrap())).unwrap();
    let certified = super::key(9);
    let issue = |count| ready(issuing.issue(&signer, &named(count), &certified)).map(drop);
    assert_eq!(issue(MOST_NAMES), Ok(()));
    assert_eq!(
        issue(MOST_NAMES + 1),
        Err(MadeError::Unread(X509Error::TooLarge))
    );
}

#[test]
fn a_certificate_that_may_not_issue_is_no_authority() {
    let key = private();
    let usage = |bits: u8| extension(KEY_USAGE, true, &tlv(0x03, &[0, bits]));
    let refused = |certificate: &Certificate| Issuing::new(certificate, &key).map(drop);
    for extensions in [
        vec![],
        vec![extension(BASIC_CONSTRAINTS, true, &sequence(&[]))],
        vec![authority(None), usage(0x80)],
    ] {
        assert_eq!(
            refused(&issuer("ca", extensions)),
            Err(MadeError::NotAnAuthority)
        );
    }
    let public = Signs::new().public;
    let mut unnamed = Draft::new("ca", &public, "ca").with(vec![authority(None)]);
    unnamed.subject = sequence(&[]);
    assert_eq!(
        refused(&unnamed.certificate(&public)),
        Err(MadeError::NotAnAuthority)
    );
    assert_eq!(
        refused(&issuer("ca", vec![authority(None), usage(0x04)])),
        Ok(())
    );
    let unread = extension(NAME_CONSTRAINTS, false, &sequence(&[]));
    assert_eq!(
        refused(&issuer("ca", vec![authority(None), unread])),
        Err(MadeError::UnreadableConstraints)
    );
}

#[test]
fn a_key_that_is_not_the_authority_s_or_does_not_fit_issues_nothing() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let root = Authority::root("root", 1);
    let issuing = Issuing::new(&root.certificate, &key).unwrap();
    let unpaired = ready(issuing.issue(&signer, &asked("example.org"), &certified));
    assert_eq!(unpaired, Err(MadeError::Unpaired));

    let authority = issuer("ca", vec![authority(None)]);
    let issuing = Issuing::new(&authority, &key).unwrap();
    // The algorithm is the authority's key's, whatever key is certified.
    let ecdsa = asked("example.org").signed_under(Algorithm::EcdsaP256Sha256);
    assert_eq!(
        ready(issuing.issue(&signer, &ecdsa, &certified)),
        Err(MadeError::Algorithm)
    );
    let refused = ready(issuing.issue(&testing::Refusing, &asked("example.org"), &certified));
    assert_eq!(
        refused,
        Err(MadeError::Signing(CryptoError::Refused {
            name: Some("AUTHORITY_KEY".to_owned())
        }))
    );
    assert!(!signer.signed.load(Ordering::SeqCst));
}

#[test]
fn an_authority_shows_nothing_of_its_key() {
    let key = private();
    let authority = issuer("ca", vec![authority(None)]);
    let shown = format!("{:?}", Issuing::new(&authority, &key).unwrap());
    assert!(shown.contains("REDACTED"), "{shown}");
}
