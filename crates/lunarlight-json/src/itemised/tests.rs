use super::*;

/// The way to the list `list` of a text.
const WAY: [Toward<'static>; 1] = [Toward::Named("list")];

fn deep(depth: usize) -> Options {
    Options::new().limits(Limits::default().depth(depth))
}

fn itemised(text: &[u8]) -> Result<Itemised<'_>, Error> {
    Itemised::of(text, &deep(8), &WAY, &["kept"])
}

/// The outer part of `text`, or the kind and the place it is refused with.
fn outer(text: &str) -> Result<String, (&'static str, usize)> {
    itemised(text.as_bytes())
        .and_then(|read| read.outer().map(|outer| outer.text().to_owned()))
        .map_err(|error| (error.kind(), error.at()))
}

/// Each item of the list of `text` as it is written, the kind it is refused
/// for, or none where it stands for no item.
fn items(text: &[u8]) -> Vec<Option<Result<String, &'static str>>> {
    let read = itemised(text).unwrap();
    let outer = read.outer().unwrap();
    let list = outer.root().get("list".into()).unwrap();
    list.children()
        .map(|node| {
            let item = read.item(&node)?.read();
            Some(
                item.map(|item| item.text().to_owned())
                    .map_err(|error| error.kind()),
            )
        })
        .collect()
}

