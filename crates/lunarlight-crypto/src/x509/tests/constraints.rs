use super::*;

/// The constraints that permit the bases `permitted` and exclude the bases
/// `excluded`, each a general name as it is written.
fn written(permitted: &[Vec<u8>], excluded: &[Vec<u8>]) -> Vec<u8> {
    let list = |tag: u8, bases: &[Vec<u8>]| {
        let subtrees: Vec<u8> = bases.iter().flat_map(|base| tlv(0x30, base)).collect();
        if subtrees.is_empty() {
            Vec::new()
        } else {
            tlv(tag, &subtrees)
        }
    };
    sequence(&[&list(0xa0, permitted), &list(0xa1, excluded)])
}

/// A name of the relative names `parts`, each a list of the types and the
/// values it holds, each value as it is written.
fn named(parts: &[&[(&str, Vec<u8>)]]) -> Vec<u8> {
    let sets: Vec<u8> = parts
        .iter()
        .flat_map(|set| {
            let pairs: Vec<u8> = set
                .iter()
                .flat_map(|(typed, value)| sequence(&[&oid(typed), value]))
                .collect();
            tlv(0x31, &pairs)
        })
        .collect();
    tlv(0x30, &sets)
}

/// What holding the alternative names `names`, each as it is written, to
/// `constraints` answers, for an empty subject.
fn held(constraints: &[u8], names: &[Vec<u8>]) -> Result<(), ChainError> {
    let constraints = NameConstraints::read(constraints).unwrap();
    let names = AlternativeName::list(&tlv(0x30, &names.concat())).unwrap();
    let subject = Name::read(&[0x30, 0x00], &[]).unwrap();
    constraints.permits(&subject, &names)
}

/// Whether the name `tag` around `name` is within the subtree `tag` around
/// `base`, asked of it permitted, and of it excluded: what a permitted
/// subtree does not hold and an excluded one does is outside.
fn within(tag: u8, base: &[u8], name: &[u8]) -> (Option<bool>, Option<bool>) {
    let (base, name) = (tlv(tag, base), [tlv(tag, name)]);
    let permitted = match held(&written(std::slice::from_ref(&base), &[]), &name) {
        Ok(()) => Some(true),
        Err(ChainError::OutsideConstraints) => Some(false),
        Err(other) => {
            assert_eq!(other, ChainError::UncomparedName);
            None
        }
    };
    let excluded = match held(&written(&[], &[base]), &name) {
        Ok(()) => Some(false),
        Err(ChainError::OutsideConstraints) => Some(true),
        Err(other) => {
            assert_eq!(other, ChainError::UncomparedName);
            None
        }
    };
    (permitted, excluded)
}

const DNS: u8 = 0x82;
const EMAIL: u8 = 0x81;
const URI: u8 = 0x86;
const ADDRESS: u8 = 0x87;
const DIRECTORY: u8 = 0xa4;

/// Within, whether the subtree is permitted or excluded.
const IN: (Option<bool>, Option<bool>) = (Some(true), Some(true));
/// Outside either way.
const OUT: (Option<bool>, Option<bool>) = (Some(false), Some(false));
/// Not compared.
const UNTOLD: (Option<bool>, Option<bool>) = (None, None);
/// Neither permitted nor clear of being excluded.
const DOUBTED: (Option<bool>, Option<bool>) = (Some(false), Some(true));

