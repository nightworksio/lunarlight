use super::*;

/// `body` between a `BEGIN` line of `begin` and an `END` line of `end`.
fn armoured(begin: &str, body: &str, end: &str) -> String {
    format!("-----BEGIN {begin}-----\n{body}\n-----END {end}-----\n")
}

/// The DER of `text`, where it is one block labelled `label`.
fn read(text: &str, label: &str) -> Option<Vec<u8>> {
    unarmour_held(text)
        .filter(|(found, _)| *found == label)
        .map(|(_, der)| der.to_vec())
}

#[test]
fn a_block_is_armoured_a_line_of_sixty_four_characters_at_a_time_and_read_back() {
    let der: Vec<u8> = (0..=99).collect();
    let block = armour_held(&der, PRIVATE_KEY);
    assert_eq!(
        block.capacity(),
        block.len(),
        "no room left over to grow into"
    );
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(
        lines.first(),
        Some(&format!("-----BEGIN {PRIVATE_KEY}-----").as_str())
    );
    assert_eq!(
        lines.last(),
        Some(&format!("-----END {PRIVATE_KEY}-----").as_str())
    );
    assert_eq!(
        lines[1..lines.len() - 1]
            .iter()
            .map(|line| line.len())
            .collect::<Vec<_>>(),
        [64, 64, 8]
    );
    assert!(block.ends_with("-----\n"));
    assert_eq!(read(&block, PRIVATE_KEY), Some(der));
}

#[test]
fn a_block_of_whole_lines_and_an_empty_one_are_armoured_to_size() {
    for length in [0, 1, 2, 3, 47, 48, 49, 96] {
        let der = vec![0xa5; length];
        let block = armour_held(&der, PUBLIC_KEY);
        assert_eq!(block.capacity(), block.len(), "{length}");
        assert_eq!(read(&block, PUBLIC_KEY), Some(der), "{length}");
    }
    assert_eq!(
        *armour_held(&[], RSA_PUBLIC_KEY),
        "-----BEGIN RSA PUBLIC KEY-----\n-----END RSA PUBLIC KEY-----\n"
    );
}

#[test]
fn one_block_is_read_with_its_label_and_nothing_else() {
    let block = armoured(PRIVATE_KEY, " AAEC\nAw==", PRIVATE_KEY);
    assert_eq!(
        unarmour_held(&block).map(|(label, der)| (label, der.to_vec())),
        Some((PRIVATE_KEY, vec![0, 1, 2, 3]))
    );
    assert_eq!(
        unarmour_held(&format!("  \n{block}\n\n")).map(|(label, _)| label),
        Some(PRIVATE_KEY)
    );
    assert_eq!(unarmour_held("AAEC"), None);
    assert_eq!(
        unarmour_held(&format!("{block}{block}")),
        None,
        "two blocks"
    );
    assert_eq!(
        unarmour_held(&format!("text\n{block}")),
        None,
        "text before"
    );
    assert_eq!(unarmour_held(&format!("{block}text")), None, "text after");
    assert_eq!(
        unarmour_held(&armoured(PRIVATE_KEY, "AAEC", PUBLIC_KEY)),
        None
    );
    assert_eq!(
        unarmour_held(&armoured(PRIVATE_KEY, "not base64!", PRIVATE_KEY)),
        None
    );
    assert_eq!(unarmour_held("-----BEGIN PRIVATE KEY"), None);
    assert_eq!(
        unarmour_held("-----BEGIN A-----\nAAEC\n-----END A----"),
        None
    );
    assert_eq!(
        unarmour_held("-----BEGIN A-----\nAAEC\n-----FIN A-----"),
        None
    );
}

#[test]
fn a_label_is_whatever_both_lines_name() {
    let block = armoured("X-509 THING", "AAEC", "X-509 THING");
    assert_eq!(read(&block, "X-509 THING"), Some(vec![0, 1, 2]));
}

#[test]
fn an_encrypted_key_s_headers_are_refused() {
    let block = armoured(
        RSA_PRIVATE_KEY,
        "Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00\n\nAAEC",
        RSA_PRIVATE_KEY,
    );
    assert_eq!(unarmour_held(&block), None);
}

#[test]
fn a_body_is_read_across_any_whitespace_and_ends_at_its_padding() {
    let read = |body: &str| read(&armoured(PRIVATE_KEY, body, PRIVATE_KEY), PRIVATE_KEY);
    assert_eq!(read("AA\tE C\r\nAAEC"), Some(vec![0, 1, 2, 0, 1, 2]));
    assert_eq!(read(""), Some(vec![]));
    assert_eq!(read("AAE="), Some(vec![0, 1]));
    assert_eq!(read("Aw==AAEC"), None, "more after the padding");
    assert_eq!(read("AAECAw"), None, "a quad left unfinished");
    assert_eq!(read("AAE"), None);
    assert_eq!(read("AAF="), None, "bits after the last byte");
    assert_eq!(read("AA\u{e9}"), None, "a letter that is no base64");
    assert_eq!(read("AAA\u{e9}AAA"), None, "a letter cut in two by a quad");
    assert_eq!(read("AA-_"), None, "the alphabet of a URL");
}

