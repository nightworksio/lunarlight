use super::*;

#[test]
fn a_tag_is_a_range_for_itself() {
    let tag: Tag = "nl-be".parse().unwrap();
    let range = Range::from(&tag);
    assert_eq!(range.to_string(), "nl-BE");
    assert_eq!(Ok(range), "NL-be".parse());
}
