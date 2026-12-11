use super::*;

#[test]
fn base64url_has_one_spelling() {
    assert_eq!(encoded(&[0xfb, 0xff]), "-_8");
    assert_eq!(decoded("-_8"), Some(vec![0xfb, 0xff]));
    for text in ["-_8=", "+/8", "-_9", "A", "a b"] {
        assert_eq!(decoded(text), None, "{text}");
    }
    assert_eq!(decoded(""), Some(Vec::new()));
}

#[test]
fn an_aaguid_is_written_as_a_uuid_in_lower_case() {
    let bytes: [u8; 16] = core::array::from_fn(|at| u8::try_from(at * 17).unwrap());
    let text = uuid_text(&bytes);
    assert_eq!(text, "00112233-4455-6677-8899-aabbccddeeff");
    assert_eq!(from_uuid(&text), Some(bytes));
    for text in [
        "00112233-4455-6677-8899-AABBCCDDEEFF",
        "00112233445566778899aabbccddeeff",
        "00112233-4455-6677-8899-aabbccddeef",
        "001122334-455-6677-8899-aabbccddeeff",
        "00112233-4455-6677-8899-aabbccddeefg",
        "00112233-4455-6677-8899-aabbccddeeff0",
    ] {
        assert_eq!(from_uuid(text), None, "{text}");
    }
}
