use super::*;

/// The test vectors of RFC 4648, section 10.
const RFC4648: [(&str, &str); 7] = [
    ("", ""),
    ("f", "Zg=="),
    ("fo", "Zm8="),
    ("foo", "Zm9v"),
    ("foob", "Zm9vYg=="),
    ("fooba", "Zm9vYmE="),
    ("foobar", "Zm9vYmFy"),
];

#[test]
fn rfc_4648_s_examples_are_written_and_read() {
    for (bytes, base64) in RFC4648 {
        assert_eq!(encode_base64(bytes.as_bytes()), base64);
        assert_eq!(decode_base64(base64).as_deref(), Some(bytes.as_bytes()));
        let unpadded = base64.trim_end_matches('=');
        assert_eq!(encode_base64_unpadded(bytes.as_bytes()), unpadded);
        assert_eq!(
            decode_base64_unpadded(unpadded).as_deref(),
            Some(bytes.as_bytes())
        );
        assert_eq!(encode_base64url(bytes.as_bytes()), unpadded);
        assert_eq!(encode_base64url_padded(bytes.as_bytes()), base64);
        assert_eq!(
            decode_base64url_padded(base64).as_deref(),
            Some(bytes.as_bytes())
        );
    }
}

#[test]
fn base64_is_written_in_the_standard_alphabet() {
    assert_eq!(encode_base64(&[0xfb, 0xff]), "+/8=");
    assert_eq!(decode_base64("+/8="), Some(vec![0xfb, 0xff]));
    assert_eq!(encode_base64_unpadded(&[0xfb, 0xff]), "+/8");
    assert_eq!(decode_base64_unpadded("+/8"), Some(vec![0xfb, 0xff]));
}

#[test]
fn base64_is_read_in_its_one_spelling() {
    for text in [
        "Zg",
        "Zg=",
        "Zg===",
        "Zh==",
        "-_8=",
        "Zm9v YmFy",
        "Zm9v\nYmFy",
        "Zg==Zg==",
        "Zm9vY",
        " Zm9v",
        "Zm9v=",
    ] {
        assert_eq!(decode_base64(text), None, "{text:?}");
    }
}

#[test]
fn base64_is_written_after_what_a_text_holds() {
    let mut written = String::from("a:");
    encode_base64_onto(b"f", &mut written);
    encode_base64_onto(b"", &mut written);
    encode_base64_onto(b"foo", &mut written);
    assert_eq!(written, "a:Zg==Zm9v");
}

#[test]
fn base64_is_read_into_a_buffer_of_exactly_its_length_and_no_shorter() {
    for (bytes, base64) in RFC4648 {
        let length = bytes.len();
        let mut exact = vec![0xaa; length];
        assert_eq!(decode_base64_into(base64, &mut exact), Some(length));
        assert_eq!(exact, bytes.as_bytes());
        let mut roomy = vec![0xaa; length + 2];
        assert_eq!(decode_base64_into(base64, &mut roomy), Some(length));
        assert_eq!(roomy.get(..length), Some(bytes.as_bytes()));
        assert_eq!(roomy.get(length..), Some(&[0xaa, 0xaa][..]));
        if let Some(short) = length.checked_sub(1) {
            let mut short = vec![0; short];
            assert_eq!(decode_base64_into(base64, &mut short), None, "{base64}");
        }
    }
}

#[test]
fn base64_is_read_into_a_buffer_in_its_one_spelling_alone() {
    let mut room = [0; 16];
    for text in [
        "Zg",
        "Zg=",
        "Zh==",
        "-_8=",
        "Zm9v YmFy",
        "Zg==Zg==",
        "Zm9vé===",
    ] {
        assert_eq!(decode_base64_into(text, &mut room), None, "{text:?}");
        assert_eq!(decode_base64(text), None, "{text:?}");
    }
    assert_eq!(decode_base64_into("", &mut []), Some(0));
}

#[test]
fn unpadded_base64_is_read_without_its_padding_alone() {
    assert_eq!(decode_base64_unpadded("Zg"), Some(b"f".to_vec()));
    assert_eq!(decode_base64_unpadded(""), Some(Vec::new()));
    for text in ["Zg==", "Zg=", "Zh", "-_8", "Z", "Zm 9v", "Zm9v\n"] {
        assert_eq!(decode_base64_unpadded(text), None, "{text:?}");
    }
}

#[test]
fn base64url_is_written_without_padding_in_the_url_alphabet() {
    assert_eq!(encode_base64url(&[0xfb, 0xff]), "-_8");
    assert_eq!(encode_base64url(&[]), "");
    assert_eq!(encode_base64url(b"any"), "YW55");
    for bytes in [&b""[..], b"a", b"ab", b"abc", &[0xfb, 0xef, 0xbe]] {
        assert_eq!(
            decode_base64url(&encode_base64url(bytes)).as_deref(),
            Some(bytes)
        );
    }
}