#[test]
fn a_name_in_dns_is_within_a_name_it_is_or_is_below() {
    for (base, name, answer) in [
        ("example.org", "example.org", IN),
        ("example.org", "EXAMPLE.Org", IN),
        ("example.org", "a.b.example.org", IN),
        ("example.org", "*.example.org", IN),
        ("example.org", "badexample.org", OUT),
        ("example.org", "example.org.example.net", OUT),
        ("example.org", "org", OUT),
        ("example.org", "a.example.net", OUT),
        (".example.org", "example.org", OUT),
        (".example.org", "a.example.org", IN),
        (".example.org", "*.example.org", IN),
        (".example.org", "badexample.org", OUT),
        ("", "example.org", IN),
        // A wildcard is not within one of the names it stands for, and is
        // no way past that name's exclusion.
        ("db.example.org", "*.example.org", DOUBTED),
        ("DB.example.org", "*.EXAMPLE.org", DOUBTED),
        ("a.db.example.org", "*.example.org", OUT),
        ("db.example.org", "*.example.net", OUT),
        ("db.example.org", "web.example.org", OUT),
        ("localhost", "*.example.org", OUT),
        // What is no host's name is not compared.
        ("example.org", "a.example.org.", UNTOLD),
        ("example.org", "a..example.org", UNTOLD),
        ("example.org", "f*.example.org", UNTOLD),
        ("", "192.0.2.1", UNTOLD),
    ] {
        assert_eq!(
            within(DNS, base.as_bytes(), name.as_bytes()),
            answer,
            "{base:?} {name:?}"
        );
    }
}

#[test]
fn a_mailbox_is_within_itself_its_host_or_the_domain_of_its_host() {
    for (base, name, answer) in [
        ("ann@example.org", "ann@EXAMPLE.org", IN),
        ("ann@example.org", "Ann@example.org", OUT),
        ("ann@example.org", "ann@a.example.org", OUT),
        ("example.org", "ann@example.org", IN),
        ("example.org", "ann@a.example.org", OUT),
        (".example.org", "ann@a.example.org", IN),
        (".example.org", "ann@example.org", OUT),
        ("", "ann@example.org", IN),
        ("example.org", "\"ann\"@example.org", UNTOLD),
        ("example.org", "a@b@example.org", UNTOLD),
        ("example.org", "a\\b@example.org", UNTOLD),
        ("example.org", "@example.org", UNTOLD),
        ("example.org", "example.org", UNTOLD),
        ("example.org", "ann@example.org.", UNTOLD),
    ] {
        assert_eq!(
            within(EMAIL, base.as_bytes(), name.as_bytes()),
            answer,
            "{base:?} {name:?}"
        );
    }
}

#[test]
fn a_uri_is_within_the_host_it_names_or_the_domain_of_its_host() {
    for (base, name, answer) in [
        ("example.org", "https://example.org/a?b#c", IN),
        ("example.org", "https://EXAMPLE.org", IN),
        ("example.org", "https://example.org:8443/", IN),
        ("example.org", "https://ann:pw@example.org:8443/", IN),
        ("example.org", "svn+ssh://example.org?a", IN),
        ("example.org", "https://example.org#/x", IN),
        ("example.org", "https://a.example.org/", OUT),
        (".example.org", "https://a.example.org/", IN),
        (".example.org", "https://example.org/", OUT),
        ("", "https://example.net/", IN),
        ("example.org", "https://example.net/@example.org", OUT),
        // No authority, no host's name in it, or two readings of it.
        ("example.org", "urn:example:org", UNTOLD),
        ("example.org", "https:///example.org", UNTOLD),
        ("example.org", "://example.org", UNTOLD),
        ("example.org", "ht/tp://example.org", UNTOLD),
        ("example.org", "https://192.0.2.1/", UNTOLD),
        ("example.org", "https://[2001:db8::1]/", UNTOLD),
        ("example.org", "https://example.org:80a/", UNTOLD),
        ("example.org", "https://example.net\\@example.org/", UNTOLD),
        ("example.org", "https://a@example.net@example.org/", UNTOLD),
    ] {
        assert_eq!(
            within(URI, base.as_bytes(), name.as_bytes()),
            answer,
            "{base:?} {name:?}"
        );
    }
}