#[test]
fn a_body_is_decoded_into_one_buffer_that_never_grows() {
    let (_, held) = unarmour_held(&armoured(PRIVATE_KEY, "AAECAAECAAEC", PRIVATE_KEY)).unwrap();
    assert_eq!((held.len(), held.capacity()), (9, 9));
}

#[test]
fn a_public_block_is_written_and_read_back_with_its_label() {
    let der: Vec<u8> = (0..=70).collect();
    let block = super::armour("CERTIFICATE", &der).unwrap();
    assert!(block.starts_with("-----BEGIN CERTIFICATE-----\n"));
    assert!(block.ends_with("-----END CERTIFICATE-----\n"));
    let read = super::unarmour(&format!("\n{block}  ")).unwrap();
    assert_eq!(read.label(), "CERTIFICATE");
    assert_eq!(read.der(), der);
    assert_eq!(read.clone().into_der(), der);
    let empty = super::armour("", &[]).unwrap();
    assert_eq!(empty, "-----BEGIN -----\n-----END -----\n");
    assert_eq!(super::unarmour(&empty).unwrap().label(), "");
}

#[test]
fn a_private_key_is_neither_written_nor_read_as_a_plain_block() {
    for label in [
        PRIVATE_KEY,
        RSA_PRIVATE_KEY,
        EC_PRIVATE_KEY,
        "ENCRYPTED PRIVATE KEY",
        "OPENSSH PRIVATE KEY",
        "PGP PRIVATE KEY BLOCK",
    ] {
        assert_eq!(super::armour(label, b"\x01"), Err(PemError::Private));
        let block = armoured(label, "AQ==", label);
        assert_eq!(super::unarmour(&block), Err(PemError::Private), "{label}");
    }
    // A public key's block of OpenPGP is public.
    let public = super::armour("PGP PUBLIC KEY BLOCK", b"\x01").unwrap();
    assert_eq!(super::unarmour(&public).unwrap().der(), b"\x01");
    // Refused before the body is read, whatever it holds.
    let broken = armoured(PRIVATE_KEY, "not base64!", PRIVATE_KEY);
    assert_eq!(super::unarmour(&broken), Err(PemError::Private));
}

/// A key of any kind, read by nothing here, as a caller made it.
#[test]
fn a_private_key_s_block_is_written_into_a_secret_named_as_its_der_is() {
    let der: Vec<u8> = (0..=99).collect();
    let block = armour_private(&Secret::named("SIGNING_KEY", der.clone()));
    assert_eq!(block.name(), Some("SIGNING_KEY"));
    assert_eq!(format!("{block:?}"), "[REDACTED:SIGNING_KEY]");
    assert_eq!(block.expose().capacity(), block.expose().len());
    assert_eq!(*block.expose(), *armour_held(&der, PRIVATE_KEY));
    assert_eq!(read(block.expose(), PRIVATE_KEY), Some(der));
    let unnamed = armour_private(&Secret::new(Vec::new()));
    assert_eq!(unnamed.name(), None);
    assert_eq!(
        *unnamed.expose(),
        "-----BEGIN PRIVATE KEY-----\n-----END PRIVATE KEY-----\n"
    );
}

#[test]
fn a_label_is_one_rfc_7468_allows() {
    for label in [
        "X509 CRL",
        "CERTIFICATE REQUEST",
        "A-B",
        "a!~",
        "PUBLIC KEY",
    ] {
        assert!(super::armour(label, b"\x01").is_ok(), "{label}");
    }
    for label in [
        " A", "A ", "A  B", "A- B", "-A", "A-", "A\tB", "\u{e9}", "A\u{7f}",
    ] {
        assert_eq!(
            super::armour(label, b"\x01"),
            Err(PemError::Label),
            "{label:?}"
        );
        let block = format!("-----BEGIN {label}-----\nAQ==\n-----END {label}-----\n");
        let read = super::unarmour(&block);
        assert!(
            matches!(read, Err(PemError::Label | PemError::Armour)),
            "{label:?}: {read:?}"
        );
    }
}

#[test]
fn text_that_is_not_one_block_is_not_armour() {
    let block = super::armour("CERTIFICATE", b"\x01\x02").unwrap();
    for text in [
        "AAEC".to_owned(),
        format!("{block}{block}"),
        format!("text\n{block}"),
        armoured("CERTIFICATE", "not base64!", "CERTIFICATE"),
        armoured("CERTIFICATE", "AQ==", "PUBLIC KEY"),
    ] {
        assert_eq!(super::unarmour(&text), Err(PemError::Armour), "{text}");
    }
}

#[test]
fn each_refusal_has_its_name_and_a_sentence() {
    for (error, kind) in [
        (PemError::Armour, "armour"),
        (PemError::Label, "label"),
        (PemError::Private, "private"),
    ] {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().starts_with("the "), "{error}");
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("crypto.pem.{kind}")
        );
    }
}
