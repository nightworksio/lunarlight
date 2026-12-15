use super::*;

#[test]
fn lower_hex_is_its_sixteen_digits_alone() {
    assert!(is_lower_hex("0123456789abcdef"));
    assert!(is_lower_hex(""));
    for text in ["A", "g", "-", "0x1", " 1", "é"] {
        assert!(!is_lower_hex(text), "{text}");
    }
}