#[test]
fn an_address_is_within_a_network_of_its_own_family() {
    let ten = [10, 1, 0, 0, 255, 255, 0, 0];
    assert_eq!(within(ADDRESS, &ten, &[10, 1, 2, 3]), IN);
    assert_eq!(within(ADDRESS, &ten, &[10, 2, 2, 3]), OUT);
    // The bits of the base past its mask say nothing.
    let loose = [10, 1, 9, 9, 255, 255, 0, 0];
    assert_eq!(within(ADDRESS, &loose, &[10, 1, 2, 3]), IN);
    let split = [10, 0, 0, 0, 255, 0b1111_0000, 0, 0];
    assert_eq!(within(ADDRESS, &split, &[10, 15, 0, 1]), IN);
    assert_eq!(within(ADDRESS, &split, &[10, 16, 0, 1]), OUT);
    let every = [0; 8];
    assert_eq!(within(ADDRESS, &every, &[192, 0, 2, 1]), IN);
    // One address alone, and no address of the other family.
    let one = [192, 0, 2, 1, 255, 255, 255, 255];
    assert_eq!(within(ADDRESS, &one, &[192, 0, 2, 1]), IN);
    assert_eq!(within(ADDRESS, &one, &[192, 0, 2, 0]), OUT);
    assert_eq!(within(ADDRESS, &every, &[0; 16]), OUT);
    let six = [[0x20; 16], [0xff; 16]].concat();
    assert_eq!(within(ADDRESS, &six, &[0x20; 16]), IN);
    assert_eq!(within(ADDRESS, &six, &[0x20; 4]), OUT);
}

#[test]
fn a_name_of_attributes_is_within_one_it_starts_with() {
    let utf8 = |text: &str| tlv(0x0c, text.as_bytes());
    let printable = |text: &str| tlv(0x13, text.as_bytes());
    let bmp = |text: &str| {
        let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        tlv(0x1e, &units)
    };
    let (c, o, cn) = ("2.5.4.6", "2.5.4.10", "2.5.4.3");
    let nl = (c, printable("NL"));
    let base = named(&[&[nl.clone()], &[(o, utf8("Acme Works"))]]);
    let both = |first: (&'static str, Vec<u8>), second: (&'static str, Vec<u8>)| {
        named(&[&[nl.clone()], &[first, second]])
    };
    for (base, name, answer) in [
        (&base, base.clone(), IN),
        (
            &base,
            named(&[
                &[nl.clone()],
                &[(o, utf8("Acme Works"))],
                &[(cn, utf8("db"))],
            ]),
            IN,
        ),
        // The string type, the case and the count of spaces are no
        // difference.
        (
            &base,
            named(&[&[(c, utf8("nl"))], &[(o, printable(" ACME \t works "))]]),
            IN,
        ),
        (&base, named(&[&[nl.clone()]]), OUT),
        (
            &base,
            named(&[&[nl.clone()], &[(o, utf8("AcmeWorks"))]]),
            OUT,
        ),
        (
            &base,
            named(&[&[nl.clone()], &[(cn, utf8("Acme Works"))]]),
            OUT,
        ),
        (
            &base,
            named(&[&[(o, utf8("Acme Works"))], &[nl.clone()]]),
            OUT,
        ),
        // One relative name of two attributes is not two of one.
        (&base, named(&[&[nl.clone(), (o, utf8("Acme Works"))]]), OUT),
        (&base, both((o, utf8("Acme Works")), (cn, utf8("db"))), OUT),
        (
            &both((o, utf8("Acme Works")), (cn, utf8("db"))),
            base.clone(),
            OUT,
        ),
        (
            &both((o, utf8("Acme Works")), (cn, utf8("db"))),
            both((cn, utf8("DB")), (o, utf8("Acme Works"))),
            IN,
        ),
        // Text that is not read is within what it is written as alone, and
        // no way past an exclusion.
        (
            &base,
            named(&[&[nl.clone()], &[(o, bmp("Other"))]]),
            DOUBTED,
        ),
        (
            &named(&[&[(o, bmp("Acme"))]]),
            named(&[&[(o, bmp("Acme"))]]),
            IN,
        ),
        (
            &named(&[&[(o, bmp("Acme"))]]),
            named(&[&[(cn, bmp("Acme"))]]),
            OUT,
        ),
        (&named(&[]), base.clone(), IN),
    ] {
        assert_eq!(
            within(DIRECTORY, base, &name),
            answer,
            "{base:x?} {name:x?}"
        );
    }
}

