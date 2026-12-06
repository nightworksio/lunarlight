use super::*;

/// `body` between a `BEGIN` line of `begin` and an `END` line of `end`.
fn armoured(begin: &str, body: &str, end: &str) -> String {
    format!("-----BEGIN {begin}-----\n{body}\n-----END {end}-----\n")
}

/// The DER of `text`, where it is one block labelled `label`.
fn read(text: &str, label: &str) -> Option<Vec<u8>> {
    unarmour(text)
        .filter(|(found, _)| *found == label)
        .map(|(_, der)| der.to_vec())
}

#[test]
fn a_block_is_armoured_a_line_of_sixty_four_characters_at_a_time_and_read_back() {
    let der: Vec<u8> = (0..=99).collect();
    let block = armour(&der, PRIVATE_KEY);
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
        let block = armour(&der, PUBLIC_KEY);
        assert_eq!(block.capacity(), block.len(), "{length}");
        assert_eq!(read(&block, PUBLIC_KEY), Some(der), "{length}");
    }
    assert_eq!(
        *armour(&[], RSA_PUBLIC_KEY),
        "-----BEGIN RSA PUBLIC KEY-----\n-----END RSA PUBLIC KEY-----\n"
    );
}

#[test]
fn one_block_is_read_with_its_label_and_nothing_else() {
    let block = armoured(PRIVATE_KEY, " AAEC\nAw==", PRIVATE_KEY);
    assert_eq!(
        unarmour(&block).map(|(label, der)| (label, der.to_vec())),
        Some((PRIVATE_KEY, vec![0, 1, 2, 3]))
    );
    assert_eq!(
        unarmour(&format!("  \n{block}\n\n")).map(|(label, _)| label),
        Some(PRIVATE_KEY)
    );
    assert_eq!(unarmour("AAEC"), None);
    assert_eq!(unarmour(&format!("{block}{block}")), None, "two blocks");
    assert_eq!(unarmour(&format!("text\n{block}")), None, "text before");
    assert_eq!(unarmour(&format!("{block}text")), None, "text after");
    assert_eq!(unarmour(&armoured(PRIVATE_KEY, "AAEC", PUBLIC_KEY)), None);
    assert_eq!(
        unarmour(&armoured(PRIVATE_KEY, "not base64!", PRIVATE_KEY)),
        None
    );
    assert_eq!(unarmour("-----BEGIN PRIVATE KEY"), None);
    assert_eq!(unarmour("-----BEGIN A-----\nAAEC\n-----END A----"), None);
    assert_eq!(unarmour("-----BEGIN A-----\nAAEC\n-----FIN A-----"), None);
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
    assert_eq!(unarmour(&block), None);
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
}

#[test]
fn a_body_is_decoded_into_one_buffer_that_never_grows() {
    let (_, held) = unarmour(&armoured(PRIVATE_KEY, "AAECAAECAAEC", PRIVATE_KEY)).unwrap();
    assert_eq!((held.len(), held.capacity()), (9, 9));
}
