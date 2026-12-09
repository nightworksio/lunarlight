use super::*;
use crate::{Options, read};

fn document(text: &str) -> Document {
    read(text, &Options::new()).expect("it is read")
}

#[test]
fn a_value_is_asked_for_as_the_kind_it_is_and_no_other() {
    let document =
        document("null: ~\nbool: true\nint: 12\nfloat: 1.5\ntext: hi\nlist: [1]\nmap: {a: 1}\n");
    let root = document.root();
    let of = |name: &str| root.get(name).expect("the key is there");
    let asked = |name: &str| {
        let node = of(name);
        (
            node.is_null(),
            node.as_bool(),
            node.as_i64(),
            node.as_f64(),
            node.as_str(),
        )
    };
    assert_eq!(asked("null"), (true, None, None, None, None));
    assert_eq!(asked("bool"), (false, Some(true), None, None, None));
    assert_eq!(asked("int"), (false, None, Some(12), None, None));
    assert_eq!(asked("float"), (false, None, None, Some(1.5), None));
    assert_eq!(asked("text"), (false, None, None, None, Some("hi")));
    assert_eq!(asked("list"), (false, None, None, None, None));
    assert_eq!(asked("map"), (false, None, None, None, None));
    let kinds: Vec<&str> = ["null", "bool", "int", "float", "text", "list", "map"]
        .into_iter()
        .map(|name| of(name).value().kind())
        .collect();
    assert_eq!(
        kinds,
        [
            "null", "bool", "integer", "float", "string", "sequence", "mapping"
        ]
    );
    assert_eq!(root.value().kind(), "mapping");
}

#[test]
fn a_mapping_is_read_by_key_and_in_the_order_it_is_written() {
    let document = document("b: 1\na: 2\nc: [x]\n");
    let root = document.root();
    let Value::Mapping(mapping) = root.value() else {
        panic!("a mapping");
    };
    assert_eq!((mapping.len(), mapping.is_empty()), (3, false));
    let members: Vec<(&str, usize, usize)> = mapping
        .members()
        .map(|(key, value)| (key.name(), key.at(), value.at()))
        .collect();
    assert_eq!(members, [("b", 0, 3), ("a", 5, 8), ("c", 10, 13)]);
    assert_eq!(mapping.members().len(), 3);
    assert_eq!(
        mapping.members().next_back().map(|(key, _)| key.name()),
        Some("c")
    );
    assert_eq!(mapping.get("a").and_then(Node::as_i64), Some(2));
    assert_eq!(root.get("a").and_then(Node::as_i64), Some(2));
    assert!(mapping.get("d").is_none());
    assert!(mapping.get("").is_none());
    assert!(root.get("d").is_none());
    assert!(root.item(0).is_none(), "a mapping has no item");
    assert!(
        root.get("b").and_then(|one| one.get("b")).is_none(),
        "a scalar has no key"
    );
    let empty = document_of("{}");
    let Value::Mapping(mapping) = empty.root().value() else {
        panic!("a mapping");
    };
    assert_eq!((mapping.len(), mapping.is_empty()), (0, true));
}

fn document_of(text: &str) -> Document {
    document(text)
}

#[test]
fn a_sequence_is_read_by_index_and_in_order() {
    let document = document("- a\n- 2\n- [x, y]\n");
    let root = document.root();
    let Value::Sequence(sequence) = root.value() else {
        panic!("a sequence");
    };
    assert_eq!((sequence.len(), sequence.is_empty()), (3, false));
    let places: Vec<usize> = sequence.items().map(Node::at).collect();
    assert_eq!(places, [2, 6, 10]);
    assert_eq!(sequence.items().len(), 3);
    assert_eq!(sequence.items().next_back().map(Node::at), Some(10));
    assert_eq!(sequence.get(0).and_then(Node::as_str), Some("a"));
    assert_eq!(sequence.get(1).and_then(Node::as_i64), Some(2));
    assert!(sequence.get(3).is_none());
    assert_eq!(root.item(1).and_then(Node::as_i64), Some(2));
    assert_eq!(
        root.item(2)
            .and_then(|inner| inner.item(1))
            .and_then(Node::as_str),
        Some("y")
    );
    assert!(root.item(3).is_none());
    assert!(root.get("a").is_none(), "a sequence has no key");
    assert!(
        root.item(0).and_then(|text| text.item(0)).is_none(),
        "a scalar has no item"
    );
    let empty = document_of("[]");
    let Value::Sequence(sequence) = empty.root().value() else {
        panic!("a sequence");
    };
    assert_eq!((sequence.len(), sequence.is_empty()), (0, true));
}

#[test]
fn a_value_starts_at_its_anchor_its_quote_or_its_block_mark() {
    let document = document("a: &x 'q'\nb: |\n  t\nc:\n  - 1\nd:\ne: *x\n");
    let root = document.root();
    let at = |name: &str| root.get(name).map(Node::at);
    assert_eq!(root.at(), 0);
    assert_eq!(at("a"), Some(3), "its anchor");
    assert_eq!(at("b"), Some(13), "its block mark");
    assert_eq!(at("c"), Some(24), "where its first item is marked");
    assert_eq!(at("d"), Some(29), "the `:` it is nothing after");
    assert_eq!(at("e"), Some(3), "where the anchor is");
}

#[test]
fn nothing_printed_shows_what_a_document_says() {
    let document = document("password: hunter2\nkeys: [hunter3, {token: hunter4}]\npin: 1234\n");
    let root = document.root();
    let Value::Mapping(mapping) = root.value() else {
        panic!("a mapping");
    };
    let (key, password) = mapping.members().next().expect("a member");
    let keys = root.get("keys").expect("keys");
    let Value::Sequence(sequence) = keys.value() else {
        panic!("a sequence");
    };
    let printed = [
        format!("{document:?}"),
        format!("{root:?}"),
        format!("{:?}", root.value()),
        format!("{mapping:?}"),
        format!("{key:?}"),
        format!("{password:?}"),
        format!("{:?}", password.value()),
        format!("{sequence:?}"),
        format!("{:?}", root.get("pin").map(Node::value)),
    ];
    assert_eq!(
        printed,
        [
            "Document { values: 7, .. }",
            "Node { kind: \"mapping\", at: 0 }",
            "mapping",
            "Mapping { members: 3 }",
            "Key { at: 0 }",
            "Node { kind: \"string\", at: 10 }",
            "string",
            "Sequence { items: 2 }",
            "Some(integer)",
        ]
    );
}

#[test]
fn a_value_the_list_does_not_have_reads_as_a_null_in_no_bytes() {
    let document = Document {
        nodes: vec![
            Stored {
                at: 4,
                held: Held::Sequence(0..9),
                tag: None,
            },
            Stored {
                at: 6,
                held: Held::Mapping(3..9),
                tag: None,
            },
        ],
        items: vec![1, 7],
        members: Vec::new(),
        root: 0,
    };
    let root = document.root();
    assert!(matches!(root.value(), Value::Sequence(sequence) if sequence.is_empty()));
    assert!(
        matches!(Node { document: &document, id: 1 }.value(), Value::Mapping(mapping) if mapping.is_empty())
    );
    let absent = Node {
        document: &document,
        id: 7,
    };
    assert!(absent.is_null());
    assert_eq!(absent.at(), 0);
    let none = Document {
        nodes: Vec::new(),
        items: Vec::new(),
        members: Vec::new(),
        root: 0,
    };
    assert!(none.is_empty());
    assert_eq!(none.len(), 0);
    assert!(none.root().is_null());
    let copy = document.clone();
    assert_eq!(copy.len(), 2);
}
