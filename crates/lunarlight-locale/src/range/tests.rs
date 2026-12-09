use super::*;

#[test]
fn a_range_is_read_from_bytes_its_length_first() {
    assert_eq!(Range::from_bytes(b"de-*-CH"), "de-*-CH".parse());
    assert_eq!(Range::from_bytes(b"*"), "*".parse());
    assert_eq!(Range::from_bytes(b"nl-\xffBE"), Err(TagError::NotUtf8));
    let long = [0xff_u8; Tag::MOST_BYTES + 1];
    assert_eq!(Range::from_bytes(&long), Err(TagError::TooLong));
    assert_eq!(
        Range::from_bytes(&long[..Tag::MOST_BYTES]),
        Err(TagError::NotUtf8)
    );
}

#[test]
fn a_tag_is_a_range_for_itself() {
    let tag: Tag = "nl-be".parse().unwrap();
    let range = Range::from(&tag);
    assert_eq!(range.to_string(), "nl-BE");
    assert_eq!(Ok(range), "NL-be".parse());
}
