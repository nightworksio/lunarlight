use super::*;
use crate::{Options, parse};

const TEXT: &str = r#"{"a": "old", "b": {"c": "d"}, "n": [ 1, true, null ], "\u0061": "new"}"#;

fn document(text: &str) -> Document<'_> {
    parse(text, &Options::new()).expect("it is JSON")
}

#[test]
fn every_value_knows_its_bytes_and_what_it_is() {
    let document = document(TEXT);
    let found: Vec<(String, &str)> = document
        .nodes()
        .map(|node| (format!("{node:?}"), node.raw()))
        .collect();
    assert_eq!(
        found,
        [
            ("object 0..70".to_owned(), TEXT),
            ("string 6..11".to_owned(), "\"old\""),
            ("object 18..28".to_owned(), "{\"c\": \"d\"}"),
            ("string 24..27".to_owned(), "\"d\""),
            ("array 35..52".to_owned(), "[ 1, true, null ]"),
            ("number 37..38".to_owned(), "1"),
            ("bool 40..44".to_owned(), "true"),
            ("null 46..50".to_owned(), "null"),
            ("string 64..69".to_owned(), "\"new\""),
        ]
    );
    let values: Vec<Value<'_>> = document.nodes().skip(4).map(|node| node.value()).collect();
    assert!(matches!(
        values.as_slice(),
        [
            Value::Array(_),
            Value::Number("1"),
            Value::Bool(true),
            Value::Null,
            Value::String("new")
        ]
    ));
    assert_eq!(document.text(), TEXT);
    assert_eq!(document.root().span(), 0..TEXT.len());
}

#[test]
fn a_key_knows_its_bytes_and_what_it_says() {
    let document = document(TEXT);
    let keys: Vec<(Range<usize>, &str, &str)> = document
        .root()
        .children()
        .filter_map(|member| member.key())
        .map(|key| (key.span(), key.raw(), key.name()))
        .collect();
    assert_eq!(
        keys,
        [
            (1..4, "\"a\"", "a"),
            (13..16, "\"b\"", "b"),
            (30..33, "\"n\"", "n"),
            (54..62, "\"\\u0061\"", "a"),
        ]
    );
    assert!(document.root().key().is_none());
    let one = document.find(&[Step::Key("n"), Step::Index(0)]);
    assert!(one.is_some_and(|node| node.key().is_none()));
}

