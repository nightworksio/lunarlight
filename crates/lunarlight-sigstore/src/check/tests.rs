use super::*;

/// The example of DSSE's own specification, `protocol.md`.
#[test]
fn what_is_signed_of_an_envelope_is_its_type_and_payload_by_their_lengths() {
    assert_eq!(
        encoded("http://example.com/HelloWorld", b"hello world"),
        b"DSSEv1 29 http://example.com/HelloWorld 11 hello world"
    );
    assert_eq!(encoded("\u{e9}", b""), "DSSEv1 2 \u{e9} 0 ".as_bytes());
}
