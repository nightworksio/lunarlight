use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::*;

/// What a list of the one general name `tag` around `body` reads as.
fn one(tag: u8, body: &[u8]) -> Result<AlternativeName, X509Error> {
    let mut read = AlternativeName::list(&sequence(&[&tlv(tag, body)]))?;
    assert_eq!(read.len(), 1);
    Ok(read.remove(0))
}

#[test]
fn each_kind_of_name_is_read_as_what_it_is() {
    let other = [oid("1.3.6.1.4.1.311.20.2.3"), tlv(0xa0, &tlv(0x0c, b"ann"))].concat();
    let six = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
    let registered = &oid("1.2.840.113549")[2..];
    let read = [
        (
            one(0xa0, &other),
            "other",
            AlternativeName::Other {
                oid: "1.3.6.1.4.1.311.20.2.3".to_owned(),
                value: tlv(0x0c, b"ann"),
            },
        ),
        (
            one(0x81, b"ann@example.org"),
            "email",
            AlternativeName::Email("ann@example.org".to_owned()),
        ),
        (
            one(0x82, b"*.example.org"),
            "dns",
            AlternativeName::Dns("*.example.org".to_owned()),
        ),
        (
            one(0xa3, &sequence(&[])),
            "x400",
            AlternativeName::X400(sequence(&[])),
        ),
        (
            one(0xa5, &tlv(0xa1, &tlv(0x0c, b"p"))),
            "edi_party",
            AlternativeName::EdiParty(tlv(0xa1, &tlv(0x0c, b"p"))),
        ),
        (
            one(0x86, b"spiffe://example.org/db"),
            "uri",
            AlternativeName::Uri("spiffe://example.org/db".to_owned()),
        ),
        (
            one(0x87, &[192, 0, 2, 1]),
            "address",
            AlternativeName::Address(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1))),
        ),
        (
            one(0x87, &six.octets()),
            "address",
            AlternativeName::Address(IpAddr::V6(six)),
        ),
        (
            one(0x88, registered),
            "registered",
            AlternativeName::Registered("1.2.840.113549".to_owned()),
        ),
    ];
    for (name, kind, expected) in read {
        let name = name.unwrap();
        assert_eq!(name.kind(), kind);
        assert_eq!(name, expected);
    }
    let directory = one(0xa4, &name("Ann")).unwrap();
    assert_eq!(directory.kind(), "directory");
    assert!(
        matches!(&directory, AlternativeName::Directory(name) if name.text("2.5.4.3") == Some("Ann"))
    );
}

#[test]
fn a_name_not_written_as_its_kind_is_is_refused_and_never_passed_over() {
    let typed = oid("1.2.3");
    let many: Vec<u8> = vec![sequence(&[&oid("2.5.4.3"), &tlv(0x0c, b"a")]); MOST_PARTS + 1]
        .iter()
        .flat_map(|pair| tlv(0x31, pair))
        .collect();
    let refused: [(u8, Vec<u8>); 23] = [
        // A tag of no kind, of another class, and of a kind written
        // constructed where it is not, or the other way about.
        (0x89, b"a".to_vec()),
        (0x02, b"a".to_vec()),
        (0x42, b"a".to_vec()),
        (0xa2, b"a".to_vec()),
        (0x84, name("Ann")),
        (0x80, [typed.clone(), tlv(0xa0, &tlv(0x05, &[]))].concat()),
        // No character, one that is not visible, and one past ASCII.
        (0x82, Vec::new()),
        (0x82, b"example.org\0.example.net".to_vec()),
        (0x82, b"example .org".to_vec()),
        (0x82, b"example.org\x7f".to_vec()),
        (0x81, "ann@caf\u{e9}.example".as_bytes().to_vec()),
        (0x86, b"https://example.org/\n".to_vec()),
        // An address of a length no address has.
        (0x87, vec![192, 0, 2]),
        (0x87, vec![0; 8]),
        (0x87, Vec::new()),
        // An identifier that is none, and a type with no value, two, or one
        // that is no DER.
        (0x88, vec![0x80]),
        (0xa0, typed.clone()),
        (0xa0, [typed.clone(), tlv(0xa0, &[])].concat()),
        (0xa0, [typed.clone(), tlv(0xa0, &[5, 0, 5, 0])].concat()),
        (
            0xa0,
            [typed, tlv(0xa0, &tlv(0x05, &[])), tlv(0x05, &[])].concat(),
        ),
        // A name of attributes that is none, that is followed by more, and
        // that holds more than a name is read with.
        (0xa4, tlv(0x0c, b"Ann")),
        (0xa4, [name("Ann"), name("Ann")].concat()),
        (0xa4, sequence(&[&many])),
    ];
    for (tag, body) in refused {
        assert_eq!(
            one(tag, &body),
            Err(X509Error::UnreadableName),
            "{tag:x} {body:x?}"
        );
        // One name after a good one refuses them both.
        let list = sequence(&[&tlv(0x82, b"example.org"), &tlv(tag, &body)]);
        assert_eq!(
            AlternativeName::list(&list),
            Err(X509Error::UnreadableName),
            "{tag:x}"
        );
    }
    let fewer = &many[..many.len() / (MOST_PARTS + 1) * MOST_PARTS];
    assert!(one(0xa4, &sequence(&[fewer])).is_ok());
}

#[test]
fn a_list_is_one_sequence_of_one_to_the_most_names() {
    let short = tlv(0x82, b"a");
    for malformed in [
        Vec::new(),
        sequence(&[]),
        tlv(0x31, &short),
        [sequence(&[&short]), vec![0]].concat(),
        sequence(&[&[0x82, 0x05, b'a']]),
    ] {
        assert_eq!(
            AlternativeName::list(&malformed),
            Err(X509Error::Malformed),
            "{malformed:x?}"
        );
    }
    let most = sequence(&[&short.repeat(MOST_NAMES)]);
    assert_eq!(AlternativeName::list(&most).unwrap().len(), MOST_NAMES);
    let past = sequence(&[&short.repeat(MOST_NAMES + 1)]);
    assert_eq!(AlternativeName::list(&past), Err(X509Error::TooLarge));
}

#[test]
fn a_certificate_answers_its_names_and_is_read_whatever_they_are() {
    let root = Authority::root("root", 1);
    assert_eq!(root.certificate.alternative_names(), Ok(Vec::new()));
    let named = |value: &[u8]| root.certify(vec![extension("2.5.29.17", false, value)]);
    assert_eq!(
        named(&sequence(&[
            &tlv(0x82, b"b.example"),
            &tlv(0x82, b"a.example")
        ]))
        .alternative_names(),
        Ok(vec![
            AlternativeName::Dns("b.example".to_owned()),
            AlternativeName::Dns("a.example".to_owned()),
        ])
    );
    assert_eq!(
        named(&sequence(&[&tlv(0x82, b"")])).alternative_names(),
        Err(X509Error::UnreadableName)
    );
}
