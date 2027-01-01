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
    let asked = SelfSignedAuthority::permitting("Home CA", ["home.example", "lan"], &[]).unwrap();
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
        sequence(&[
            &tlv(0xa0, &permitted),
            &tlv(0xa1, &[every(4), every(16)].concat())
        ])
    );
}

#[test]
fn an_authority_of_one_s_own_vouches_within_its_names_and_its_path_alone() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let asked_of = SelfSignedAuthority::permitting("Home CA", ["home.example"], &[]).unwrap();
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
}

/// The subtree of every address of `length` bytes.
fn every(length: usize) -> Vec<u8> {
    sequence(&[&tlv(0x87, &[0].repeat(length.saturating_mul(2)))])
}

/// The network `bits` of the address `address` writes.
fn network(address: &str, bits: u8) -> Result<Network, MadeError> {
    Network::new(address.parse().unwrap(), bits)
}

#[test]
fn an_authority_of_one_s_own_vouches_for_no_kind_it_was_not_given() {
    let (key, signer) = (private(), Signs::new());
    let certified = super::key(9);
    let wide = owned(&SelfSignedAuthority::of_any_name("Home CA").unwrap()).unwrap();
    let hosts: &[&str] = &["home.example"];
    let four = network("192.168.1.0", 24).unwrap();
    let six = network("fd00::", 8).unwrap();
    let alone = Network::of("203.0.113.7".parse().unwrap());
    // What each is given, and whether it vouches for a host, an address of
    // each network, one of neither, and the one address.
    for (hosts, networks, vouched) in [
        (hosts, vec![], [true, false, false, false, false, false]),
        (
            &[][..],
            vec![four],
            [false, true, false, false, false, false],
        ),
        (
            &[][..],
            vec![six],
            [false, false, true, false, false, false],
        ),
        (
            &[][..],
            vec![alone],
            [false, false, false, false, false, true],
        ),
        (
            hosts,
            vec![four, six],
            [true, true, true, false, false, false],
        ),
    ] {
        let asked =
            SelfSignedAuthority::permitting("Home CA", hosts.iter().copied(), &networks).unwrap();
        let narrow = [owned(&asked).unwrap()];
        let names = [
            Named::dns("nas.home.example").unwrap(),
            Named::Address("192.168.1.9".parse().unwrap()),
            Named::Address("fd12::1".parse().unwrap()),
            Named::Address("192.168.2.9".parse().unwrap()),
            Named::Address("2001:db8::1".parse().unwrap()),
            Named::Address("203.0.113.7".parse().unwrap()),
        ];
        for (name, vouched) in names.into_iter().zip(vouched) {
            let said = format!("{asked:?} {name:?}");
            let made_out = SelfSigned::new([name])
                .unwrap()
                .with_common_name("x")
                .unwrap();
            let issuing = Issuing::new(&wide, &key).unwrap();
            let forged = ready(issuing.issue(&signer, &made_out, &certified)).unwrap();
            let chained = ready(Check::new(&narrow, moment()).verify(&Fake, &[forged]));
            let expected = if vouched {
                Ok(())
            } else {
                Err(ChainError::OutsideConstraints)
            };
            assert_eq!(chained, expected, "{said}");
        }
    }
}

#[test]
fn what_an_authority_permits_and_excludes_is_written_as_rfc_5280_has_it() {
    let constraints = |hosts: &[&str], networks: &[Network]| {
        let asked = SelfSignedAuthority::permitting("CA", hosts.iter().copied(), networks).unwrap();
        let made = owned(&asked).unwrap();
        made.extension(NAME_CONSTRAINTS).unwrap().value().to_vec()
    };
    let four = network("192.168.0.0", 16).unwrap();
    let six = network("2001:db8::", 33).unwrap();
    let base = |written: &[u8]| sequence(&[&tlv(0x87, written)]);
    let written_four = base(&[192, 168, 0, 0, 255, 255, 0, 0]);
    let mut octets = [0; 32];
    octets[..4].copy_from_slice(&[0x20, 0x01, 0x0d, 0xb8]);
    octets[16..21].copy_from_slice(&[255, 255, 255, 255, 0x80]);
    let written_six = base(&octets);
    let no_host = sequence(&[&tlv(0x82, b"")]);
    let lists = |permitted: &[Vec<u8>], excluded: &[Vec<u8>]| {
        sequence(&[
            &tlv(0xa0, &permitted.concat()),
            &tlv(0xa1, &excluded.concat()),
        ])
    };
    assert_eq!(
        constraints(&[], &[four]),
        lists(
            std::slice::from_ref(&written_four),
            &[no_host.clone(), every(16)]
        )
    );
    assert_eq!(
        constraints(&[], &[six]),
        lists(
            std::slice::from_ref(&written_six),
            &[no_host.clone(), every(4)]
        )
    );
    assert_eq!(
        constraints(&[], &[six, four]),
        lists(&[written_six.clone(), written_four.clone()], &[no_host])
    );
    // Nothing is excluded where each kind is given some.
    let host = sequence(&[&tlv(0x82, b"lan")]);
    assert_eq!(
        constraints(&["lan"], &[four, six]),
        sequence(&[&tlv(0xa0, &[host, written_four, written_six].concat())])
    );
}

