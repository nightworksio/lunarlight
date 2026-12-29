use super::*;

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

/// JSON is read as a stranger's text: a name written twice is refused at
/// any depth and however it is escaped, and so is what is no UTF-8 or no
/// JSON, and a byte order mark.
#[test]
fn json_names_each_member_once() {
    assert_eq!(
        json(br#"{"type":"webauthn.get","origin":"https://a.example"}"#),
        Some(serde_json::json!({"type": "webauthn.get", "origin": "https://a.example"}))
    );
    let refused: [&[u8]; 7] = [
        br#"{"origin":"https://evil.example","origin":"https://a.example"}"#,
        br#"{"origin":"https://evil.example","\u006frigin":"https://a.example"}"#,
        br#"{"a":[{"b":1,"b":1}]}"#,
        b"{\"a\":\"\xff\"}",
        b"\xef\xbb\xbf{}",
        b"{",
        b"",
    ];
    for bytes in refused {
        assert_eq!(json(bytes), None, "{bytes:?}");
    }
}
