use super::*;
use crate::testing::{NONE, SELF, hex};

mod named;

#[test]
fn an_attestation_object_is_its_format_statement_and_data() {
    let none = AttestationObject::read(&hex(NONE.attestation_object)).unwrap();
    assert_eq!(
        (none.format.as_str(), &none.statement[..]),
        ("none", &[0xa0][..])
    );
    assert_eq!(none.auth_data.len(), 164);
    let packed = AttestationObject::read(&hex(SELF.attestation_object)).unwrap();
    assert_eq!(packed.format, "packed");
    assert_eq!(&packed.statement[..1], [0xa2]);
    assert_eq!(
        AttestationObject::read(&[0xa0]).unwrap_err().reason(),
        Kind::AttestationObject
    );
    assert_eq!(
        AttestationObject::read(&[0x80]).unwrap_err().reason(),
        Kind::AttestationObject
    );
    // {"x": 0}: a member it does not name.
    assert_eq!(
        AttestationObject::read(&hex("a1617800"))
            .unwrap_err()
            .reason(),
        Kind::AttestationObject
    );
}

/// The statement `cbor` holds, read with the names `names`, or the kind
/// it is refused with.
fn statement(cbor: &str, names: &[&str]) -> Result<(), &'static str> {
    let bytes = hex(cbor);
    let document = Document::read(&bytes, Limits::new()).unwrap();
    Statement::read(&document.root(), names)
        .map(|_| ())
        .map_err(|error| error.kind())
}

#[test]
fn a_statement_s_members_are_each_its_format_s_and_of_its_type() {
    let every = ["ver", "alg", "x5c", "sig", "certInfo", "pubArea"];
    // {"alg": -7, "sig": h'00', "ver": "2.0", "x5c": [h'00', h'01'],
    //  "pubArea": h'', "certInfo": h''}
    let whole = "a663616c67266373696741006376657263322e3063783563824100410167707562\
                 41726561406863657274496e666f40";
    assert_eq!(statement(whole, &every), Ok(()));
    let bytes = hex(whole);
    let document = Document::read(&bytes, Limits::new()).unwrap();
    let read = Statement::read(&document.root(), &every).unwrap();
    assert_eq!(read.alg, Some(-7));
    assert_eq!(read.sig, Some(&[0][..]));
    assert_eq!(read.ver, Some("2.0"));
    let x5c = read.x5c.unwrap();
    assert_eq!((x5c.own, &x5c.above[..]), (&[0][..], &[&[1][..]][..]));
    assert_eq!(
        (read.cert_info, read.pub_area),
        (Some(&[][..]), Some(&[][..]))
    );
    // A member its format does not name.
    assert_eq!(statement(whole, &every[..5]), Err("attestation_statement"));
    // Each member of another type.
    for (name, value) in [
        ("63616c67", "4100"),
        ("63736967", "00"),
        ("63766572", "00"),
        ("63783563", "4100"),
        ("6863657274496e666f", "00"),
        ("6770756241726561", "00"),
    ] {
        assert_eq!(
            statement(&format!("a1{name}{value}"), &every),
            Err("attestation_statement"),
            "{name}"
        );
    }
    assert_eq!(statement("a1006100", &every), Err("attestation_statement"));
    assert_eq!(statement("80", &every), Err("attestation_statement"));
}

#[test]
fn a_chain_holds_one_to_ten_certificates_each_bytes() {
    let chain_of = |cbor: &str| {
        let bytes = hex(cbor);
        let document = Document::read(&bytes, Limits::new()).unwrap();
        chain(&document.root()).map(|x5c| 1 + x5c.above.len())
    };
    assert_eq!(chain_of("8140"), Some(1));
    assert_eq!(chain_of(&format!("8a{}", "40".repeat(10))), Some(10));
    assert_eq!(chain_of(&format!("8b{}", "40".repeat(11))), None);
    assert_eq!(chain_of("80"), None);
    assert_eq!(chain_of("8100"), None);
    assert_eq!(chain_of("824000"), None);
    assert_eq!(chain_of("40"), None);
}

#[test]
fn an_attestation_algorithm_fits_its_key_and_sha_1_only_where_a_tpm_signs() {
    let rsa = PublicKey::rsa(&[0xc5; 256], &[1, 0, 1]).unwrap();
    assert_eq!(
        signing_algorithm(-257, &rsa, false).unwrap(),
        Algorithm::RsaPkcs1Sha256
    );
    assert_eq!(
        signing_algorithm(-65535, &rsa, true).unwrap(),
        Algorithm::RsaPkcs1Sha1
    );
    for (alg, sha1) in [
        (-65535, false),
        (-7, true),
        (-999, true),
        (i128::from(i64::MAX) + 1, true),
    ] {
        assert_eq!(
            signing_algorithm(alg, &rsa, sha1).unwrap_err().kind(),
            "attestation_algorithm"
        );
    }
}

