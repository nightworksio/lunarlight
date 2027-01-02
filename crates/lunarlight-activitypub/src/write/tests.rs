use super::*;

#[test]
fn an_object_keeps_the_order_its_members_are_given_in() {
    let first = Some("last \"first\"\n\u{1}/\u{e9}".to_owned());
    let listed = ["x".to_owned()];
    let written = object([
        ("z", first.as_deref().map(New::String)),
        ("a", None),
        (
            "m",
            Some(New::Array(vec![
                New::String("x"),
                New::number("1").unwrap(),
            ])),
        ),
        ("s", Some(New::strings(&listed))),
        ("b", Some(New::strings::<String>(&[]))),
        ("c", Some(object([]))),
    ]);
    assert_eq!(
        written.compact(),
        "{\"z\":\"last \\\"first\\\"\\n\\u0001/\u{e9}\",\"m\":[\"x\",1],\"s\":[\"x\"],\"b\":[],\"c\":{}}"
    );
}