#[test]
fn an_item_that_cannot_be_read_by_itself_costs_no_other() {
    let read = |text: &str| Some(Ok(text.to_owned()));
    for (unread, kind) in [
        (r#"{"a":1,"a":2}"#, Some(Err("repeated"))),
        (r#"{"a":"\ud800"}"#, Some(Err("surrogate"))),
        (r#"{"a":}"#, Some(Err("unexpected"))),
        ("[1]", Some(Err("not_an_object"))),
        ("[]", Some(Err("not_an_object"))),
        ("1", None),
        ("null", None),
    ] {
        assert_eq!(
            items(format!(r#"{{"list":[{{"b":1}}, {unread} ,{{"c":2}}]}}"#).as_bytes()),
            [read(r#"{"b":1}"#), kind, read(r#"{"c":2}"#)],
            "{unread}"
        );
    }
    let split = b"{\"list\":[{\"a\":\"\xff\"},{}]}";
    assert_eq!(items(split), [Some(Err("unexpected")), read("{}")]);
}

#[test]
fn an_item_nests_as_deep_as_the_whole_text_may() {
    let text = |deep: usize| {
        let (open, close) = ("[".repeat(deep), "]".repeat(deep));
        format!(r#"{{"list":[{{"a":{open}{close}}}]}}"#)
    };
    let read = |deep: usize| items(text(deep).as_bytes())[0].as_ref().unwrap().is_ok();
    // The text, its list and the item are three of the eight.
    assert!(read(5));
    assert!(!read(6));
    assert!(!read(100_000));
    assert!(parse_object(text(5).as_bytes(), &deep(8)).is_ok());
    assert!(parse_object(text(6).as_bytes(), &deep(8)).is_err());
    let text = text(1);
    let read = itemised(text.as_bytes()).unwrap();
    assert_eq!(read.items()[0].most_depth(), 6);
}

#[test]
fn a_bracket_or_a_quote_in_a_string_ends_nothing() {
    let text = r#"{"list":[{"a":"]}\"}]"},{"b":"\\"},{"[{":1}],"}":"]\"["}"#;
    assert_eq!(outer(text).unwrap(), r#"{"list":[[0],[1],[2]],"}":"]\"["}"#);
    let read = itemised(text.as_bytes()).unwrap();
    let written: Vec<_> = read.items().iter().map(Item::bytes).collect();
    assert_eq!(
        written,
        [&br#"{"a":"]}\"}]"}"#[..], br#"{"b":"\\"}"#, br#"{"[{":1}"#]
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
    // What is kept is read with the outer part, as strictly, and a name given
    // twice is told at the quote that opens the later.
    assert_eq!(
        outer(r#"{"list":[{"x":1}],"kept":{"a":1,"a":2}}"#),
        Err(("repeated", 32))
    );
}

#[test]
fn each_member_on_the_way_is_opened_and_keeps_nothing_beside_it() {
    let way = [Toward::Named("rooms"), Toward::Each, Toward::Named("list")];
    let text = br#"{"rooms":{"a":{"list":[{"x":}],"kept":{}},"b":{"list":[{}]}},"list":[1]}"#;
    let read = Itemised::of(text, &deep(8), &way, &["kept"]).unwrap();
    assert_eq!(
        read.outer().unwrap().text(),
        r#"{"rooms":{"a":{"list":[[0]],"kept":0},"b":{"list":[[1]]}},"list":0}"#
    );
    assert_eq!(read.items().len(), 2);
    assert_eq!(read.items()[1].most_depth(), 4);
}

#[test]
fn a_text_s_own_list_is_read_by_the_empty_way() {
    let read = Itemised::of(b" [{\"a\":1},2,[3]] ", &deep(2), &[], &[]).unwrap();
    let outer = read.outer().unwrap();
    assert_eq!(outer.text(), " [[0],2,[1]] ");
    let found: Vec<_> = outer
        .root()
        .children()
        .map(|node| read.item(&node).map(|item| item.read().is_ok()))
        .collect();
    assert_eq!(found, [Some(true), None, Some(false)]);
    // An object of numbers is no item, nor is a list of none or of texts.
    for other in [&b"{\"a\":0}"[..], b"[]", b"[\"0\"]", b"[7]"] {
        let other = crate::parse(std::str::from_utf8(other).unwrap(), &deep(2)).unwrap();
        assert!(read.item(&other.root()).is_none());
    }
}

#[test]
fn a_text_that_is_no_json_or_names_a_key_twice_is_refused_where_it_is_wrong() {
    for (unread, refused) in [
        ("", ("end", 0)),
        ("{", ("end", 1)),
        (r#"{"list":[{}]"#, ("end", 12)),
        (r#"{"list":[{"a":1}}"#, ("end", 17)),
        (r#"{"list":[{"a":"b]}"#, ("end", 18)),
        (r#"{"list":[{}],"list":[]}"#, ("repeated", 13)),
        (r#"{"list":[{"a":1},]}"#, ("unexpected", 17)),
        // An item whose brackets do not close says not where the next begins.
        (r#"{"list":[{}]}{"list":[]}"#, ("trailing", 13)),
        (r#"{"list":[{"a":1}] "b":1}"#, ("unexpected", 18)),
        (r#"{"list":[{}],"a":"\"#, ("end", 19)),
    ] {
        assert_eq!(outer(unread), Err(refused), "{unread}");
    }
    for unread in [r#"{"list":[{"a":[},{}]}"#, r#"{"list":[{}]}]"#] {
        assert!(outer(unread).is_err(), "{unread}");
    }
    let split = itemised(b"{\"list\":[{}],\"\xff\":1}").unwrap_err();
    assert_eq!((split.kind(), split.at()), ("unexpected", 14));
}

#[test]
fn a_text_with_no_list_on_the_way_is_as_it_was() {
    for text in ["5", "[]", "{}", r#"{"list":7}"#, r#"{"list":null,"n":1}"#] {
        assert_eq!(outer(text).unwrap(), text);
    }
}

#[test]
fn the_limits_hold_the_whole_text() {
    let text = br#"{"list":[{}]}"#;
    let read = |bytes: usize, depth: usize| {
        let limits = Limits::default().bytes(bytes).depth(depth);
        let read = Itemised::of(text, &Options::new().limits(limits), &WAY, &[])
            .map_err(|error| (error.kind(), error.at()))?;
        read.outer()
            .map(drop)
            .map_err(|error| (error.kind(), error.at()))
    };
    assert_eq!(read(text.len(), 3), Ok(()));
    assert_eq!(read(text.len() - 1, 3), Err(("too_large", text.len() - 1)));
    // The item stands in the outer part as a list of its own.
    assert_eq!(read(text.len(), 2), Err(("too_deep", 9)));
}

#[test]
fn nothing_it_holds_is_shown() {
    let read = itemised(br#"{"list":[{"a":"hush"}]}"#).unwrap();
    assert_eq!(format!("{read:?}"), "Itemised { items: 1, .. }");
    assert_eq!(format!("{:?}", read.items()[0]), "Item { bytes: 12, .. }");
}