/// The passkey of section 16.2, which the statements here are about.
fn signed_key() -> CoseKey {
    PublicKey::from_cose(&crate::testing::hex(
        "a5010203262001215820afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61225820930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220",
    ))
    .unwrap()
}

/// What checking the statement `cbor` of `format` answers, for a relying
/// party with `more` in its configuration.
fn attested(format: Format, cbor: &str, more: &str) -> Result<Attestation, &'static str> {
    let key = signed_key();
    let signed = Signed {
        auth_data: &[],
        client_hash: &[],
        rp_id_hash: &[],
        id: &[],
        aaguid: &[0; 16],
        key: &key,
        algorithm: -7,
    };
    let party = crate::testing::party(more);
    crate::testing::run(checked(
        &crate::testing::verifier(),
        format,
        &hex(cbor),
        &signed,
        &party,
        crate::testing::now(),
    ))
    .map_err(|error| error.kind())
}

#[test]
fn a_statement_without_the_chain_or_the_signature_its_format_needs_is_refused() {
    for format in [Format::Apple, Format::FidoU2f] {
        assert_eq!(attested(format, "a0", ""), Err("attestation_statement"));
    }
}

#[test]
fn a_statement_that_is_no_cbor_is_refused_before_its_format_is_asked() {
    assert_eq!(
        attested(Format::None, "ff", ""),
        Err("attestation_statement")
    );
    assert_eq!(
        attested(Format::Compound, "ff", ""),
        Err("attestation_statement")
    );
}

/// `{"fmt": <name>, "attStmt": {}}`, in CBOR's hex, for a name shorter
/// than 24 bytes.
fn empty_of(name: &str) -> String {
    let head = 0x60 | u8::try_from(name.len()).unwrap();
    let named = lunarlight_testkit::vectors::hex(name.as_bytes());
    format!("a263666d74{head:02x}{named}6761747453746d74a0")
}

#[test]
fn a_compound_statement_is_two_to_four_statements_each_of_a_format_allowed() {
    let allowed = r#""formats":["none","packed","compound"]"#;
    let none = empty_of("none");
    let list = |count: usize, item: &str| {
        let head = 0x80 | u8::try_from(count).unwrap();
        format!("{head:02x}{}", item.repeat(count))
    };
    for count in [2, MOST_STATEMENTS] {
        assert_eq!(
            attested(Format::Compound, &list(count, &none), allowed),
            Ok(Attestation::None),
            "{count}"
        );
    }
    for count in [0, 1, MOST_STATEMENTS + 1] {
        assert_eq!(
            attested(Format::Compound, &list(count, &none), allowed),
            Err("attestation_statement"),
            "{count}"
        );
    }
    let refused = |second: &str| attested(Format::Compound, &format!("82{none}{second}"), allowed);
    for (second, kind) in [
        // Not a map, a map of no format, one with a member more, a format
        // that is no text, and a statement that is no map.
        ("a0".to_owned(), "attestation_statement"),
        ("80".to_owned(), "attestation_statement"),
        ("a16761747453746d74a0".to_owned(), "attestation_statement"),
        (
            "a363666d74646e6f6e656761747453746d74a061780a".to_owned(),
            "attestation_statement",
        ),
        (
            "a263666d74016761747453746d74a0".to_owned(),
            "attestation_statement",
        ),
        (
            "a263666d74646e6f6e656761747453746d7480".to_owned(),
            "attestation_statement",
        ),
        // A statement of a format of its own, of none read here, and of one
        // the relying party does not allow.
        (empty_of("compound"), "attestation_statement"),
        (empty_of("android-safetynet"), "unsupported_format"),
        (empty_of("apple"), "format_not_allowed"),
        // A statement of none that holds a member.
        (
            "a263666d74646e6f6e656761747453746d74a163736967f6".to_owned(),
            "attestation_statement",
        ),
    ] {
        assert_eq!(refused(&second), Err(kind), "{second}");
    }
    // Each is read and allowed before any is checked.
    let unread = format!(
        "83a263666d74646e6f6e656761747453746d74a163736967f6{none}{}",
        empty_of("tpm")
    );
    assert_eq!(
        attested(Format::Compound, &unread, allowed),
        Err("format_not_allowed")
    );
}

#[test]
fn an_attestation_s_strength_orders_what_it_vouches_for() {
    let order = [
        Attestation::None,
        Attestation::SelfSigned,
        Attestation::Uncertified,
        Attestation::CertifiedExpired,
        Attestation::Certified,
    ];
    for pair in order.windows(2) {
        assert!(pair[0].strength() < pair[1].strength(), "{pair:?}");
    }
}
