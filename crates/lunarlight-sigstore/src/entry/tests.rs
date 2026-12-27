use lunarlight_crypto::pem::armour;

use super::*;

#[test]
fn a_certificate_is_one_pem_block_of_that_label() {
    let block = armour("CERTIFICATE", b"der").unwrap();
    assert_eq!(certificate_of(&block), Some(b"der".to_vec()));
    assert_eq!(certificate_of(&armour("PUBLIC KEY", b"der").unwrap()), None);
    assert_eq!(certificate_of(&format!("{block}{block}")), None);
    assert_eq!(certificate_of(""), None);
}

#[test]
fn a_body_is_asked_by_pointer() {
    let value = json!({ "a": [{ "b": "AAE=" }], "c": 1, "d": [] });
    let body = Body(&value);
    assert_eq!(body.text("/a/0/b"), Some("AAE="));
    assert_eq!(body.text("/c"), None);
    assert_eq!(body.bytes("/a/0/b"), Some(vec![0, 1]));
    assert_eq!(body.pem("/a/0/b"), None);
    assert_eq!(body.one("/a"), Some(()));
    assert_eq!(body.one("/d"), None);
    assert_eq!(body.one("/c"), None);
}
