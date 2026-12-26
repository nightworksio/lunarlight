use super::*;

/// A cipher, the bytes of its key and what it seals, in hex.
type Sealed = (Cipher, u8, &'static str);

const SEALED: [Sealed; 6] = [
    (Cipher::Aes, 16, "2fc4914dcddef28ae62c52c0e56e883f"),
    (Cipher::Aes, 24, "fcbe7c2f2fbada93a9812c0f8b05a369"),
    (Cipher::Aes, 32, "e1686445a6f875f63bff3ad28d40a6a6"),
    (Cipher::TripleDes, 24, "49723125a937a835aaf0dcca40bb0159"),
    (Cipher::Rc2, 16, "7dd2f726a231a27b889ab5a3c88d3726"),
    (Cipher::Rc2, 5, "6ca9fdcc903f514b34a1f9e8c51a011e"),
];

/// Blocks sealed with their padding written by hand, and how many bytes
/// each holds before it, where it is whole: of one byte, of two that are
/// one, of two, of a one after a two, of none, of more than a block, of a
/// whole block, of three after another byte, and of a block and one.
const PADDED: [(&str, Option<usize>); 9] = [
    ("8763551f1c85e341b8aac83fce95a1b8", Some(15)),
    ("0d6cc274b68c87b0039599ddde8368da", None),
    ("354d18e4a32711793002660eb545d428", Some(14)),
    ("752388b1934b08df4d4203e9d6a6880d", None),
    ("d6fbbbe1a749bda05201040b4cbae802", None),
    ("18f398a700c1ff2546c3d7f4564ef94c", None),
    ("0143db63ee66b0cdff9f69917680151e", Some(0)),
    ("b5e4af904bef21c60de453184ca2e5da", Some(13)),
    (
        "18f398a700c1ff2546c3d7f4564ef94cb1b47a1914a5c99e20c2366645b55f7d",
        None,
    ),
];

/// The bytes `text` writes in hex.
fn hex(text: &str) -> Vec<u8> {
    lunarlight_testkit::vectors::unhex(text).unwrap()
}

/// `00` to the byte below `length`.
fn counted(length: u8) -> Vec<u8> {
    (0..length).collect()
}

#[test]
fn each_cipher_opens_what_openssl_seals() {
    // What `openssl enc -<cipher> -K <00 01 …> -iv <00 01 …>` answers of
    // `a value sealed`, the old ones with `-provider legacy`.
    for (cipher, length, sealed) in SEALED {
        let iv = counted(if cipher == Cipher::Aes { 16 } else { 8 });
        let opened = cipher.opened(&counted(length), &iv, &hex(sealed));
        assert_eq!(
            opened.as_deref().map(Vec::as_slice),
            Some(b"a value sealed".as_slice()),
            "{cipher:?} {length}"
        );
        // Another key, an IV of another length and a value cut short open
        // nothing.
        let mut other = counted(length);
        other[0] ^= 0xff;
        assert_eq!(cipher.opened(&other, &iv, &hex(sealed)), None, "{length}");
        assert_eq!(
            cipher.opened(&counted(length), &iv[1..], &hex(sealed)),
            None
        );
        let short = &hex(sealed)[1..];
        assert_eq!(cipher.opened(&counted(length), &iv, short), None);
        assert_eq!(cipher.opened(&counted(length), &iv, &[]), None);
    }
    for (cipher, length) in [(Cipher::Aes, 17), (Cipher::TripleDes, 16), (Cipher::Rc2, 0)] {
        let iv = counted(if cipher == Cipher::Aes { 16 } else { 8 });
        assert_eq!(cipher.opened(&counted(length), &iv, &[0; 16]), None);
    }
}

#[test]
fn a_padding_that_is_not_whole_opens_nothing() {
    // What `openssl enc -aes-128-cbc -nopad -K 00… -iv 00…` answers of a
    // block that ends in each padding.
    for (sealed, held) in PADDED {
        let opened = Cipher::Aes.opened(&[0; 16], &[0; 16], &hex(sealed));
        assert_eq!(opened.as_deref().map(Vec::len), held, "{sealed}");
    }
}
