use super::*;

/// The way to the list `list` of a body.
const WAY: [Step<'static>; 1] = [Step::Named("list")];

fn apart(body: &str) -> Option<Apart<'_>> {
    Apart::of(body.as_bytes(), 8, &WAY, &["kept"])
}

/// The outer part of `body`.
fn outer(body: &str) -> Option<String> {
    Some(String::from_utf8(apart(body)?.outer).unwrap())
}

/// Each item of the list of `body` as it is written, or none where it
/// cannot be read.
fn items(body: &[u8]) -> Vec<Option<String>> {
    let apart = Apart::of(body, 8, &WAY, &["kept"]).unwrap();
    let outer = apart.outer().unwrap();
    let list = outer.root().get("list".into()).unwrap();
    list.children()
        .map(|item| Some(apart.item(&item)?.text().to_owned()))
        .collect()
}

#[test]
fn an_item_that_cannot_be_read_by_itself_costs_no_other() {
    let read = |text: &str| Some(text.to_owned());
    for unread in [
        r#"{"a":1,"a":2}"#,
        r#"{"a":"\ud800"}"#,
        r#"{"a":01}"#,
        r#"{"a":}"#,
        "{\"a\":\"\u{1}\"}",
        "[1]",
        "[]",
        "1",
        "null",
    ] {
        assert_eq!(
            items(format!(r#"{{"list":[{{"b":1}}, {unread} ,{{"c":2}}]}}"#).as_bytes()),
            [read(r#"{"b":1}"#), None, read(r#"{"c":2}"#)],
            "{unread}"
        );
    }
    let split = b"{\"list\":[{\"a\":\"\xff\"},{}]}";
    assert_eq!(items(split), [None, read("{}")]);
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
    let read = |deep: usize| items(body(deep).as_bytes())[0].is_some();
    // The body, its list and the item are three of the eight.
    assert!(read(5));
    assert!(!read(6));
    assert!(!read(100_000));
    let limits = |depth| Options::new().limits(Limits::default().depth(depth));
    assert!(parse_object(body(5).as_bytes(), &limits(8)).is_ok());
    assert!(parse_object(body(6).as_bytes(), &limits(8)).is_err());
}

#[test]
fn a_bracket_or_a_quote_in_a_string_ends_nothing() {
    let body = r#"{"list":[{"a":"]}\"}]"},{"b":"\\"},{"[{":1}],"}":"]\"["}"#;
    assert_eq!(outer(body).unwrap(), r#"{"list":[[0],[1],[2]],"}":"]\"["}"#);
    let read = [r#"{"a":"]}\"}]"}"#, r#"{"b":"\\"}"#, r#"{"[{":1}"#];
    assert_eq!(
        items(body.as_bytes()),
        read.map(|item| Some(item.to_owned()))
    );
}

#[test]
fn what_lies_beside_the_way_is_not_read_but_where_it_is_kept() {
    assert_eq!(
        outer(r#"{"n":1,"other":[[{"a":}]],"kept":{"x":[1]},"list":[{}],"s":"t"}"#).unwrap(),
        r#"{"n":1,"other":0,"kept":{"x":[1]},"list":[[0]],"s":"t"}"#
    );
    // A name is read with its escapes, as the reader after this one reads it.
    assert_eq!(
        outer(r#"{"\u006cist":[{"a":}]}"#).unwrap(),
        r#"{"\u006cist":[[0]]}"#
    );
    // What is kept is read with the outer part, as strictly.
    let twice = apart(r#"{"kept":{"a":1,"a":2},"list":[]}"#).unwrap();
    assert!(twice.outer().is_none());
}

#[test]
fn each_member_on_the_way_is_opened_and_keeps_nothing_beside_it() {
    let way = [Step::Named("rooms"), Step::Each, Step::Named("list")];
    let body = r#"{"rooms":{"a":{"list":[{"x":}],"kept":{}},"b":{"list":[{}]}},"list":[1]}"#;
    let apart = Apart::of(body.as_bytes(), 8, &way, &["kept"]).unwrap();
    assert_eq!(
        String::from_utf8(apart.outer).unwrap(),
        r#"{"rooms":{"a":{"list":[[0]],"kept":0},"b":{"list":[[1]]}},"list":0}"#
    );
    assert_eq!(apart.items, [&b"{\"x\":}"[..], b"{}"]);
}

#[test]
fn a_body_that_is_no_json_or_names_a_member_twice_is_not_taken_apart() {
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
        assert_eq!(outer(unread), None, "{unread}");
    }
    assert!(Apart::of(b"{\"\xff\":1}", 8, &WAY, &[]).is_none());
    assert!(apart(r#"[{"list":[{}]}]"#).unwrap().outer().is_none());
}

#[test]
fn a_body_with_no_list_on_the_way_is_as_it_was() {
    for body in ["5", "[]", "{}", r#"{"list":7}"#, r#"{"list":null,"n":1}"#] {
        assert_eq!(outer(body).unwrap(), body);
    }
}
