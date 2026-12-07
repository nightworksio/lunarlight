use super::*;

#[test]
fn an_object_keeps_the_order_its_members_are_given_in() {
    let written = object([
        ("z", Some(string("last \"first\"\n\u{1}/\u{e9}"))),
        ("a", None),
        ("m", Some(array([string("x"), "1".to_owned()]))),
        ("b", Some(array([]))),
        ("c", Some(object([]))),
    ]);
    assert_eq!(
        written,
        "{\"z\":\"last \\\"first\\\"\\n\\u0001/\u{e9}\",\"m\":[\"x\",1],\"b\":[],\"c\":{}}"
    );
}