#[test]
fn a_kind_that_is_not_compared_refuses_every_name_of_it_alone() {
    let other = [oid("1.2.3"), tlv(0xa0, &tlv(0x05, &[]))].concat();
    let kinds = [
        tlv(0xa0, &other),
        tlv(0xa3, &[]),
        tlv(0xa5, &[]),
        tlv(0x88, &[0x2a]),
    ];
    let host = tlv(DNS, b"example.org");
    for kind in &kinds {
        for constraints in [
            written(std::slice::from_ref(kind), &[]),
            written(&[], std::slice::from_ref(kind)),
        ] {
            let bears = |name: &Vec<u8>| held(&constraints, std::slice::from_ref(name));
            assert_eq!(bears(kind), Err(ChainError::UncomparedName), "{kind:x?}");
            assert_eq!(bears(&host), Ok(()), "{kind:x?}");
        }
    }
}

#[test]
fn a_name_is_within_one_permitted_subtree_and_no_excluded_one() {
    let dns = |name: &str| tlv(DNS, name.as_bytes());
    let constraints = written(
        &[dns("example.org"), dns("example.net"), dns("example.com")],
        &[dns("secret.example.org"), dns("other.example.org")],
    );
    let bears = |names: &[&str]| {
        let names: Vec<Vec<u8>> = names.iter().map(|name| dns(name)).collect();
        held(&constraints, &names)
    };
    for name in ["a.example.org", "example.net", "example.com"] {
        assert_eq!(bears(&[name]), Ok(()), "{name}");
    }
    for name in ["secret.example.org", "a.other.example.org", "example.edu"] {
        assert_eq!(
            bears(&[name]),
            Err(ChainError::OutsideConstraints),
            "{name}"
        );
        // Any one name outside refuses the certificate.
        assert_eq!(
            bears(&["example.net", name]),
            Err(ChainError::OutsideConstraints),
            "{name}"
        );
    }
    // The first refusal in the order of the names is the one answered.
    assert_eq!(
        bears(&["example.org.", "example.edu"]),
        Err(ChainError::UncomparedName)
    );
    assert_eq!(
        bears(&["example.edu", "example.org."]),
        Err(ChainError::OutsideConstraints)
    );
    // A kind nothing is said of is not constrained.
    let address = tlv(ADDRESS, &[192, 0, 2, 1]);
    assert_eq!(held(&constraints, &[address]), Ok(()));
}

#[test]
fn the_subject_and_the_mail_addresses_in_it_are_held_too() {
    let read = |der: &[u8]| Name::read(der, der::whole(der, Tag::SEQUENCE).unwrap()).unwrap();
    let organisation = |text: &str| ("2.5.4.10", tlv(0x0c, text.as_bytes()));
    let mail = |value: Vec<u8>| ("1.2.840.113549.1.9.1", value);
    let base = named(&[&[organisation("Acme")]]);
    let on_name = NameConstraints::read(&written(&[tlv(DIRECTORY, &base)], &[])).unwrap();
    assert_eq!(on_name.permits(&read(&base), &[]), Ok(()));
    let outside = read(&named(&[&[organisation("Other")]]));
    assert_eq!(
        on_name.permits(&outside, &[]),
        Err(ChainError::OutsideConstraints)
    );
    // An empty subject is no name.
    assert_eq!(on_name.permits(&read(&named(&[])), &[]), Ok(()));

    let on_mail = NameConstraints::read(&written(&[tlv(EMAIL, b"example.org")], &[])).unwrap();
    for (value, answer) in [
        (tlv(0x16, b"ann@example.org"), Ok(())),
        (
            tlv(0x16, b"ann@example.net"),
            Err(ChainError::OutsideConstraints),
        ),
        (tlv(0x1e, b"\0a"), Err(ChainError::UncomparedName)),
    ] {
        let subject = read(&named(&[&[organisation("Acme")], &[mail(value)]]));
        assert_eq!(on_mail.permits(&subject, &[]), answer);
    }
    assert_eq!(on_mail.permits(&outside, &[]), Ok(()));
}

