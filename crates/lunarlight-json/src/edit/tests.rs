use super::*;
use crate::testing::keys;
use crate::{Limits, Options, parse};

fn document(text: &str) -> Document<'_> {
    parse(text, &Options::new()).expect("it is JSON")
}

/// `edits` made to `text`, checked to read again.
fn applied(text: &str, edits: &Edits) -> String {
    let written = edits.apply(text).expect("the edits fit");
    parse(&written, &Options::new()).expect("it is JSON still");
    written
}

/// `text` with the string at `path` put to `to`, checked to say it.
fn put(text: &str, path: &[&str], to: &str) -> String {
    let edits = document(text)
        .put(&keys(path), &New::String(to))
        .expect("it is put");
    let written = applied(text, &edits);
    let again = document(&written);
    let found = again.find(&keys(path)).and_then(|node| node.as_str());
    assert_eq!(found, Some(to), "{written}");
    written
}

fn removed(text: &str, path: &[Step<'_>]) -> String {
    applied(text, &document(text).remove(path).expect("it is removed"))
}

fn refused(result: Result<Edits, Error>) -> (Kind, usize) {
    let error = result.expect_err("it is refused");
    (error.reason(), error.at())
}

#[test]
fn a_string_is_replaced_between_its_own_quotes_and_nothing_else() {
    let text = "{ \"a\" : \"b\" ,\"c\":\"d\"}";
    let edits = document(text)
        .set(&keys(&["a"]), &New::String("e \"f\"\n"))
        .expect("it is set");
    assert_eq!(edits.replacements().len(), 1);
    assert_eq!(edits.replacements()[0].range(), 9..10);
    assert_eq!(
        applied(text, &edits),
        "{ \"a\" : \"e \\\"f\\\"\\n\" ,\"c\":\"d\"}"
    );
}

#[test]
fn a_value_of_another_kind_is_replaced_whole() {
    for (text, value, written) in [
        (r#"{"a": null}"#, New::String("b"), r#"{"a": "b"}"#),
        (
            r#"{"a": "b"}"#,
            New::number("1.50").unwrap(),
            r#"{"a": 1.50}"#,
        ),
        (r#"{"a": [1, 2]}"#, New::Bool(false), r#"{"a": false}"#),
        (r#"{"a": 1}"#, New::Null, r#"{"a": null}"#),
        (r#"{"a": 1}"#, New::Bool(true), r#"{"a": true}"#),
        (r#"{"a": 1}"#, New::Array(vec![]), r#"{"a": []}"#),
        (r#"{"a": 1}"#, New::Object(vec![]), r#"{"a": {}}"#),
        ("[1]", New::String("x"), r#""x""#),
    ] {
        let path: &[Step<'_>] = if text.starts_with('[') {
            &[]
        } else {
            &[Step::Key("a")]
        };
        let edits = document(text).set(path, &value).expect("it is set");
        assert_eq!(applied(text, &edits), written);
    }
}

#[test]
fn a_value_that_says_the_same_is_left_as_it_is_written() {
    for (text, value) in [
        (r#"{"a": "\u0062"}"#, New::String("b")),
        (r#"{"a": 1.50}"#, New::number("1.50").unwrap()),
        (r#"{"a": true}"#, New::Bool(true)),
        (r#"{"a": false}"#, New::Bool(false)),
        (r#"{"a": null}"#, New::Null),
    ] {
        let edits = document(text)
            .set(&keys(&["a"]), &value)
            .expect("it is set");
        assert!(edits.is_empty(), "{text}");
    }
    // The same number spelled otherwise is what the caller asks for.
    let edits = document(r#"{"a": 1.50}"#)
        .set(&keys(&["a"]), &New::number("1.5").unwrap())
        .expect("it is set");
    assert_eq!(applied(r#"{"a": 1.50}"#, &edits), r#"{"a": 1.5}"#);
    let edits = document(r#"{"a": true}"#)
        .set(&keys(&["a"]), &New::Bool(false))
        .expect("it is set");
    assert_eq!(applied(r#"{"a": true}"#, &edits), r#"{"a": false}"#);
}

#[test]
fn of_two_members_with_one_key_the_last_is_set() {
    let text = r#"{"a": "b", "a": "b"}"#;
    let edits = document(text)
        .set(&keys(&["a"]), &New::String("c"))
        .expect("it is set");
    assert_eq!(applied(text, &edits), r#"{"a": "b", "a": "c"}"#);
}

#[test]
fn an_object_is_written_where_a_null_was_in_the_layout_around_it() {
    let text = "{\n  \"a\": null\n}";
    let value = New::Object(vec![("b", New::String("c"))]);
    let edits = document(text)
        .set(&keys(&["a"]), &value)
        .expect("it is set");
    assert_eq!(
        applied(text, &edits),
        "{\n  \"a\": {\n    \"b\": \"c\"\n  }\n}"
    );
    let text = "[\r\n\t1,\r\n\t2\r\n]";
    let value = New::Array(vec![
        New::number("3").unwrap(),
        New::Object(vec![("x", New::Null)]),
    ]);
    let edits = document(text)
        .set(&[Step::Index(1)], &value)
        .expect("it is set");
    assert_eq!(
        applied(text, &edits),
        "[\r\n\t1,\r\n\t[\r\n\t\t3,\r\n\t\t{\r\n\t\t\t\"x\": null\r\n\t\t}\r\n\t]\r\n]"
    );
}

#[test]
fn the_document_s_own_value_is_replaced_in_its_layout() {
    let value = New::Object(vec![("a", New::number("1").unwrap())]);
    let edits = document("\"x\"").set(&[], &value).expect("it is set");
    assert_eq!(applied("\"x\"", &edits), "{\n  \"a\": 1\n}");
    let edits = document("[1]").set(&[], &value).expect("it is set");
    assert_eq!(applied("[1]", &edits), "{\"a\": 1}");
}

#[test]
fn a_path_that_leads_nowhere_is_refused_where_it_stops() {
    let text = r#"{"a": "b", "c": {"d": "e"}, "f": [], "g": 1}"#;
    let document = document(text);
    for (path, kind, at) in [
        (vec![Step::Key("x")], Kind::NoPath, 0),
        (vec![Step::Key("c"), Step::Key("x")], Kind::NoPath, 16),
        (vec![Step::Key("a"), Step::Key("b")], Kind::Mismatch, 6),
        (vec![Step::Key("f"), Step::Index(0)], Kind::NoPath, 33),
        (vec![Step::Key("g"), Step::Key("h")], Kind::Mismatch, 42),
        (vec![Step::Index(0)], Kind::Mismatch, 0),
    ] {
        assert_eq!(
            refused(document.set(&path, &New::Null)),
            (kind, at),
            "{path:?}"
        );
    }
    for (path, kind, at) in [
        (vec![Step::Key("a"), Step::Key("b")], Kind::Mismatch, 6),
        (vec![Step::Key("f"), Step::Index(0)], Kind::NoPath, 33),
        (vec![Step::Key("g"), Step::Key("h")], Kind::Mismatch, 42),
        (vec![Step::Index(0)], Kind::Mismatch, 0),
        (vec![Step::Key("x"), Step::Index(0)], Kind::NoPath, 0),
        (
            vec![Step::Key("x"), Step::Key("y"), Step::Index(0)],
            Kind::NoPath,
            0,
        ),
    ] {
        assert_eq!(
            refused(document.put(&path, &New::Null)),
            (kind, at),
            "{path:?}"
        );
    }
}

#[test]
fn a_new_key_is_written_as_its_neighbours_are() {
    for (text, written) in [
        ("{}\n", "{\n  \"x\": {\n    \"y\": \"z\"\n  }\n}\n"),
        (
            "{\r\n}\r\n",
            "{\r\n  \"x\": {\r\n    \"y\": \"z\"\r\n  }\r\n}\r\n",
        ),
        (
            "{\n\n\t\"b\" : 1,\n\n\t\"a\" : 2\n}",
            "{\n\n\t\"b\" : 1,\n\n\t\"a\" : 2,\n\t\"x\" : {\n\t\t\"y\" : \"z\"\n\t}\n}",
        ),
        (
            "{\r\n \"a\": 1\r\n}",
            "{\r\n \"a\": 1,\r\n \"x\": {\r\n  \"y\": \"z\"\r\n }\r\n}",
        ),
        ("{\n\"a\":1\n}", "{\n\"a\":1,\n\"x\":{\n\"y\":\"z\"\n}\n}"),
        (r#"{"a":1}"#, r#"{"a":1,"x":{"y":"z"}}"#),
        (r#"{ "a": 1, "x": {} }"#, r#"{ "a": 1, "x": { "y": "z" } }"#),
        (
            "{ \"a\": 1\n, \"b\": 2\n}",
            "{ \"a\": 1\n, \"b\": 2\n, \"x\": { \"y\": \"z\" }\n}",
        ),
    ] {
        assert_eq!(put(text, &["x", "y"], "z"), written, "{text:?}");
    }
}

#[test]
fn the_caller_s_layout_is_used_where_the_document_shows_none() {
    let options = Options::new()
        .indent(crate::Indent::TAB)
        .line_end(crate::LineEnd::CrLf);
    let document = parse("{}", &options).expect("it is JSON");
    let edits = document
        .put(&keys(&["x", "y"]), &New::String("z"))
        .expect("it is put");
    assert_eq!(
        edits.apply("{}").expect("it fits"),
        "{\r\n\t\"x\": {\r\n\t\t\"y\": \"z\"\r\n\t}\r\n}"
    );
}

#[test]
fn keys_in_order_stay_in_order() {
    let text = "{\n  \"b\": 1,\n\n  \"d\": 2\n}";
    assert_eq!(
        put(text, &["c"], "x"),
        "{\n  \"b\": 1,\n  \"c\": \"x\",\n\n  \"d\": 2\n}"
    );
    assert_eq!(
        put(r#"{"b": 1, "d": 2}"#, &["a"], "x"),
        r#"{"a": "x", "b": 1, "d": 2}"#
    );
    assert_eq!(
        put(r#"{"b": 1, "d": 2}"#, &["e"], "x"),
        r#"{"b": 1, "d": 2, "e": "x"}"#
    );
    // One key is in no order yet, and keys out of order have none.
    assert_eq!(put(r#"{"b":1}"#, &["a"], "x"), r#"{"b":1,"a":"x"}"#);
    assert_eq!(
        put(r#"{"b": 1, "a": 2}"#, &["c"], "x"),
        r#"{"b": 1, "a": 2, "c": "x"}"#
    );
    // Leading commas stay leading.
    assert_eq!(
        put("{ \"a\": 1\n, \"c\": 2\n}", &["b"], "x"),
        "{ \"a\": 1\n, \"b\": \"x\"\n, \"c\": 2\n}"
    );
}

#[test]
fn what_the_document_escapes_is_escaped() {
    assert_eq!(
        put(r#"{"a":"\u00e9"}"#, &["é"], "/€😀"),
        r#"{"a":"\u00e9","\u00e9":"/\u20ac\ud83d\ude00"}"#
    );
    assert_eq!(
        put(r#"{"a":"\u00E9"}"#, &["b"], "€"),
        r#"{"a":"\u00E9","b":"\u20AC"}"#
    );
    assert_eq!(
        put(r#"{"a":"\/","b":"\u00e9 é"}"#, &["c"], "é/"),
        r#"{"a":"\/","b":"\u00e9 é","c":"é\/"}"#
    );
    assert_eq!(
        put(r#"{"a":"\u003c\u002f"}"#, &["b"], "</>"),
        r#"{"a":"\u003c\u002f","b":"\u003c\u002f>"}"#
    );
    assert_eq!(put(r#"{"a":"b"}"#, &["c"], "é/"), r#"{"a":"b","c":"é/"}"#);
}

#[test]
fn a_member_is_inserted_where_it_is_asked_for() {
    let text = "{\n  \"b\": 1,\n  \"a\": 2\n}";
    let document = document(text);
    let value = New::number("3").unwrap();
    for (index, written) in [
        (0, "{\n  \"x\": 3,\n  \"b\": 1,\n  \"a\": 2\n}"),
        (1, "{\n  \"b\": 1,\n  \"x\": 3,\n  \"a\": 2\n}"),
        (2, "{\n  \"b\": 1,\n  \"a\": 2,\n  \"x\": 3\n}"),
    ] {
        let edits = document
            .insert_at(&[], index, "x", &value)
            .expect("it fits");
        assert_eq!(applied(text, &edits), written, "{index}");
    }
    let found = refused(document.insert_at(&[], 3, "x", &value));
    assert_eq!(found, (Kind::NoPath, 0));
    let edits = document.insert(&[], "x", &value).expect("it fits");
    assert_eq!(
        applied(text, &edits),
        "{\n  \"b\": 1,\n  \"a\": 2,\n  \"x\": 3\n}"
    );
    let edits = parse("{\"a\": {}}", &Options::new())
        .expect("it is JSON")
        .insert_at(&keys(&["a"]), 0, "x", &value)
        .expect("it fits");
    assert_eq!(applied("{\"a\": {}}", &edits), "{\"a\": {\"x\": 3}}");
}

#[test]
fn a_member_is_inserted_only_into_an_object_that_lacks_its_key() {
    let text = r#"{"a": [], "b": {"c": 1}}"#;
    let document = document(text);
    let value = New::Null;
    assert_eq!(
        refused(document.insert(&keys(&["a"]), "x", &value)),
        (Kind::Mismatch, 6)
    );
    assert_eq!(
        refused(document.insert(&keys(&["b"]), "c", &value)),
        (Kind::KeyExists, 16)
    );
    assert_eq!(
        refused(document.insert_at(&keys(&["b"]), 0, "c", &value)),
        (Kind::KeyExists, 16)
    );
    assert_eq!(
        refused(document.insert(&keys(&["x"]), "c", &value)),
        (Kind::NoPath, 0)
    );
    assert_eq!(
        refused(document.insert(&[], "x", &New::Raw("+1"))),
        (Kind::Spelling, 0)
    );
}

#[test]
fn what_is_taken_out_takes_one_comma_and_its_space() {
    let text = "{\n  \"a\": 1,\n\n  \"b\": {\"c\": {\"d\": 2, \"e\": 3}},\n  \"f\": {}\n}";
    assert_eq!(
        removed(text, &keys(&["a"])),
        "{\n  \"b\": {\"c\": {\"d\": 2, \"e\": 3}},\n  \"f\": {}\n}"
    );
    assert_eq!(
        removed(text, &keys(&["b", "c", "d"])),
        text.replace("\"d\": 2, ", "")
    );
    assert_eq!(
        removed(text, &keys(&["b", "c", "e"])),
        text.replace(", \"e\": 3", "")
    );
    assert_eq!(
        removed(text, &keys(&["f"])),
        text.replace(",\n  \"f\": {}", "")
    );
    // The space before a member goes with it, an empty line too.
    assert_eq!(
        removed(text, &keys(&["b"])),
        "{\n  \"a\": 1,\n  \"f\": {}\n}"
    );
    // An object that is left empty stays.
    assert_eq!(
        removed(r#"{"a": {"b": {"c": 1}}, "d": 2}"#, &keys(&["a", "b", "c"])),
        r#"{"a": {"b": {}}, "d": 2}"#
    );
    assert_eq!(removed("{ \"a\": 1 }", &keys(&["a"])), "{ }");
    assert_eq!(removed("{\n  \"a\": 1\n}", &keys(&["a"])), "{\n}");
}

#[test]
fn every_member_with_the_key_is_taken_out_so_none_comes_back() {
    for (text, written) in [
        (r#"{"a": 1, "b": 2, "a": 3}"#, r#"{"b": 2}"#),
        (r#"{"a": 1, "a": 2, "b": 3}"#, r#"{"b": 3}"#),
        (r#"{"b": 1, "a": 2, "a": 3}"#, r#"{"b": 1}"#),
        (
            r#"{"b": 1, "a": 2, "c": 3, "a": 4, "d": 5}"#,
            r#"{"b": 1, "c": 3, "d": 5}"#,
        ),
        (r#"{"a": 1, "a": 2}"#, "{}"),
    ] {
        assert_eq!(removed(text, &keys(&["a"])), written, "{text}");
    }
}

#[test]
fn an_element_is_taken_out_with_one_comma() {
    let text = "[1, 2 , 3,\n 4]";
    for (index, written) in [
        (0, "[2 , 3,\n 4]"),
        (1, "[1, 3,\n 4]"),
        (2, "[1, 2 ,\n 4]"),
        (3, "[1, 2 , 3]"),
    ] {
        assert_eq!(removed(text, &[Step::Index(index)]), written, "{index}");
    }
    assert_eq!(removed("[ [] ]", &[Step::Index(0)]), "[ ]");
    // An element's index is its own, whatever another says.
    assert_eq!(removed("[1, 1]", &[Step::Index(1)]), "[1]");
}

#[test]
fn what_is_not_there_is_not_taken_out() {
    let text = r#"{"a": 1, "b": {}}"#;
    let document = document(text);
    for (path, kind) in [
        (keys(&["x"]), Kind::NoPath),
        (keys(&["b", "x"]), Kind::NoPath),
        (keys(&["a", "x"]), Kind::Mismatch),
        (vec![], Kind::NoPath),
    ] {
        assert_eq!(refused(document.remove(&path)).0, kind, "{path:?}");
    }
}

#[test]
fn a_key_is_renamed_between_its_own_quotes() {
    let text = "{\"a\" : 1, \"b\": 2}";
    let edits = document(text)
        .rename(&keys(&["a"]), "c/é")
        .expect("it is renamed");
    assert_eq!(edits.replacements()[0].range(), 2..3);
    assert_eq!(applied(text, &edits), "{\"c/é\" : 1, \"b\": 2}");
    let text = r#"{"\u00e0": 1}"#;
    let edits = document(text)
        .rename(&keys(&["à"]), "é")
        .expect("it is renamed");
    assert_eq!(applied(text, &edits), r#"{"\u00e9": 1}"#);
    let edits = document(text)
        .rename(&keys(&["à"]), "à")
        .expect("it is the same");
    assert!(edits.is_empty());
    // An escape of a letter of ASCII shows nothing of how the rest is written.
    let text = r#"{"\u0061": 1}"#;
    let edits = document(text)
        .rename(&keys(&["a"]), "é")
        .expect("it is renamed");
    assert_eq!(applied(text, &edits), r#"{"é": 1}"#);
}

#[test]
fn a_rename_that_would_change_what_a_reader_sees_is_refused() {
    let text = r#"{"a": 1, "b": [2], "a": 3, "c": 4}"#;
    let document = document(text);
    assert_eq!(
        refused(document.rename(&keys(&["c"]), "b")),
        (Kind::KeyExists, 9)
    );
    assert_eq!(
        refused(document.rename(&keys(&["a"]), "x")),
        (Kind::DuplicateKey, 1)
    );
    assert_eq!(
        refused(document.rename(&[Step::Key("b"), Step::Index(0)], "x")),
        (Kind::Mismatch, 15)
    );
    assert_eq!(refused(document.rename(&[], "x")), (Kind::NoPath, 0));
    assert_eq!(
        refused(document.rename(&keys(&["x"]), "y")),
        (Kind::NoPath, 0)
    );
}

#[test]
fn an_edit_that_would_pass_the_limits_is_refused() {
    let options = Options::new().limits(Limits::default().bytes(11).depth(2));
    let text = r#"{"a": [1]}"#;
    let document = parse(text, &options).expect("it is JSON");
    assert_eq!(
        refused(document.set(&keys(&["a"]), &New::String("abc"))),
        (Kind::TooLarge { most: 11 }, 6)
    );
    let edits = document
        .set(&keys(&["a"]), &New::String("a"))
        .expect("it fits");
    assert_eq!(applied(text, &edits), r#"{"a": "a"}"#);
    let edits = document
        .set(&keys(&["a"]), &New::String("ab"))
        .expect("it fits to the byte");
    assert_eq!(applied(text, &edits), r#"{"a": "ab"}"#);
    let deep = New::Array(vec![New::Array(vec![])]);
    assert_eq!(
        refused(document.set(&keys(&["a"]), &deep)),
        (Kind::TooDeep { most: 2 }, 6)
    );
    assert_eq!(
        refused(document.set(&[Step::Key("a"), Step::Index(0)], &New::Array(vec![]))),
        (Kind::TooDeep { most: 2 }, 7)
    );
    assert_eq!(
        refused(document.put(&keys(&["b", "c", "d"]), &New::Null)),
        (Kind::TooDeep { most: 2 }, 0)
    );
    assert_eq!(
        refused(document.insert(&[], "bb", &New::Null)),
        (Kind::TooLarge { most: 11 }, 9)
    );
    assert_eq!(
        refused(document.rename(&keys(&["a"]), "abcd")),
        (Kind::TooLarge { most: 11 }, 2)
    );
    // A key as long as the limits leave room for fits.
    assert!(document.rename(&keys(&["a"]), "ab").is_ok());
    let two = parse(
        r#"{"a": 1, "b": 2}"#,
        &Options::new().limits(Limits::default().bytes(20)),
    )
    .expect("it is JSON");
    assert_eq!(
        refused(two.insert_at(&[], 1, "x", &New::Null)),
        (Kind::TooLarge { most: 20 }, 8)
    );
    let empty = parse(
        "{}",
        &Options::new().limits(Limits::default().bytes(4).depth(1)),
    )
    .expect("it is JSON");
    assert_eq!(
        refused(empty.insert(&[], "a", &New::Null)),
        (Kind::TooLarge { most: 4 }, 1)
    );
}

#[test]
fn what_a_wide_indentation_would_nest_stops_at_the_bytes() {
    // The document indents by half its bytes, so each level written within
    // it is indented as wide as the document, and wider: what is written
    // stops once it passes the bytes, and is refused for them.
    let text = format!("{{\n{}\"a\": 1\n}}", " ".repeat(500_000));
    let document = document(&text);
    let limit = Limits::default().most_bytes();
    let names: Vec<String> = (0..60).map(|name| format!("k{name}")).collect();
    let mut path = vec![Step::Key("b")];
    path.extend(names.iter().map(|name| Step::Key(name.as_str())));
    let error = document.put(&path, &New::Null).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { most: limit });
    let nested = (0..60).fold(New::Null, |inner, _| New::Array(vec![inner]));
    let error = document.set(&keys(&["a"]), &nested).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { most: limit });
    let error = document.insert(&[], "b", &nested).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { most: limit });
}

#[test]
fn a_raw_value_is_put_in_as_it_is_written() {
    let text = "{\n  \"a\": 1\n}";
    let raw = New::Object(vec![("b", New::Raw("{\"c\" : [1,2], \"\\u00e9\": null}"))]);
    let edits = document(text).set(&keys(&["a"]), &raw).expect("it is set");
    assert_eq!(
        applied(text, &edits),
        "{\n  \"a\": {\n    \"b\": {\"c\" : [1,2], \"\\u00e9\": null}\n  }\n}"
    );
    let edits = document(text)
        .set(&keys(&["a"]), &New::Raw("1"))
        .expect("it is set");
    assert_eq!(applied(text, &edits), text);
}

#[test]
fn a_raw_value_must_be_one_json_value_and_nothing_around_it() {
    let text = r#"{"a": 1}"#;
    for raw in [
        "",
        " 1",
        "1 ",
        "01",
        "[1,]",
        "1 2",
        "{\"a\"}",
        "'a'",
        "\"\u{1}\"",
    ] {
        assert_eq!(
            refused(document(text).set(&keys(&["a"]), &New::Raw(raw))),
            (Kind::Spelling, 6),
            "{raw:?}"
        );
        // Refused where a number spelled wrong in its place is.
        let within = |value| New::Array(vec![value]);
        assert_eq!(
            refused(document(text).insert(&[], "b", &within(New::Raw(raw)))),
            refused(document(text).insert(&[], "b", &within(New::Raw("01")))),
            "{raw:?}"
        );
    }
}

#[test]
fn a_raw_value_is_held_to_the_limits_of_its_place() {
    let options = Options::new().limits(Limits::default().bytes(16).depth(3));
    let text = r#"{"a": [1]}"#;
    let document = parse(text, &options).expect("it is JSON");
    let two = New::Raw("[[]]");
    let edits = document.set(&keys(&["a"]), &two).expect("it fits");
    assert_eq!(applied(text, &edits), r#"{"a": [[]]}"#);
    assert_eq!(
        refused(document.set(&keys(&["a"]), &New::Array(vec![two.clone()]))),
        (Kind::TooDeep { most: 3 }, 6)
    );
    assert_eq!(
        refused(document.set(&[Step::Key("a"), Step::Index(0)], &two)),
        (Kind::TooDeep { most: 3 }, 7)
    );
    assert_eq!(
        refused(document.set(&keys(&["a"]), &New::Raw("\"a long string\""))),
        (Kind::TooLarge { most: 16 }, 6)
    );
    let long = "\"".to_owned() + &"a".repeat(20) + "\"";
    assert_eq!(
        refused(document.set(&keys(&["a"]), &New::Raw(&long))),
        (Kind::TooLarge { most: 16 }, 6)
    );
}

#[test]
fn objects_are_put_only_so_deep() {
    let deep = |depth: usize| "{\"a\":".repeat(depth - 1) + "{}" + &"}".repeat(depth - 1);
    let document = document("{}");
    let error = document
        .put(&keys(&["a"; 129]), &New::String("b"))
        .expect_err("too deep");
    assert_eq!(error.reason(), Kind::TooDeep { most: 128 });
    let edits = document
        .put(&keys(&["a"; 128]), &New::String("b"))
        .expect("it fits");
    let written = applied("{}", &edits);
    assert!(parse(&deep(128), &Options::new()).is_ok());
    assert_eq!(
        crate::parse(&written, &Options::new())
            .expect("it is JSON")
            .find(&keys(&["a"; 128]))
            .and_then(|node| node.as_str()),
        Some("b")
    );
}

#[test]
fn a_later_change_finds_what_an_earlier_one_made() {
    let mut text = "{}".to_owned();
    for (path, value) in [(["a", "b"], "1"), (["a", "c"], "2")] {
        text = put(&text, &path, value);
    }
    text = removed(&text, &keys(&["a", "b"]));
    assert_eq!(text, "{\n  \"a\": {\n    \"c\": \"2\"\n  }\n}");
}

#[test]
fn a_put_through_an_index_finds_it_and_never_adds_one() {
    let text = r#"{"a": [{"b": 1}]}"#;
    let path = [Step::Key("a"), Step::Index(0), Step::Key("c")];
    let edits = document(text)
        .put(&path, &New::Bool(true))
        .expect("it is put");
    // The object has no comma of its own, and the document none to follow.
    assert_eq!(applied(text, &edits), r#"{"a": [{"b": 1,"c": true}]}"#);
    let text = r#"{"a": [{"b": 1}], "d": 2}"#;
    let edits = document(text)
        .put(&path, &New::Bool(true))
        .expect("it is put");
    assert_eq!(
        applied(text, &edits),
        r#"{"a": [{"b": 1, "c": true}], "d": 2}"#
    );
    let text = r#"{"a": [{"b": 1}]}"#;
    let path = [Step::Key("x"), Step::Index(0)];
    assert_eq!(
        refused(document(text).put(&path, &New::Null)),
        (Kind::NoPath, 0)
    );
    let path = [Step::Key("a"), Step::Index(0), Step::Key("b")];
    let edits = document(text)
        .put(&path, &New::number("2").unwrap())
        .expect("it is set");
    assert_eq!(applied(text, &edits), r#"{"a": [{"b": 2}]}"#);
}