#[test]
fn base64url_is_read_in_its_one_spelling() {
    assert_eq!(decode_base64url("-_8"), Some(vec![0xfb, 0xff]));
    assert_eq!(decode_base64url(""), Some(Vec::new()));
    for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
        assert_eq!(decode_base64url(text), None, "{text}");
    }
}

#[test]
fn base64url_is_read_into_a_buffer_of_exactly_its_length_and_no_shorter() {
    for bytes in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0xfb, 0xef, 0xbe]] {
        let text = encode_base64url(bytes);
        let mut exact = vec![0xaa; bytes.len()];
        assert_eq!(decode_base64url_into(&text, &mut exact), Some(bytes.len()));
        assert_eq!(exact, bytes);
        if let Some(short) = bytes.len().checked_sub(1) {
            let mut short = vec![0; short];
            assert_eq!(decode_base64url_into(&text, &mut short), None, "{text}");
        }
    }
    let mut room = [0; 8];
    for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
        assert_eq!(decode_base64url_into(text, &mut room), None, "{text}");
    }
}

#[test]
fn padded_base64url_is_written_and_read_with_its_padding_alone() {
    assert_eq!(encode_base64url_padded(&[0xfb, 0xff]), "-_8=");
    assert_eq!(decode_base64url_padded("-_8="), Some(vec![0xfb, 0xff]));
    for text in ["-_8", "+/8=", "-_9=", "-_8==", "-_ 8="] {
        assert_eq!(decode_base64url_padded(text), None, "{text:?}");
    }
}

#[test]
fn bcrypt_s_base64_is_written_and_read_in_its_own_alphabet() {
    for (bytes, written) in [
        (&b""[..], ""),
        (b"f", "Xe"),
        (b"fo", "Xk6"),
        (b"foo", "Xk7t"),
        (&[0, 0x10, 0x83], "./AB"),
        (&[0xfb, 0xff], "896"),
    ] {
        assert_eq!(encode_base64_bcrypt(bytes), written);
        assert_eq!(decode_base64_bcrypt(written).as_deref(), Some(bytes));
    }
    for text in ["Xe==", "Xf", "X", "+/8", "-_8", "Xk 7", "Xk7t\n"] {
        assert_eq!(decode_base64_bcrypt(text), None, "{text:?}");
    }
}

#[test]
fn the_lenient_reader_takes_padding_whole_in_part_or_missing() {
    for text in ["Zg==", "Zg=", "Zg"] {
        assert_eq!(decode_base64_lenient(text.as_bytes()), Some(b"f".to_vec()));
    }
    for text in ["Zm8=", "Zm8"] {
        assert_eq!(decode_base64_lenient(text.as_bytes()), Some(b"fo".to_vec()));
    }
    assert_eq!(decode_base64_lenient(b"Zm9v"), Some(b"foo".to_vec()));
    assert_eq!(decode_base64_lenient(b""), Some(Vec::new()));
}

#[test]
fn the_lenient_reader_passes_over_bits_set_past_the_last_byte() {
    assert_eq!(decode_base64_lenient(b"Zh=="), Some(b"f".to_vec()));
    assert_eq!(decode_base64_lenient(b"Zh"), Some(b"f".to_vec()));
    assert_eq!(decode_base64_lenient(b"Zm9="), Some(b"fo".to_vec()));
    assert_eq!(decode_base64_lenient(b"+/9"), Some(vec![0xfb, 0xff]));
    // In part padded and with a bit set past the last byte, both at once.
    assert_eq!(decode_base64_lenient(b"Zh="), Some(b"f".to_vec()));
    // Every last character of two reads as its first two bits alone.
    for last in b"ghijklmnopqrstuv" {
        assert_eq!(decode_base64_lenient(&[b'Z', *last]), Some(b"f".to_vec()));
        let strict = std::str::from_utf8(&[b'Z', *last, b'=', b'=']).map(str::to_owned);
        let read = strict.ok().and_then(|text| decode_base64(&text));
        assert_eq!(read.is_some(), *last == b'g', "{last}");
    }
}

#[test]
fn the_lenient_reader_refuses_everything_else_a_strict_one_does() {
    for text in [
        &b"-_8="[..],
        b"Zm9v YmFy",
        b"Zm9v\nYmFy",
        b" Zm9v",
        b"Zg==Zg==",
        b"Zm9v=",
        b"Zg===",
        b"Z",
        b"Zm9vY",
        b"Z===",
        b"=",
        b"Zm9v\xff",
        b"Zm8==",
        b"Zm=8",
        b"Z=g=",
        b"Zg=\n",
        b"Zg_-",
    ] {
        assert_eq!(decode_base64_lenient(text), None, "{text:?}");
    }
}

#[test]
fn a_length_is_counted_before_a_byte_is_written() {
    for (bytes, base64) in RFC4648 {
        assert_eq!(encoded_base64_length(bytes.len()), Some(base64.len()));
        assert!(decoded_base64_room(base64.len()) >= bytes.len());
        assert!(decoded_base64_room(base64.len()) <= bytes.len() + 2);
    }
    assert_eq!(encoded_base64_length(usize::MAX), None);
    assert_eq!(decoded_base64_room(0), 0);
}