#[test]
fn a_network_is_an_address_and_its_first_bits() {
    for (address, bits) in [
        ("0.0.0.0", 0),
        ("128.0.0.0", 1),
        ("192.0.2.1", 32),
        ("::", 0),
        ("fd00::", 8),
        ("::1", 128),
    ] {
        assert!(network(address, bits).is_ok(), "{address}/{bits}");
    }
    for (address, bits) in [
        ("192.0.2.1", 31),
        ("192.168.1.0", 23),
        ("192.0.2.0", 33),
        ("192.0.2.0", 40),
        ("::1", 127),
        ("::", 129),
        ("::", 255),
        ("1.0.0.0", 0),
    ] {
        let refused = network(address, bits);
        assert_eq!(refused, Err(MadeError::Network), "{address}/{bits}");
    }
    for address in ["192.0.2.1", "2001:db8::1"] {
        let address: std::net::IpAddr = address.parse().unwrap();
        let bits = if address.is_ipv4() { 32 } else { 128 };
        assert_eq!(Network::new(address, bits), Ok(Network::of(address)));
    }
}

#[test]
fn an_authority_names_a_purpose_only_where_it_is_asked_to() {
    let asked = || SelfSignedAuthority::of_any_name("CA").unwrap();
    for (purposes, written) in [
        (&[][..], None),
        (&[Purpose::Server][..], Some(vec!["1.3.6.1.5.5.7.3.1"])),
        (&[Purpose::Client][..], Some(vec!["1.3.6.1.5.5.7.3.2"])),
        (
            &[Purpose::Client, Purpose::Server][..],
            Some(vec!["1.3.6.1.5.5.7.3.1", "1.3.6.1.5.5.7.3.2"]),
        ),
    ] {
        let made = owned(&asked().for_purposes(purposes)).unwrap();
        let held = made.purposes().map(<[String]>::to_vec);
        let expected: Option<Vec<String>> =
            written.map(|named| named.into_iter().map(str::to_owned).collect());
        assert_eq!(held, expected);
    }
    // The kit's own check reads none of them: a server's certificate is
    // taken below an authority for clients alone.
    let clients = [owned(&asked().for_purposes(&[Purpose::Client])).unwrap()];
    let key = private();
    let server = SelfSigned::new([Named::dns("a.example").unwrap()]).unwrap();
    let issuing = Issuing::new(&clients[0], &key).unwrap();
    let issued = ready(issuing.issue(&Signs::new(), &server, &super::key(9))).unwrap();
    let chained = ready(Check::new(&clients, moment()).verify(&Fake, &[issued]));
    assert_eq!(chained, Ok(()));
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
        SelfSignedAuthority::permitting("CA", names.iter().copied(), &[]).map(|asked| owned(&asked))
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
    // Hosts and networks are counted together.
    let many = vec![Network::of([192, 0, 2, 1].into()); MOST_NAMES + 1];
    let counted = |hosts: &[&str], networks: &[Network]| {
        SelfSignedAuthority::permitting("CA", hosts.iter().copied(), networks).map(drop)
    };
    assert_eq!(counted(&[], &many[..MOST_NAMES]), Ok(()));
    assert_eq!(counted(&["a"], &many[2..]), Ok(()));
    let past = Err(MadeError::UnreadableConstraints);
    assert_eq!(counted(&["a"], &many[1..]), past);
    assert_eq!(counted(&[], &many), past);
    assert_eq!(counted(&["a"], &many), past);
    let long = "a".repeat(MOST_COMMON_NAME + 1);
    for name in ["", "a\nb", long.as_str()] {
        assert_eq!(
            SelfSignedAuthority::of_any_name(name),
            Err(MadeError::CommonName)
        );
        assert_eq!(
            SelfSignedAuthority::permitting(name, ["home.example"], &[]),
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
