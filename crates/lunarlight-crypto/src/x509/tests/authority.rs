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

/// The authority `asked` asks for, signed by [`Signs`]'s own key.
fn owned(asked: &SelfSignedAuthority) -> Result<Certificate, MadeError> {
    ready(asked.sign(&Signs::new(), &private()))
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

#[test]
fn an_authority_of_one_s_own_says_what_it_may_vouch_for() {
    let asked = SelfSignedAuthority::permitting("Home CA", ["home.example", "lan"]).unwrap();
    let made = owned(&asked.holding(1_735_689_600, 2_000_000_000).unwrap()).unwrap();
    assert_eq!(made.issuer(), made.subject());
    let attributes = made.subject().attributes();
    assert_eq!(attributes.len(), 1);
    assert_eq!(made.subject().text("2.5.4.3"), Some("Home CA"));
    assert_eq!(made.not_before(), 1_735_689_600);
    assert_eq!(made.not_after(), 2_000_000_000);
    let constraints = made.basic_constraints().unwrap();
    assert!(constraints.authority());
    assert_eq!(constraints.longest_path(), Some(0));
    assert!(made.may_sign_certificates());
    assert_eq!(made.purposes(), None);
    let written: Vec<(&str, bool)> = made
        .extensions()
        .iter()
        .map(|extension| (extension.oid(), extension.critical()))
        .collect();
    assert_eq!(
        written,
        [
            (BASIC_CONSTRAINTS, true),
            (KEY_USAGE, true),
            (NAME_CONSTRAINTS, true),
            (SUBJECT_KEY_IDENTIFIER, false)
        ]
    );
    let subtree = |name: &[u8]| sequence(&[&tlv(0x82, name)]);
    let permitted = [subtree(b"home.example"), subtree(b"lan")].concat();
    assert_eq!(
        made.extension(NAME_CONSTRAINTS).unwrap().value(),
        sequence(&[&tlv(0xa0, &permitted)])
    );
}

#[test]
fn an_authority_of_one_s_own_vouches_within_its_names_and_its_path_alone() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let asked_of = SelfSignedAuthority::permitting("Home CA", ["home.example"]).unwrap();
    let narrow = owned(&asked_of).unwrap();
    // The same name and key with no constraint, which issues what the narrow
    // one refuses to: what whoever took the key would.
    let wide = owned(&SelfSignedAuthority::of_any_name("Home CA").unwrap()).unwrap();
    assert_eq!(wide.name_constraints(), Ok(None));
    let issue = |authority: &Certificate, name: &str| {
        let issuing = Issuing::new(authority, &key).unwrap();
        ready(issuing.issue(&signer, &asked(name), &certified))
    };
    let chained = |own: &Certificate| {
        let roots = std::slice::from_ref(&narrow);
        ready(Check::new(roots, moment()).verify(&Fake, std::slice::from_ref(own)))
    };
    for within in ["home.example", "nas.home.example", "*.home.example"] {
        assert_eq!(
            chained(&issue(&narrow, within).unwrap()),
            Ok(()),
            "{within}"
        );
    }
    for outside in [
        "example",
        "nothome.example",
        "home.example.net",
        "*.example",
    ] {
        assert_eq!(
            issue(&narrow, outside),
            Err(MadeError::OutsideConstraints),
            "{outside}"
        );
        assert_eq!(
            chained(&issue(&wide, outside).unwrap()),
            Err(ChainError::OutsideConstraints),
            "{outside}"
        );
    }
    // A name in DNS is all it permits a part of: an address is another kind.
    let address = SelfSigned::new([Named::Address([192, 0, 2, 1].into())]).unwrap();
    let issuing = Issuing::new(&narrow, &key).unwrap();
    let addressed = ready(issuing.issue(&signer, &address, &certified)).unwrap();
    assert_eq!(chained(&addressed), Ok(()));
}

#[test]
fn an_authority_of_one_s_own_allows_the_path_it_is_given() {
    for (longest, written) in [
        (0, vec![0]),
        (1, vec![1]),
        (128, vec![0, 128]),
        (u32::MAX, vec![0, 0xff, 0xff, 0xff, 0xff]),
    ] {
        let asked = SelfSignedAuthority::of_any_name("CA").unwrap();
        let made = owned(&asked.with_path_length(longest)).unwrap();
        let constraints = made.basic_constraints().unwrap();
        assert_eq!(constraints.longest_path(), Some(longest));
        assert_eq!(
            made.extension(BASIC_CONSTRAINTS).unwrap().value(),
            sequence(&[&tlv(0x01, &[0xff]), &tlv(0x02, &written)])
        );
    }
}

#[test]
fn an_authority_that_could_not_be_what_it_says_is_not_made() {
    let permitting = |names: &[&str]| {
        SelfSignedAuthority::permitting("CA", names.iter().copied()).map(|asked| owned(&asked))
    };
    assert_eq!(permitting(&[]), Err(MadeError::UnreadableConstraints));
    for name in [
        "",
        ".home.example",
        "*.home.example",
        "home.example.",
        "192.0.2.1",
        "a b",
    ] {
        assert_eq!(
            permitting(&["home.example", name]),
            Err(MadeError::Name),
            "{name}"
        );
    }
    let most = permitting(&["a"; MOST_NAMES]).unwrap().unwrap();
    assert!(most.name_constraints().unwrap().is_some());
    assert_eq!(
        permitting(&vec!["a"; MOST_NAMES + 1]),
        Err(MadeError::UnreadableConstraints)
    );
    let long = "a".repeat(MOST_COMMON_NAME + 1);
    for name in ["", "a\nb", long.as_str()] {
        assert_eq!(
            SelfSignedAuthority::of_any_name(name),
            Err(MadeError::CommonName)
        );
        assert_eq!(
            SelfSignedAuthority::permitting(name, ["home.example"]),
            Err(MadeError::CommonName)
        );
    }
    let asked = || SelfSignedAuthority::of_any_name("CA").unwrap();
    assert_eq!(asked().holding(1, 0), Err(MadeError::Dates));
    assert_eq!(asked().holding(0, LAST_SECOND), Ok(asked()));
    let unfit = asked().signed_under(Algorithm::EcdsaP256Sha256);
    assert_eq!(owned(&unfit), Err(MadeError::Algorithm));
    let refused = ready(asked().sign(&testing::Refusing, &private()));
    assert!(matches!(refused, Err(MadeError::Signing(_))));
}
