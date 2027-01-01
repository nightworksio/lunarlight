use super::*;

/// The way to the list `list` of a body.
const WAY: [Step<'static>; 1] = [Step::Named("list")];

/// `body` sifted within eight deep, `kept` kept beside its list.
fn sift(body: &str) -> Option<String> {
    let sifted = sifted(body.as_bytes(), 8, &WAY, &["kept"])?;
    Some(String::from_utf8(sifted).unwrap())
}

#[test]
fn an_item_that_cannot_be_read_by_itself_is_written_as_a_number() {
    for unread in [
        r#"{"a":1,"a":2}"#,
        r#"{"a":"\ud800"}"#,
        r#"{"a":01}"#,
        r#"{"a":}"#,
        "{\"a\":\"\u{1}\"}",
        "[1]",
    ] {
        assert_eq!(
            sift(&format!(r#"{{"list":[{{"b":1}}, {unread} ,{{"c":2}}]}}"#)).unwrap(),
            r#"{"list":[{"b":1}, 0 ,{"c":2}]}"#,
            "{unread}"
        );
    }
    let split = b"{\"list\":[{\"a\":\"\xff\"},{}]}";
    assert_eq!(sifted(split, 8, &WAY, &[]).unwrap(), b"{\"list\":[0,{}]}");
}

#[test]
fn an_item_nests_as_deep_as_the_whole_body_may() {
    let body = |deep: usize| {
        format!(
            r#"{{"list":[{{"a":{}{}}}]}}"#,
            "[".repeat(deep),
            "]".repeat(deep)
        )
    };
    // The body, its list and the item are three of the eight.
    assert_eq!(sift(&body(5)).unwrap(), body(5));
    assert_eq!(sift(&body(6)).unwrap(), r#"{"list":[0]}"#);
    assert_eq!(sift(&body(100_000)).unwrap(), r#"{"list":[0]}"#);
    let limits = |depth| Options::new().limits(Limits::default().depth(depth));
    assert!(parse_object(body(5).as_bytes(), &limits(8)).is_ok());
    assert!(parse_object(body(6).as_bytes(), &limits(8)).is_err());
}

#[test]
fn a_bracket_or_a_quote_in_a_string_ends_nothing() {
    let body = r#"{"list":[{"a":"]}\"}]"},{"b":"\\"},{"[{":1}],"}":"]\"["}"#;
    assert_eq!(sift(body).unwrap(), body);
}

#[test]
fn what_lies_beside_the_way_is_not_read_but_where_it_is_kept() {
    assert_eq!(
        sift(r#"{"n":1,"other":[[{"a":}]],"kept":{"x":[1]},"list":[{}],"s":"t"}"#).unwrap(),
        r#"{"n":1,"other":0,"kept":{"x":[1]},"list":[{}],"s":"t"}"#
    );
    // A name is read with its escapes, as the reader after this one reads it.
    assert_eq!(
        sift(r#"{"\u006cist":[{"a":}]}"#).unwrap(),
        r#"{"\u006cist":[0]}"#
    );
}

#[test]
fn each_member_on_the_way_is_sifted_and_keeps_nothing_beside_it() {
    let way = [Step::Named("rooms"), Step::Each, Step::Named("list")];
    let body = r#"{"rooms":{"a":{"list":[{"x":}],"kept":{}},"b":{"list":[{}]}},"list":[1]}"#;
    assert_eq!(
        sifted(body.as_bytes(), 8, &way, &["kept"]).unwrap(),
        br#"{"rooms":{"a":{"list":[0],"kept":0},"b":{"list":[{}]}},"list":0}"#
    );
}

#[test]
fn a_body_that_is_no_json_or_names_a_member_twice_is_not_sifted() {
    for unread in [
        "",
        "{",
        r#"{"list":[{}]"#,
        r#"{"list":[{}}"#,
        r#"{"list":[{"a":"b]}"#,
        r#"{"list":[{}],"list":[]}"#,
        r#"{"list":[{},]}"#,
        // An item whose brackets do not close says not where the next begins.
        r#"{"list":[{"a":[},{}]}"#,
        r#"{"list":[{}]}]"#,
        r#"{"list":[{}]}{"list":[]}"#,
        r#"{"list":[{}],"a":"\"#,
    ] {
        assert_eq!(sift(unread), None, "{unread}");
    }
    assert_eq!(sifted(b"{\"\xff\":1}", 8, &WAY, &[]), None);
}

#[test]
fn a_body_with_no_list_on_the_way_is_as_it_was() {
    for body in ["5", "[]", "{}", r#"{"list":7}"#, r#"{"list":null,"n":1}"#] {
        assert_eq!(sift(body).unwrap(), body);
    }
    assert_eq!(sift(r#"[{"list":[{}]}]"#).unwrap(), "[0]");
}
