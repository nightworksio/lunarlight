use crate::testing::hex;

#[test]
fn the_nonce_is_the_one_octet_string_inside_tag_one() {
    let nonce = [7; 32];
    let value = [&hex("3024a1220420")[..], &nonce].concat();
    assert_eq!(super::nonce(&value), Some(&nonce[..]));
    // Not tagged, tagged otherwise, with a field after it, and not a
    // sequence.
    let bare = [&hex("30220420")[..], &nonce].concat();
    assert_eq!(super::nonce(&bare), None);
    let other = [&hex("3024a2220420")[..], &nonce].concat();
    assert_eq!(super::nonce(&other), None);
    let more = [&hex("3026a1220420")[..], &nonce, &[0x05, 0x00]].concat();
    assert_eq!(super::nonce(&more), None);
    let wrapped = [&hex("a1220420")[..], &nonce].concat();
    assert_eq!(super::nonce(&wrapped), None);
    let twice = [&hex("3024a1220421")[..], &nonce, &[0]].concat();
    assert_eq!(super::nonce(&twice), None);
}
