use super::*;

/// The test vectors of RFC 4648, section 10.
const RFC4648: [(&str, &str); 7] = [
    ("", ""),
    ("f", "66"),
    ("fo", "666F"),
    ("foo", "666F6F"),
    ("foob", "666F6F62"),
    ("fooba", "666F6F6261"),
    ("foobar", "666F6F626172"),
];

#[test]
fn rfc_4648_s_examples_are_written_and_read() {
    for (bytes, hex) in RFC4648 {
        let lower = hex.to_ascii_lowercase();
        assert_eq!(encode_hex(bytes.as_bytes()), lower);
        assert_eq!(encode_hex_upper(bytes.as_bytes()), hex);
        assert_eq!(decode_hex(hex).as_deref(), Some(bytes.as_bytes()));
        assert_eq!(decode_hex(&lower).as_deref(), Some(bytes.as_bytes()));
        assert_eq!(decode_hex_lower(&lower).as_deref(), Some(bytes.as_bytes()));
    }
}

#[test]
fn hex_is_read_as_pairs_of_digits_alone() {
    assert_eq!(decode_hex("aBcD"), Some(vec![0xab, 0xcd]));
    assert_eq!(decode_hex("00ff"), Some(vec![0x00, 0xff]));
    for text in ["abc", "zz", "66 6f", "0x66", "6g", " 66", "66\n", "é6"] {
        assert_eq!(decode_hex(text), None, "{text:?}");
        assert_eq!(decode_hex_lower(text), None, "{text:?}");
    }
}

#[test]
fn hex_is_written_in_the_case_it_is_asked_in() {
    assert_eq!(encode_hex(&[0xab, 0xcd, 0x00, 0x0f]), "abcd000f");
    assert_eq!(encode_hex_upper(&[0xab, 0xcd, 0x00, 0x0f]), "ABCD000F");
}

#[test]
fn the_lower_case_reader_refuses_a_digit_in_upper_case() {
    assert_eq!(
        decode_hex_lower("abcd000f"),
        Some(vec![0xab, 0xcd, 0, 0x0f])
    );
    for text in ["ABCD", "aBcd", "abcD", "0F"] {
        assert_eq!(decode_hex_lower(text), None, "{text}");
        assert!(decode_hex(text).is_some(), "{text}");
    }
}

#[test]
fn lower_case_hex_is_read_into_a_buffer_it_fits_in() {
    let mut room = [0xaa; 4];
    assert_eq!(decode_hex_lower_into("00ff7f", &mut room), Some(3));
    assert_eq!(room, [0x00, 0xff, 0x7f, 0xaa]);
    assert_eq!(decode_hex_lower_into("01020304", &mut room), Some(4));
    assert_eq!(room, [1, 2, 3, 4]);
    assert_eq!(decode_hex_lower_into("", &mut room), Some(0));
    assert_eq!(decode_hex_lower_into("", &mut []), Some(0));
    for text in ["0102030405", "012", "01 2", "0A", "zz"] {
        assert_eq!(decode_hex_lower_into(text, &mut room), None, "{text:?}");
    }
}

#[test]
fn a_digit_has_its_value_in_either_case() {
    for (value, (lower, upper)) in
        (0..16).zip("0123456789abcdef".bytes().zip("0123456789ABCDEF".bytes()))
    {
        assert_eq!(hex_digit(lower), Some(value));
        assert_eq!(hex_digit(upper), Some(value));
    }
    for other in [b'g', b'G', b'/', b':', b'@', b'`', b' ', 0x00, 0xff] {
        assert_eq!(hex_digit(other), None, "{other}");
    }
}