#[test]
fn constraints_written_otherwise_are_refused() {
    let host = tlv(DNS, b"example.org");
    let subtree = sequence(&[&host]);
    let refused = [
        Vec::new(),
        tlv(0x31, &tlv(0xa0, &subtree)),
        // Neither list, an empty one, the two out of order, one twice, and
        // more after them.
        sequence(&[]),
        sequence(&[&tlv(0xa0, &[])]),
        sequence(&[&tlv(0xa0, &subtree), &tlv(0xa1, &[])]),
        sequence(&[&tlv(0xa1, &subtree), &tlv(0xa0, &subtree)]),
        sequence(&[&tlv(0xa0, &subtree), &tlv(0xa0, &subtree)]),
        sequence(&[&tlv(0xa0, &subtree), &tlv(0x05, &[])]),
        // A subtree that is none, of no base, and of a minimum or a maximum.
        sequence(&[&tlv(0xa0, &host)]),
        sequence(&[&tlv(0xa0, &sequence(&[]))]),
        sequence(&[&tlv(0xa0, &sequence(&[&host, &tlv(0x80, &[0])]))]),
        sequence(&[&tlv(0xa0, &sequence(&[&host, &tlv(0x81, &[1])]))]),
    ];
    let bases = [
        (0x89, b"a".to_vec()),
        (0x02, b"a".to_vec()),
        (0xa2, b"example.org".to_vec()),
        (DNS, b".".to_vec()),
        (DNS, b"..example.org".to_vec()),
        (DNS, b"*.example.org".to_vec()),
        (DNS, b"example.org.".to_vec()),
        (DNS, vec![0xff]),
        (DNS, b"ann@example.org".to_vec()),
        (EMAIL, b"@example.org".to_vec()),
        (EMAIL, b"ann@.example.org".to_vec()),
        (URI, b"https://example.org".to_vec()),
        (ADDRESS, vec![10, 0, 0, 0]),
        (ADDRESS, vec![10, 0, 0, 0, 0xff, 0, 0xff, 0]),
        (ADDRESS, vec![10, 0, 0, 0, 0xf5, 0, 0, 0]),
        (ADDRESS, vec![0; 16]),
        (DIRECTORY, tlv(0x0c, b"Acme")),
    ];
    let of_bases = bases.map(|(tag, body)| written(&[tlv(tag, &body)], &[]));
    for value in refused.into_iter().chain(of_bases) {
        assert_eq!(
            NameConstraints::read(&value),
            Err(X509Error::UnreadableConstraints),
            "{value:x?}"
        );
    }
    let short = tlv(DNS, b"a");
    let most = NameConstraints::read(&written(&vec![short.clone(); MOST_NAMES], &[]));
    assert!(most.is_ok());
    let past = NameConstraints::read(&written(&vec![short; MOST_NAMES + 1], &[]));
    assert_eq!(past, Err(X509Error::UnreadableConstraints));
}

/// The name constraints extension that permits the host `permitted`.
fn permitting(permitted: &str) -> Vec<u8> {
    let value = written(&[tlv(DNS, permitted.as_bytes())], &[]);
    extension(NAME_CONSTRAINTS, true, &value)
}

/// The alternative names extension of the host `name`.
fn made_out_to(name: &str) -> Vec<u8> {
    extension(
        SUBJECT_ALT_NAME,
        false,
        &sequence(&[&tlv(DNS, name.as_bytes())]),
    )
}