#[test]
fn a_value_is_found_by_its_path_and_the_last_of_two_keys_counts() {
    let document = document(TEXT);
    let found = |path: &[Step<'_>]| document.find(path).map(|node| node.span());
    assert_eq!(found(&[]), Some(0..70));
    assert_eq!(found(&[Step::Key("a")]), Some(64..69));
    assert_eq!(found(&[Step::Key("b"), Step::Key("c")]), Some(24..27));
    assert_eq!(found(&[Step::Key("n"), Step::Index(2)]), Some(46..50));
    for path in [
        &[Step::Key("x")][..],
        &[Step::Key("n"), Step::Index(3)],
        &[Step::Key("n"), Step::Key("0")],
        &[Step::Key("b"), Step::Index(0)],
        &[Step::Key("a"), Step::Key("a")],
        &[Step::Index(0)],
    ] {
        assert_eq!(found(path), None, "{path:?}");
    }
    let root = document.root();
    assert_eq!(root.get(Step::from("b")), document.find(&[Step::Key("b")]));
    assert_eq!(Step::from(3), Step::Index(3));
    assert_eq!(Step::from("k"), Step::Key("k"));
}

#[test]
fn an_object_and_an_array_list_what_they_hold() {
    let document = document(TEXT);
    let Value::Object(object) = document.root().value() else {
        panic!("the root is an object");
    };
    assert_eq!(object.len(), 4);
    assert!(!object.is_empty());
    assert_eq!(object.node(), document.root());
    assert_eq!(object.members().count(), 4);
    assert_eq!(object.get("a").and_then(|node| node.as_str()), Some("new"));
    assert!(object.get("c").is_none());
    let array = document.find(&[Step::Key("n")]).map(|node| node.value());
    let Some(Value::Array(array)) = array else {
        panic!("n is an array");
    };
    assert_eq!(array.len(), 3);
    assert!(!array.is_empty());
    assert_eq!(array.node().span(), 35..52);
    let items: Vec<Range<usize>> = array.items().map(|item| item.span()).collect();
    assert_eq!(items, [37..38, 40..44, 46..50]);
    assert_eq!(array.get(1).map(|item| item.span()), Some(40..44));
    assert!(array.get(3).is_none());
    let empty = self::document("[{}, []]");
    let kinds: Vec<(bool, usize)> = empty
        .root()
        .children()
        .map(|child| match child.value() {
            Value::Object(object) => (object.is_empty(), object.len()),
            Value::Array(array) => (array.is_empty(), array.len()),
            _ => (false, 1),
        })
        .collect();
    assert_eq!(kinds, [(true, 0), (true, 0)]);
}

#[test]
fn a_scalar_holds_nothing_and_says_only_what_it_says() {
    let document = document("[1, \"a\", null]");
    let items: Vec<Node<'_>> = document.root().children().collect();
    assert_eq!(items.len(), 3);
    for item in &items {
        assert_eq!(item.children().count(), 0);
        assert!(item.get(Step::Index(0)).is_none());
        assert!(item.get(Step::Key("a")).is_none());
    }
    let strings: Vec<Option<&str>> = items.iter().map(Node::as_str).collect();
    assert_eq!(strings, [None, Some("a"), None]);
}

#[test]
fn a_value_knows_where_it_is_in_the_tree() {
    let document = document(TEXT);
    let d = document
        .find(&[Step::Key("b"), Step::Key("c")])
        .expect("it is there");
    assert_eq!(d.depth(), 2);
    assert_eq!(d.index(), 0);
    assert_eq!(d.path(), [Step::Key("b"), Step::Key("c")]);
    let b = d.parent().expect("it is in b");
    assert_eq!(b.span(), 18..28);
    assert_eq!(b.index(), 1);
    assert_eq!(b.parent(), Some(document.root()));
    assert_eq!(document.root().parent(), None);
    assert_eq!(document.root().depth(), 0);
    assert_eq!(document.root().index(), 0);
    assert_eq!(document.root().path(), []);
    let null = document
        .find(&[Step::Key("n"), Step::Index(2)])
        .expect("it is there");
    assert_eq!(null.index(), 2);
    assert_eq!(null.path(), [Step::Key("n"), Step::Index(2)]);
    // The first of two keys has the path of the last.
    let old = document.nodes().nth(1).expect("it is there");
    assert_eq!(old.raw(), "\"old\"");
    assert_eq!(old.path(), [Step::Key("a")]);
}

#[test]
fn a_repeated_key_is_kept_and_reported_never_dropped() {
    let text = r#"{"a": 1, "b": {"x": 1, "x": 2, "x": 3}, "a": 2}"#;
    let document = document(text);
    let pairs: Vec<(&str, &str)> = document
        .duplicates()
        .map(|(earlier, later)| (earlier.raw(), later.raw()))
        .collect();
    assert_eq!(pairs, [("1", "2"), ("2", "3"), ("1", "2")]);
    let keys: Vec<Option<String>> = document
        .duplicates()
        .map(|(_, later)| later.key().map(|key| key.name().to_owned()))
        .collect();
    assert_eq!(
        keys,
        [
            Some("x".to_owned()),
            Some("x".to_owned()),
            Some("a".to_owned())
        ]
    );
    let shadowed: Vec<&str> = document
        .nodes()
        .filter(Node::is_shadowed)
        .map(|node| node.raw())
        .collect();
    assert_eq!(shadowed, ["1", "1", "2"]);
    assert_eq!(document.root().children().count(), 3);
    assert_eq!(
        self::document("{\"a\": 1, \"b\": 1}").duplicates().count(),
        0
    );
}

#[test]
fn a_document_quotes_a_text_as_it_writes_its_own() {
    assert_eq!(document("[\"\\u00e9\"]").quote("é"), "\"\\u00e9\"");
    assert_eq!(document("[\"é\"]").quote("é"), "\"é\"");
}

#[test]
fn nothing_a_document_holds_is_printed_by_debug() {
    let document = document(r#"{"password": "hunter2"}"#);
    let printed = format!("{document:?} {:?}", document.root());
    assert_eq!(
        printed,
        "Document { bytes: 23, values: 2, .. } object 0..23"
    );
    let value = document.root().value();
    assert!(!format!("{value:?}").contains("hunter2"));
}

#[test]
fn a_node_is_equal_only_to_itself_in_its_own_document() {
    let one = document("[1, 1]");
    let other = document("[1, 1]");
    let first = one.find(&[Step::Index(0)]).expect("it is there");
    let second = one.find(&[Step::Index(1)]).expect("it is there");
    assert_eq!(first, first);
    assert_ne!(first, second);
    assert_ne!(Some(first), other.find(&[Step::Index(0)]));
}

#[test]
fn an_empty_list_has_a_null_in_no_bytes_for_its_root() {
    let empty = Document {
        text: "",
        nodes: Vec::new(),
        children: Vec::new(),
        strings: Vec::new(),
        duplicates: Vec::new(),
        style: document("1").style,
        limits: crate::Limits::default(),
    };
    assert_eq!(empty.root().span(), 0..0);
    assert!(matches!(empty.root().value(), Value::Null));
    assert_eq!(empty.nodes().count(), 0);
    assert_eq!(empty.string(0), "");
}

#[test]
fn a_tree_as_deep_as_its_text_is_walked_and_let_go_of_without_recursion() {
    let depth = 500_000;
    let text = "[".repeat(depth) + &"]".repeat(depth);
    let options = Options::new().limits(crate::Limits::new(usize::MAX, usize::MAX));
    let document = parse(&text, &options).expect("it is JSON");
    let deepest = document.nodes().last().expect("it has values");
    assert_eq!(deepest.depth(), depth - 1);
    assert_eq!(deepest.path().len(), depth - 1);
    assert_eq!(deepest.span(), depth - 1..depth + 1);
    drop(document);
}
