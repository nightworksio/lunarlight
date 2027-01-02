use super::*;
use crate::{New, Options, parse};

const TEXT: &str = r#"{"a": "old", "b": {"c": "d"}, "n": [ 1, true, null ], "\u0061": "new"}"#;

fn document(text: &str) -> Document<'_> {
    parse(text, &Options::new()).expect("it is JSON")
}

/// What a node of `kind` over `span` prints.
fn shown(kind: &str, span: Range<usize>) -> String {
    format!("Node {{ kind: {kind:?}, span: {span:?} }}")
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
            (shown("object", 0..70), TEXT),
            (shown("string", 6..11), "\"old\""),
            (shown("object", 18..28), "{\"c\": \"d\"}"),
            (shown("string", 24..27), "\"d\""),
            (shown("array", 35..52), "[ 1, true, null ]"),
            (shown("number", 37..38), "1"),
            (shown("bool", 40..44), "true"),
            (shown("null", 46..50), "null"),
            (shown("string", 64..69), "\"new\""),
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
    // A member is named by what its key says, and an item or the root by nothing.
    let names: Vec<&str> = document
        .root()
        .children()
        .map(|member| member.name())
        .collect();
    assert_eq!(names, ["a", "b", "n", "a"]);
    assert_eq!(document.root().name(), "");
    assert_eq!(one.map(|node| node.name()), Some(""));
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
fn a_whole_number_is_digits_alone_up_to_the_most_sixty_four_bits_hold() {
    let document = document(
        "[0, 7, 18446744073709551615, 18446744073709551616, -1, -0, 1.0, 1e2, \"7\", null, [7]]",
    );
    let read: Vec<Option<u64>> = document
        .root()
        .children()
        .map(|node| node.as_u64())
        .collect();
    assert_eq!(
        read,
        [
            Some(0),
            Some(7),
            Some(u64::MAX),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None
        ]
    );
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
    let document = document(
        r#"{"access_token": "hunter2", "hunter3": [4545, {"pin": true}], "refresh": null}"#,
    );
    let root = document.root();
    let token = root.get(Step::Key("access_token")).expect("a token");
    let keyed = root.get(Step::Key("hunter3")).expect("a member");
    let Value::Object(object) = root.value() else {
        panic!("an object");
    };
    let Value::Array(array) = keyed.value() else {
        panic!("an array");
    };
    let key = keyed.key().expect("a key");
    let number = array.get(0).expect("a number");
    let new = New::Object(vec![(
        "hunter5",
        New::Array(vec![New::String("hunter6"), New::number("4546").unwrap()]),
    )]);
    let printers: [&dyn fmt::Debug; 11] = [
        &document,
        &root,
        &root.value(),
        &object,
        &token,
        &token.value(),
        &key,
        &array,
        &number.value(),
        &new,
        &New::String("hunter7"),
    ];
    let printed: Vec<String> = printers.iter().map(|one| format!("{one:?}")).collect();
    assert_eq!(
        printed,
        [
            "Document { bytes: 78, values: 7, .. }",
            "Node { kind: \"object\", span: 0..78 }",
            "object",
            "Object { members: 3 }",
            "Node { kind: \"string\", span: 17..26 }",
            "string",
            "Key { span: 28..37 }",
            "Array { items: 2 }",
            "number",
            "object",
            "string",
        ]
    );
    for one in printers {
        for shown in [format!("{one:?}"), format!("{one:#?}")] {
            for secret in ["hunter", "4545", "4546", "pin", "true", "access", "refresh"] {
                assert!(!shown.contains(secret), "{shown} shows {secret}");
            }
        }
    }
}

#[test]
fn a_value_of_each_kind_shows_its_kind_alone() {
    let document = document(r#"[null, true, 4545, "hunter7", [], {}]"#);
    let printed: Vec<(String, String)> = document
        .nodes()
        .skip(1)
        .map(|node| (format!("{:?}", node.value()), format!("{node:?}")))
        .collect();
    assert_eq!(
        printed,
        [
            ("null".to_owned(), shown("null", 1..5)),
            ("bool".to_owned(), shown("bool", 7..11)),
            ("number".to_owned(), shown("number", 13..17)),
            ("string".to_owned(), shown("string", 19..28)),
            ("array".to_owned(), shown("array", 30..32)),
            ("object".to_owned(), shown("object", 34..36)),
        ]
    );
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
    let options =
        Options::new().limits(crate::Limits::default().bytes(usize::MAX).depth(usize::MAX));
    let document = parse(&text, &options).expect("it is JSON");
    let deepest = document.nodes().last().expect("it has values");
    assert_eq!(deepest.depth(), depth - 1);
    assert_eq!(deepest.path().len(), depth - 1);
    assert_eq!(deepest.span(), depth - 1..depth + 1);
    drop(document);
}

/// The span of time the document `number` counts in `unit`.
fn duration(number: &str, unit: Unit) -> Option<Duration> {
    document(number).root().duration(unit)
}

fn nanos(number: &str, unit: Unit) -> Option<u128> {
    duration(number, unit).map(|span| span.as_nanos())
}

#[test]
fn a_whole_number_counts_its_unit() {
    assert_eq!(nanos("3", Unit::Second), Some(3_000_000_000));
    assert_eq!(nanos("2500", Unit::Millisecond), Some(2_500_000_000));
    assert_eq!(nanos("10", Unit::Second), Some(10_000_000_000));
    assert_eq!(nanos("2", Unit::Week), Some(1_209_600_000_000_000));
}

#[test]
fn a_fraction_and_an_exponent_are_read_exactly() {
    assert_eq!(nanos("1.5", Unit::Second), Some(1_500_000_000));
    assert_eq!(nanos("0.250", Unit::Second), Some(250_000_000));
    assert_eq!(nanos("2500.5", Unit::Millisecond), Some(2_500_500_000));
    assert_eq!(nanos("1e3", Unit::Millisecond), Some(1_000_000_000));
    assert_eq!(nanos("1E+3", Unit::Millisecond), Some(1_000_000_000));
    assert_eq!(nanos("25e-1", Unit::Millisecond), Some(2_500_000));
    assert_eq!(nanos("1.5e2", Unit::Second), Some(150_000_000_000));
    assert_eq!(nanos("1.5", Unit::Minute), Some(90_000_000_000));
    assert_eq!(nanos("25e-2", Unit::Hour), Some(900_000_000_000));
    assert_eq!(nanos("0.000000001", Unit::Second), Some(1));
    assert_eq!(nanos("100e-2", Unit::Second), Some(1_000_000_000));
    // A double gives 0.1 as a little more than it is, and the text does not.
    assert_eq!(nanos("0.1", Unit::Second), Some(100_000_000));
}

#[test]
fn a_part_of_a_nanosecond_is_a_whole_one() {
    assert_eq!(nanos("1.0000001", Unit::Millisecond), Some(1_000_001));
    assert_eq!(nanos("0.0000000015", Unit::Second), Some(2));
    assert_eq!(nanos("1e-10", Unit::Second), Some(1));
    assert_eq!(
        nanos("1e-99999999999999999999999999999999999999999", Unit::Second),
        Some(1)
    );
    assert_eq!(nanos("1.5000000000", Unit::Second), Some(1_500_000_000));
}

#[test]
fn zero_is_no_time_however_it_is_written() {
    for zero in [
        "0",
        "-0",
        "0.000",
        "-0.0e5",
        "0e-999999999999999999999999999999999999999",
    ] {
        assert_eq!(duration(zero, Unit::Second), Some(Duration::ZERO), "{zero}");
    }
}

#[test]
fn less_than_nothing_is_no_time() {
    for negative in ["-1", "-0.5", "-1e-30", "-2500"] {
        assert_eq!(duration(negative, Unit::Millisecond), None, "{negative}");
    }
}

#[test]
fn the_longest_duration_is_read_and_no_longer() {
    let longest = format!("{}.999999999", u64::MAX);
    assert_eq!(duration(&longest, Unit::Second), Some(Duration::MAX));
    let past = format!("{}.9999999991", u64::MAX);
    assert_eq!(duration(&past, Unit::Second), None);
    assert_eq!(
        duration(&format!("{}", u128::from(u64::MAX) + 1), Unit::Second),
        None
    );
    for long in [
        "1e400",
        "1e30",
        "1e99999999999999999999999999999999999999999",
        "340282366920938463463374607431768211456",
        "99999999999999999999999999999999999999.5e-6",
    ] {
        assert_eq!(duration(long, Unit::Millisecond), None, "{long}");
    }
    // Digits that a part of a nanosecond brings past a `u128`.
    assert_eq!(
        duration("340282366920938463463374607431768211455.5e-9", Unit::Second),
        None
    );
}

#[test]
fn a_node_reads_a_number_and_nothing_else() {
    let document = document(r#"{"n": 2.5, "s": "3", "b": true, "z": null, "a": [1], "o": {}}"#);
    let read = |key| {
        document
            .find(&[Step::Key(key)])
            .and_then(|node| node.duration(Unit::Second))
    };
    assert_eq!(read("n"), Some(Duration::from_millis(2_500)));
    for other in ["s", "b", "z", "a", "o"] {
        assert_eq!(read(other), None, "{other}");
    }
}