#[test]
fn each_authority_holds_what_is_below_it_to_its_names() {
    let root = Authority::root("root", 1);
    let between =
        |permitted: &str| root.below("between", 2, vec![authority(None), permitting(permitted)]);
    let own = |by: &Authority, name: &str| by.certify(vec![made_out_to(name)]);
    let upper = between("example.org");
    for (name, answer) in [
        ("db.example.org", Ok(())),
        ("db.example.net", Err(ChainError::OutsideConstraints)),
        ("db.example.org.", Err(ChainError::UncomparedName)),
    ] {
        let chain = [own(&upper, name), upper.certificate.clone()];
        assert_eq!(checked(&chain, &[&root]), answer, "{name}");
    }
    // The key's own certificate is held to an authority two above it, and
    // so is the authority between them, whose own names are asked too.
    let lower = upper.below(
        "lower",
        3,
        vec![authority(None), made_out_to("ca.example.org")],
    );
    let chain = |lower: &Authority, name: &str| {
        [
            own(lower, name),
            lower.certificate.clone(),
            upper.certificate.clone(),
        ]
    };
    assert_eq!(checked(&chain(&lower, "a.example.org"), &[&root]), Ok(()));
    assert_eq!(
        checked(&chain(&lower, "a.example.net"), &[&root]),
        Err(ChainError::OutsideConstraints)
    );
    let stray = upper.below(
        "lower",
        3,
        vec![authority(None), made_out_to("ca.example.net")],
    );
    assert_eq!(
        checked(&chain(&stray, "a.example.org"), &[&root]),
        Err(ChainError::OutsideConstraints)
    );
    // Issued under its own name, the same authority is not asked.
    let renewed = Draft::new("between", &key(3), "between")
        .with(vec![authority(None), made_out_to("ca.example.net")])
        .certificate(&upper.key);
    let renewed = Authority {
        name: "between".to_owned(),
        key: key(3),
        certificate: renewed,
    };
    assert_eq!(checked(&chain(&renewed, "a.example.org"), &[&root]), Ok(()));
    // The key's own is, though, whatever name it is issued under.
    let itself = Draft::new("between", &key(4), "between")
        .with(vec![made_out_to("a.example.net")])
        .certificate(&upper.key);
    assert_eq!(
        checked(&[itself, upper.certificate.clone()], &[&root]),
        Err(ChainError::OutsideConstraints)
    );
}

#[test]
fn a_root_holds_what_is_below_it_to_its_names_and_another_issue_of_it_may_not() {
    let plain = Authority::root("root", 1);
    let issue = |extensions: Vec<Vec<u8>>| Authority {
        name: "root".to_owned(),
        key: key(1),
        certificate: Draft::new("root", &key(1), "root")
            .with(extensions)
            .certificate(&key(1)),
    };
    let constrained = issue(vec![authority(None), permitting("example.org")]);
    let own = [plain.certify(vec![made_out_to("db.example.net")])];
    assert_eq!(
        checked(&own, &[&constrained]),
        Err(ChainError::OutsideConstraints)
    );
    assert_eq!(checked(&own, &[&constrained, &plain]), Ok(()));
    assert_eq!(checked(&own, &[&plain, &constrained]), Ok(()));
    // With the root at its end too, which is not held to its own names.
    let ended = [own[0].clone(), constrained.certificate.clone()];
    assert_eq!(
        checked(&ended, &[&constrained]),
        Err(ChainError::OutsideConstraints)
    );
    let permitted = [
        plain.certify(vec![made_out_to("db.example.org")]),
        constrained.certificate.clone(),
    ];
    assert_eq!(checked(&permitted, &[&constrained]), Ok(()));

    // Constraints that cannot be read let nothing through, and neither do
    // names that cannot, where there are constraints alone.
    let unread = issue(vec![
        authority(None),
        extension(NAME_CONSTRAINTS, false, &sequence(&[])),
    ]);
    assert_eq!(
        checked(&own, &[&unread]),
        Err(ChainError::UnreadableConstraints)
    );
    let nameless = [plain.certify(vec![extension(SUBJECT_ALT_NAME, false, &sequence(&[]))])];
    assert_eq!(checked(&nameless, &[&plain]), Ok(()));
    assert_eq!(
        checked(&nameless, &[&constrained]),
        Err(ChainError::UncomparedName)
    );
}

#[test]
fn a_key_s_own_certificate_constrains_nothing() {
    let root = Authority::root("root", 1);
    let own = root.certify(vec![
        extension(NAME_CONSTRAINTS, true, &[0x05, 0x00]),
        made_out_to("db.example.net"),
    ]);
    assert!(own.understood());
    assert_eq!(checked(&[own], &[&root]), Ok(()));
}
