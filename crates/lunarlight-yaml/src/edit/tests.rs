use super::places::{closing, trimmed};
use super::*;
use crate::{Limits, Yaml};

/// `text` with the scalar `path` names set to `value`, as a file read
/// within `options` sets it.
pub(super) fn set(
    text: &str,
    path: &[&str],
    value: Scalar<'_>,
    options: &Options,
) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.set(path, value)?;
    Ok(yaml.text().to_owned())
}

/// `text` with the scalar `path` names put as `value`, as a file read
/// within `options` puts it.
fn put(text: &str, path: &[&str], value: Scalar<'_>, options: &Options) -> Result<String, Error> {
    let mut yaml = Yaml::read(text, options)?;
    yaml.put(path, value)?;
    Ok(yaml.text().to_owned())
}

fn set_in(text: &str, path: &str, value: Scalar<'_>) -> Result<String, &'static str> {
    let path: Vec<&str> = if path.is_empty() {
        Vec::new()
    } else {
        path.split('.').collect()
    };
    set(text, &path, value, &Options::new()).map_err(|error| error.kind())
}

fn put_in(text: &str, path: &str, value: Scalar<'_>) -> Result<String, &'static str> {
    let path: Vec<&str> = path.split('.').collect();
    put(text, &path, value, &Options::new()).map_err(|error| error.kind())
}

/// A configuration a person keeps, with a comment for every setting.
const KEPT: &str = "\
# Where each curator is reached.
app-x:
  main:
    base_url: http://app-x:8001 # the address inside the stack
    api_key: old
    include:
      - template: app-x-defaults

# Film.
app-y:
  main:
    base_url: 'http://app-y:8002'
    api_key: \"old\"
";

#[test]
fn a_value_set_changes_its_own_bytes_and_no_others() {
    let written = set_in(
        KEPT,
        "app-x.main.base_url",
        Scalar::Text("http://other:8001"),
    )
    .unwrap();
    assert_eq!(
        written,
        KEPT.replace("http://app-x:8001 #", "http://other:8001 #"),
        "the comment after the value stays on its line"
    );
    let written = set_in(KEPT, "app-x.main.api_key", Scalar::Text("new")).unwrap();
    assert_eq!(written, KEPT.replacen("api_key: old", "api_key: new", 1));
}

#[test]
fn a_quoted_value_stays_in_its_quotes() {
    let written = set_in(KEPT, "app-y.main.base_url", Scalar::Text("http://it's:1")).unwrap();
    assert!(
        written.contains("base_url: 'http://it''s:1'\n"),
        "{written}"
    );
    let written = set_in(KEPT, "app-y.main.api_key", Scalar::Text("a\"b")).unwrap();
    assert!(written.contains("api_key: \"a\\\"b\"\n"), "{written}");
    let written = set_in(KEPT, "app-y.main.base_url", Scalar::Text("two\nlines")).unwrap();
    assert!(written.contains("base_url: \"two\\nlines\"\n"), "{written}");
}

#[test]
fn a_plain_value_is_quoted_where_it_would_read_as_something_else() {
    let cases = [
        ("yes", "yes"),
        ("true", "'true'"),
        ("12", "'12'"),
        ("~", "'~'"),
        ("", "''"),
        ("a: b", "'a: b'"),
        ("- item", "'- item'"),
        ("tab\there", "'tab\there'"),
        ("bell\u{7}", "\"bell\\a\""),
    ];
    for (value, spelled) in cases {
        let written = set_in("a: x\n", "a", Scalar::Text(value)).unwrap();
        assert_eq!(written, format!("a: {spelled}\n"), "{value:?}");
        let read = read(&written, &Options::new()).unwrap();
        assert_eq!(
            read.root().get("a").and_then(crate::Node::as_str),
            Some(value)
        );
    }
}

#[test]
fn a_text_yaml_1_1_reads_as_a_type_is_quoted_where_it_is_asked() {
    let options = Options::new().quoting(Quoting::Yaml11);
    let written = |text: &str, path: &[&str], value| put(text, path, value, &options).unwrap();
    let no = Scalar::Text("no");
    assert_eq!(written("a: yes\n", &["a"], no), "a: 'no'\n");
    assert_eq!(
        written("a: no # x\n", &["a"], no),
        "a: 'no' # x\n",
        "a plain `no` says no text to a reader of YAML 1.1"
    );
    for same in ["a: 'no'\n", "a: \"no\"\n", "a: |-\n  no\n"] {
        assert_eq!(written(same, &["a"], no), same);
    }
    assert_eq!(
        written("a: b\n", &["a"], Scalar::Text("b")),
        "a: b\n",
        "a plain text of both readers says what it says"
    );
    assert_eq!(written("a: b\n", &["on"], no), "a: b\n'on': 'no'\n");
    assert_eq!(written("a: b\n", &["a"], Scalar::Bool(false)), "a: false\n");
    assert_eq!(written("a: >\n  b\n", &["a"], no), "a: >-\n  no\n");
    assert_eq!(set_in("a: b\n", "a", no).unwrap(), "a: no\n");
}

#[test]
fn a_typed_value_is_written_plainly_whatever_was_there() {
    assert_eq!(
        set_in("a: 'x'\n", "a", Scalar::Integer(-8)).unwrap(),
        "a: -8\n"
    );
    assert_eq!(
        set_in("a: \"x\"\n", "a", Scalar::Bool(true)).unwrap(),
        "a: true\n"
    );
    assert_eq!(
        set_in("a: x\n", "a", Scalar::Bool(false)).unwrap(),
        "a: false\n"
    );
    assert_eq!(set_in("a: x\n", "a", Scalar::Null).unwrap(), "a: null\n");
}

#[test]
fn a_value_that_says_the_same_is_left_as_it_is() {
    for (text, value) in [
        ("a: 'x' # c\n", Scalar::Text("x")),
        ("a: \"\\x41\" # c\n", Scalar::Text("A")),
        ("a: ~\n", Scalar::Null),
        ("a: TRUE\n", Scalar::Bool(true)),
        ("a: 0x10\n", Scalar::Integer(16)),
    ] {
        assert_eq!(set_in(text, "a", value).unwrap(), text);
    }
    assert_eq!(
        set_in("a: '1'\n", "a", Scalar::Integer(1)).unwrap(),
        "a: 1\n"
    );
}

#[test]
fn a_value_written_as_nothing_is_written_after_its_colon() {
    assert_eq!(
        set_in("a:\nb: 1\n", "a", Scalar::Text("x")).unwrap(),
        "a: x\nb: 1\n"
    );
    assert_eq!(
        set_in("a: # why\n", "a", Scalar::Integer(1)).unwrap(),
        "a: 1 # why\n"
    );
    assert_eq!(
        set_in("- \n- b\n", "0", Scalar::Text("x")).unwrap(),
        "- x\n- b\n"
    );
    assert_eq!(
        set_in("-\n- b\n", "0", Scalar::Text("x")).unwrap(),
        "- x\n- b\n"
    );
    assert_eq!(
        set_in("{a: , b: 1}\n", "a", Scalar::Integer(2)).unwrap(),
        "{a: 2 , b: 1}\n"
    );
    assert_eq!(
        set_in("[a: ]\n", "0.a", Scalar::Integer(2)).unwrap(),
        "[a: 2 ]\n"
    );
}

#[test]
fn a_value_written_as_nothing_before_a_comment_is_parted_from_it() {
    assert_eq!(
        set_in("- # why\n- b\n", "0", Scalar::Integer(1)).unwrap(),
        "- 1 # why\n- b\n"
    );
}

#[test]
fn a_key_put_takes_the_column_of_an_explicit_key_s_question_mark() {
    assert_eq!(
        put_in("? a\n? b\nc:\n", "d", Scalar::Integer(1)).unwrap(),
        "? a\n? b\nc:\nd: 1\n"
    );
    assert_eq!(
        put_in("a:\n  ?\nb: c\n", "a.d", Scalar::Integer(1)).unwrap(),
        "a:\n  ?\n  d: 1\nb: c\n"
    );
}

#[test]
fn a_text_whose_reserved_directive_holds_more_than_ascii_is_edited_where_its_value_is() {
    assert_eq!(
        set_in("%FOO \u{1F600} b\n--- a\n", "", Scalar::Null).unwrap(),
        "%FOO \u{1F600} b\n--- null\n"
    );
    assert_eq!(
        set_in("%YAML 1.2 # \u{e9}\n--- a\n", "", Scalar::Null).unwrap(),
        "%YAML 1.2 # \u{e9}\n--- null\n"
    );
}

#[test]
fn a_value_written_as_nothing_with_no_place_after_it_is_refused() {
    assert_eq!(
        set_in("? a\nb: 1\n", "a", Scalar::Integer(1)),
        Err("no_path")
    );
    assert_eq!(set_in("{a}\n", "a", Scalar::Integer(1)), Err("no_path"));
    // The next key begins with a `:` that is no indicator.
    assert_eq!(
        set_in("? a\n:b: 1\n", "a", Scalar::Bool(true)),
        Err("no_path")
    );
    assert_eq!(
        set_in("? a\r\n:b *b:", "a", Scalar::Bool(true)),
        Err("no_path")
    );
    assert_eq!(set_in("---\n", "", Scalar::Integer(1)), Err("no_path"));
    assert_eq!(
        set_in("--- \n...\n", "", Scalar::Integer(1)),
        Err("no_path")
    );
    assert_eq!(
        set_in("---\n# alone", "", Scalar::Integer(1)),
        Err("no_path")
    );
    assert_eq!(
        set_in("? a\n", "a", Scalar::Null).unwrap(),
        "? a\n",
        "a null stays as it was"
    );
}

#[test]
fn a_value_written_as_nothing_is_not_written_after_a_colon_of_the_mapping_around() {
    // A key without a `:` ends its mapping, and the `:` that follows, less
    // deep than the mapping's keys, is that of a key written as nothing in
    // the mapping around: what is written after it is that key's value.
    for end in ["\n", "\r\n", "\r"] {
        let text = format!("a:{end}  ? k{end}: b{end}");
        for value in [Scalar::Integer(-12), Scalar::Bool(true), Scalar::Text("x")] {
            assert_eq!(set_in(&text, "a.k", value), Err("no_path"), "{text:?}");
            assert_eq!(put_in(&text, "a.k", value), Err("no_path"), "{text:?}");
        }
        assert_eq!(
            set_in(&text, "a.k", Scalar::Null),
            Ok(text.clone()),
            "a null stays as it was"
        );
    }
    // One column less deep than the mapping's keys is outside it.
    assert_eq!(
        set_in("x:\n  a:\n   ? k\n  : 1\n", "x.a.k", Scalar::Integer(2)),
        Err("no_path")
    );
    // A `:` at the column of the mapping's keys is the key's own.
    assert_eq!(
        set_in("x:\n  ? k\n  :\ny: 1\n", "x.k", Scalar::Integer(2)),
        Ok("x:\n  ? k\n  : 2\ny: 1\n".to_owned())
    );
    assert_eq!(
        set_in("? a\n:\nb: 1\n", "a", Scalar::Text("x")),
        Ok("? a\n: x\nb: 1\n".to_owned())
    );
    assert_eq!(
        put_in("? a\n:\nb: 1\n", "a", Scalar::Bool(false)),
        Ok("? a\n: false\nb: 1\n".to_owned())
    );
}

#[test]
fn a_key_with_no_colon_is_not_given_the_value_of_the_key_after_its_mapping() {
    // The text a fuzzer found: the key written as nothing after `?` ends
    // the mapping under `:ll-on`, and the `:` of the line after it is that
    // of a key written as nothing beside `:ll-on`, whose value is `:l`.
    let text = ":ll-on:\t\r  \t?\n:  :l";
    let options = Options::new()
        .limits(Limits::default().bytes(4096).depth(16))
        .values(1000);
    let document = read(text, &options).unwrap();
    let root = document.root();
    let inner = root.get(":ll-on").unwrap();
    assert!(inner.get("").is_some_and(crate::Node::is_null));
    assert_eq!(root.get("").and_then(crate::Node::as_str), Some(":l"));
    let path = [":ll-on", ""];
    for value in [Scalar::Integer(-12), Scalar::Bool(false), Scalar::Text("")] {
        let refused = set(text, &path, value, &options).map_err(|error| error.kind());
        assert_eq!(refused, Err("no_path"), "{value:?}");
    }
    assert_eq!(
        set(text, &path, Scalar::Null, &options).map_err(|error| error.kind()),
        Ok(text.to_owned())
    );
    // The value beside it is written where it stands.
    assert_eq!(
        set(text, &[""], Scalar::Integer(-12), &options).map_err(|error| error.kind()),
        Ok(":ll-on:\t\r  \t?\n:  -12".to_owned())
    );
}

#[test]
fn a_block_scalar_is_replaced_and_the_blank_lines_after_it_stay() {
    let text = "a: |\n  one\n  two\n\n# next\nb: 1\n";
    assert_eq!(
        set_in(text, "a", Scalar::Text("three")).unwrap(),
        "a: |-\n  three\n\n# next\nb: 1\n"
    );
    let text = "a: >\n  one\n  two\n\n# next\nb: 1\n";
    assert_eq!(
        set_in(text, "a", Scalar::Text("three")).unwrap(),
        "a: >-\n  three\n\n# next\nb: 1\n"
    );
}

#[test]
fn a_value_in_a_flow_collection_is_quoted_where_flow_reads_it_otherwise() {
    assert_eq!(
        set_in("a: {b: c}\n", "a.b", Scalar::Text("d,e")).unwrap(),
        "a: {b: 'd,e'}\n"
    );
    assert_eq!(
        set_in("a: [x, y]\n", "a.1", Scalar::Text("z")).unwrap(),
        "a: [x, z]\n"
    );
    // White space, or a comment and a line end, after the bracket.
    for text in [
        "a: [ x, y ]\n",
        "a: [ # c\n  x]\n",
        "a: [\tx]\n",
        "[\n x]\n",
    ] {
        let path = if text.starts_with('a') { "a.0" } else { "0" };
        assert_eq!(
            set_in(text, path, Scalar::Text("b, c")).unwrap(),
            text.replace('x', "'b, c'")
        );
    }
    // A block sequence whose item is in brackets is no flow collection.
    assert_eq!(
        set_in("a:\n- [x]\n- y\n", "a.1", Scalar::Text("b, c")).unwrap(),
        "a:\n- [x]\n- b, c\n"
    );
}

#[test]
fn the_document_itself_and_items_are_reached_by_the_path() {
    assert_eq!(set_in("old\n", "", Scalar::Text("new")).unwrap(), "new\n");
    let text = "- name: a\n  port: 1\n- name: b\n  port: 2\n";
    assert_eq!(
        set_in(text, "1.port", Scalar::Integer(3)).unwrap(),
        "- name: a\n  port: 1\n- name: b\n  port: 3\n"
    );
}

#[test]
fn a_path_that_leads_nowhere_is_refused_by_why() {
    assert_eq!(set_in("a: 1\n", "b", Scalar::Null), Err("no_path"));
    assert_eq!(set_in("a: [1]\n", "a.1", Scalar::Null), Err("no_path"));
    assert_eq!(set_in("a: [1]\n", "a.01", Scalar::Null), Err("mismatch"));
    assert_eq!(set_in("a: [1]\n", "a.x", Scalar::Null), Err("mismatch"));
    assert_eq!(set_in("a: 1\n", "a.b", Scalar::Null), Err("mismatch"));
    assert_eq!(set_in("a: {b: 1}\n", "a", Scalar::Null), Err("not_scalar"));
    assert_eq!(set_in("a: {b: 1}\n", "", Scalar::Null), Err("not_scalar"));
    assert_eq!(set_in("a: &x 1\nb: *x\n", "b", Scalar::Null), Err("shared"));
    assert_eq!(set_in("a: &x 1\nb: *x\n", "a", Scalar::Null), Err("shared"));
    assert_eq!(set_in("a: &x {c: 1}\n", "a.c", Scalar::Null), Err("shared"));
    assert_eq!(set_in("a: *x\n", "a", Scalar::Null), Err("syntax"));
    assert_eq!(set_in("# nothing\n", "a", Scalar::Null), Err("empty"));
}

#[test]
fn the_path_is_looked_for_past_values_beside_it() {
    let text = "a: &x [1, {b: 2}]\nc: *x\nd:\n  - e: |\n      f\n  - g\nh: i\n";
    assert_eq!(
        set_in(text, "h", Scalar::Text("j")).unwrap(),
        text.replace("h: i", "h: j")
    );
}

#[test]
fn a_key_put_is_added_after_the_last_member_of_its_mapping() {
    let written = put_in(KEPT, "app-x.main.quality", Scalar::Text("web")).unwrap();
    assert_eq!(
        written,
        KEPT.replace(
            "      - template: app-x-defaults\n",
            "      - template: app-x-defaults\n    quality: web\n"
        )
    );
    let written = put_in(KEPT, "app-z.main.api_key", Scalar::Text("k")).unwrap();
    assert_eq!(written, format!("{KEPT}app-z:\n  main:\n    api_key: k\n"));
}

#[test]
fn a_mapping_made_on_the_way_is_indented_as_the_text_indents() {
    let text = "a:\n    b: 1\n";
    assert_eq!(
        put_in(text, "a.c.d", Scalar::Integer(2)).unwrap(),
        "a:\n    b: 1\n    c:\n        d: 2\n"
    );
    assert_eq!(
        put_in("a: 1\n", "b.c", Scalar::Integer(2)).unwrap(),
        "a: 1\nb:\n  c: 2\n"
    );
}

#[test]
fn a_key_put_takes_the_text_s_line_end_and_ends_a_last_line_first() {
    assert_eq!(
        put_in("a: 1\r\n", "b", Scalar::Integer(2)).unwrap(),
        "a: 1\r\nb: 2\r\n"
    );
    assert_eq!(
        put_in("a: 1\rc: 3", "b", Scalar::Integer(2)).unwrap(),
        "a: 1\rc: 3\rb: 2\r"
    );
    assert_eq!(
        put_in("a: 1", "b", Scalar::Integer(2)).unwrap(),
        "a: 1\nb: 2\n"
    );
    // A text of two line ends takes its first line's.
    assert_eq!(
        put_in("a: 1\nc: 3\r\n", "b", Scalar::Integer(2)).unwrap(),
        "a: 1\nc: 3\r\nb: 2\n"
    );
    assert_eq!(
        put_in("a: 1\r\nc: 3\n", "b", Scalar::Integer(2)).unwrap(),
        "a: 1\r\nc: 3\nb: 2\r\n"
    );
    assert_eq!(
        put_in("a: 1 # c", "b", Scalar::Integer(2)).unwrap(),
        "a: 1 # c\nb: 2\n"
    );
}

#[test]
fn a_key_put_after_a_block_scalar_leaves_the_block_its_line_breaks() {
    let text = "m:\n  a: |+\n    x\n\n# after\n";
    assert_eq!(
        put_in(text, "m.b", Scalar::Integer(1)).unwrap(),
        "m:\n  a: |+\n    x\n\n  b: 1\n# after\n"
    );
}

/// A last line of white space with no line end after it is one of a
/// keeping block's line ends where it is as deep as the block's lines, or
/// where the block has no other line, and nothing otherwise: a key added
/// after it ends it where it is one, and takes its place where it is not.
#[test]
fn a_key_put_after_a_keeping_block_leaves_the_line_the_text_ends_in_as_it_reads() {
    let first = |text: &str| -> Option<String> {
        let document = read(text, &Options::new()).ok()?;
        let mut node = document.root();
        loop {
            node = match node.value() {
                crate::Value::Mapping(mapping) => mapping.members().next()?.1,
                crate::Value::Sequence(sequence) => sequence.items().next()?,
                _ => return node.as_str().map(str::to_owned),
            };
        }
    };
    for (text, path, written) in [
        ("a: >+\n\n  ", "b", "a: >+\n\nb: 1\n"),
        ("a: >+\n  ", "b", "a: >+\n  \nb: 1\n"),
        ("a: |+\n  x\n ", "b", "a: |+\n  x\nb: 1\n"),
        ("a: |+\n  x\n\n  ", "b", "a: |+\n  x\n\n  \nb: 1\n"),
        ("a: |+\n  x\n\t", "b", "a: |+\n  x\nb: 1\n\t"),
        ("a: |+\n  x\n  \t", "b", "a: |+\n  x\n  \t\nb: 1\n"),
        ("a: |\n  x\n ", "b", "a: |\n  x\n \nb: 1\n"),
        ("a: 1\n  ", "b", "a: 1\nb: 1\n  "),
        (
            "-\n   :        >+\n            \n   ",
            "0.new",
            "-\n   :        >+\n            \n   new: 1\n",
        ),
    ] {
        let put = put_in(text, path, Scalar::Integer(1)).unwrap();
        assert_eq!(put, written, "{text:?}");
        assert_eq!(first(&put), first(text), "{text:?}");
    }
}

#[test]
fn a_key_put_into_a_mapping_of_a_sequence_takes_the_column_of_its_keys() {
    let text = "- a: 1\n- b: 2\n";
    assert_eq!(
        put_in(text, "0.c", Scalar::Integer(3)).unwrap(),
        "- a: 1\n  c: 3\n- b: 2\n"
    );
    // The room after an item's dash is no step of the mappings'.
    assert_eq!(
        put_in("-   a: 1\n", "0.c.d", Scalar::Integer(3)).unwrap(),
        "-   a: 1\n    c:\n      d: 3\n"
    );
}

#[test]
fn a_key_put_into_a_text_with_no_document_starts_its_mapping() {
    assert_eq!(put_in("", "a", Scalar::Integer(1)).unwrap(), "a: 1\n");
    assert_eq!(
        put_in("# settings", "a.b", Scalar::Integer(1)).unwrap(),
        "# settings\na:\n  b: 1\n"
    );
    assert_eq!(
        put(" \n", &[], Scalar::Null, &Options::new()).map_err(|error| error.kind()),
        Err("empty")
    );
}

#[test]
fn a_new_key_is_quoted_where_it_would_read_as_something_else() {
    assert_eq!(
        put_in("a: 1\n", "<<", Scalar::Integer(2)).unwrap(),
        "a: 1\n'<<': 2\n"
    );
    assert_eq!(
        put_in("a: 1\n", "1", Scalar::Integer(2)).unwrap(),
        "a: 1\n'1': 2\n"
    );
    assert_eq!(
        put_in("a: 1\n", "b\nc", Scalar::Integer(2)).unwrap(),
        "a: 1\n\"b\\nc\": 2\n"
    );
}

#[test]
fn a_key_is_never_added_to_a_flow_mapping_or_an_item_to_a_sequence() {
    assert_eq!(put_in("a: {b: 1}\n", "a.c", Scalar::Null), Err("flow"));
    assert_eq!(put_in("a: [b: 1]\n", "a.0.c", Scalar::Null), Err("flow"));
    for text in ["a: { b: 1 }\n", "a: {\n  b: 1\n}\n", "a: { # c\n  b: 1 }\n"] {
        assert_eq!(put_in(text, "a.c", Scalar::Null), Err("flow"), "{text}");
    }
    assert_eq!(put_in("a: [1]\n", "a.1", Scalar::Null), Err("no_path"));
    assert_eq!(put_in("a: [1]\n", "a.x", Scalar::Null), Err("mismatch"));
    assert_eq!(put_in("a: 1\n", "a.b", Scalar::Null), Err("mismatch"));
}

#[test]
fn an_edit_that_would_pass_the_bounds_is_refused() {
    let options = Options::new().limits(Limits::default().bytes(8).depth(4));
    let refused = set("a: 1\n", &["a"], Scalar::Text("longer"), &options).unwrap_err();
    assert_eq!(refused.kind(), "too_large");
    let refused = set(
        "a: 1\n",
        &["a"],
        Scalar::Null,
        &Options::new().limits(Limits::default().bytes(2).depth(4)),
    );
    assert_eq!(refused.map_err(|error| error.kind()), Err("too_large"));
}

#[test]
fn keys_added_past_the_depth_are_refused_before_they_are_written() {
    let options = Options::new().limits(Limits::default().depth(3));
    let put_at = |text: &str, path: &[&str]| {
        put(text, path, Scalar::Integer(2), &options).map_err(|error| error.reason())
    };
    let deep = Err(Kind::TooDeep { limit: 3 });
    assert_eq!(
        put_at("a: 1\n", &["b", "c", "d"]).as_deref(),
        Ok("a: 1\nb:\n  c:\n    d: 2\n")
    );
    assert_eq!(put_at("a: 1\n", &["b", "c", "d", "e"]), deep);
    // The steps the text has count with those added.
    assert!(put_at("b:\n  c: 1\n", &["b", "x", "y"]).is_ok());
    assert_eq!(put_at("b:\n  c: 1\n", &["b", "x", "y", "z"]), deep);
    // Into a text that holds no document, every key is added.
    assert!(put_at("# c\n", &["b", "c", "d"]).is_ok());
    assert_eq!(put_at("# c\n", &["b", "c", "d", "e"]), deep);
    // A path far past it is refused before its lines are written.
    let far = vec!["k"; 100_000];
    let limit = Options::new().limits.most_depth();
    let refused = put("a: 1\n", &far, Scalar::Null, &Options::new()).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooDeep { limit });
    let refused = put("", &far, Scalar::Null, &Options::new()).unwrap_err();
    assert_eq!(refused.reason(), Kind::TooDeep { limit });
}

#[test]
fn a_key_longer_than_a_reader_takes_on_its_line_is_refused_before_it_is_written() {
    let put_at = |text: &str, path: &[&str], options: &Options| {
        put(text, path, Scalar::Integer(1), options).map_err(|error| error.reason())
    };
    let core = Options::new();
    let longest = "k".repeat(LONGEST_KEY);
    let longer = "k".repeat(LONGEST_KEY + 1);
    // As long as a reader takes on its line, the key is written and read
    // back; one character more, and the edit is refused.
    assert_eq!(
        put_at("a: 1\n", &[longest.as_str()], &core),
        Ok(format!("a: 1\n{longest}: 1\n"))
    );
    assert_eq!(
        put_at("a: 1\n", &[longer.as_str()], &core),
        Err(Kind::LongKey)
    );
    // A key on the way is held to it as the last is.
    assert_eq!(
        put_at("a: 1\n", &[longer.as_str(), "b"], &core),
        Err(Kind::LongKey)
    );
    // Its quotes count: an indicator first makes the key quoted.
    let quoted = format!("-{}", "k".repeat(LONGEST_KEY - 3));
    assert_eq!(
        put_at("a: 1\n", &[quoted.as_str()], &core),
        Ok(format!("a: 1\n'{quoted}': 1\n"))
    );
    let past = format!("-{}", "k".repeat(LONGEST_KEY - 2));
    assert_eq!(
        put_at("a: 1\n", &[past.as_str()], &core),
        Err(Kind::LongKey)
    );
    // So do the quotes a key is given for the readers the options name: a
    // number to YAML 1.1 is text to the core schema.
    let number = format!("1{}", "_1".repeat((LONGEST_KEY - 2) / 2));
    assert_eq!(number.len(), LONGEST_KEY - 1);
    assert!(put_at("a: 1\n", &[number.as_str()], &core).is_ok());
    let yaml11 = Options::new().quoting(Quoting::Yaml11);
    assert_eq!(
        put_at("a: 1\n", &[number.as_str()], &yaml11),
        Err(Kind::LongKey)
    );
    // Only the keys added are written: one the text has, however long, is
    // stepped through.
    let explicit = format!("? {longer}\n:\n  x: 1\n");
    assert!(put_at(&explicit, &[longer.as_str(), "y"], &core).is_ok());
    // Into a text that holds no document, at its end.
    let refused = put("# c\n", &[longer.as_str()], Scalar::Null, &core).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::LongKey, 4));
    assert_eq!(
        put_at("# c\n", &[longest.as_str()], &core),
        Ok(format!("# c\n{longest}: 1\n"))
    );
}

#[test]
fn keys_put_under_a_wide_indentation_stop_at_the_bytes() {
    // The text indents by half its bytes, so each key added is indented as
    // wide as the text, and wider: what is written stops once it passes the
    // bytes, and is refused for them at the byte the whole would be.
    let text = format!("a:\n{}b: 1\n", " ".repeat(500_000));
    let keys: Vec<String> = (0..60).map(|key| format!("k{key}")).collect();
    let mut path = vec!["a"];
    path.extend(keys.iter().map(String::as_str));
    let refused = put(&text, &path, Scalar::Null, &Options::new()).unwrap_err();
    let limit = Options::new().limits.most_bytes();
    // The text's two lines, and the first key's, end before that byte, and
    // the second key's indentation holds it.
    assert_eq!(
        (refused.reason(), refused.at(), refused.line()),
        (Kind::TooLarge { limit }, limit, 4)
    );
}

#[test]
fn keys_added_are_written_only_until_the_text_passes_its_bytes() {
    let text = "x: 1\n";
    let place = Place {
        column: 0,
        end: text.len(),
    };
    let keys = pieces(&["a", "b", "c"], &Scalar::Null.into());
    let layout = Layout::of(text, &events(text));
    let written = |bytes: usize| {
        let options = Options::new().limits(Limits::default().bytes(bytes));
        added(text, &place, &keys, layout, &options)
    };
    // What the text has before them counts: a line is written while the
    // whole is no longer than the bytes, as long as them included.
    assert_eq!(written(6), "x: 1\na:\n");
    assert_eq!(written(7), "x: 1\na:\n  b:\n");
}

#[test]
fn an_error_names_where_the_path_stops() {
    let refused = set("a:\n  b: 1\n", &["a", "c"], Scalar::Null, &Options::new()).unwrap_err();
    assert_eq!((refused.at(), refused.line()), (5, 2));
}

#[test]
fn a_scalar_shows_its_kind_and_not_what_it_says() {
    assert_eq!(format!("{:?}", Scalar::Text("secret")), "string");
    assert_eq!(format!("{:?}", Scalar::Integer(1)), "integer");
    assert_eq!(format!("{:?}", Scalar::Bool(true)), "bool");
    assert_eq!(format!("{:?}", Scalar::Null), "null");
    let tagged = Scalar::Tagged {
        tag: "!secret",
        text: "db",
    };
    assert_eq!(format!("{tagged:?}"), "tagged");
}

#[test]
fn the_helpers_answer_at_the_edges_of_a_text() {
    assert_eq!(index("0"), Some(0));
    assert_eq!(index("10"), Some(10));
    assert_eq!(index(""), None);
    for none in ["00", "01", "-1", "+1", "1a"] {
        assert_eq!(index(none), None, "{none}");
    }
    assert_eq!(index("99999999999999999999999"), Some(usize::MAX));
    assert_eq!(after_line("a", 0), 0);
    assert_eq!(after_line("a\nb", 1), 2);
    assert_eq!(line_end("a"), "\n");
    assert_eq!(line_end("a\nb\r\n"), "\n");
    assert_eq!(line_end("a\r\nb\n"), "\r\n");
    assert_eq!(line_end("a\rb\r\n"), "\r");
    assert_eq!(column("ab\ncd", 4), 1);
    assert_eq!(
        column("\u{feff}ab", 4),
        1,
        "a byte order mark is no part of its line"
    );
    assert_eq!(column("a\n\u{feff}\u{feff}b", 8), 0);
    assert_eq!(column("a\u{feff}b", 4), 4, "one past a line's start is");
    assert_eq!(trimmed("a \n\n", 4), 1);
}

#[test]
fn a_tagged_scalar_is_set_without_its_tag_where_tags_are_taken() {
    let options = Options::new().tags(true);
    let text = "db: !secret db_password # kept elsewhere\nhost: h\nempty: !e\n";
    let set_with =
        |path: &[&str], value| set(text, path, value, &options).map_err(|error| error.kind());
    assert_eq!(
        set_with(&["host"], Scalar::Text("g")).unwrap(),
        text.replace("host: h", "host: g")
    );
    assert_eq!(
        set_with(&["db"], Scalar::Text("hunter2")).unwrap(),
        text.replace("!secret db_password", "hunter2")
    );
    assert_eq!(
        set_with(&["db"], Scalar::Text("db_password")).unwrap(),
        text.replace("!secret db_password", "db_password"),
        "the same text without its tag is another value"
    );
    assert_eq!(
        set_with(&["empty"], Scalar::Integer(1)).unwrap(),
        text.replace("!e", "1")
    );
    assert_eq!(
        set(text, &["host"], Scalar::Text("g"), &Options::new()).map_err(|error| error.kind()),
        Err("tag")
    );
}

#[test]
fn a_quoted_value_keeps_the_comment_after_it() {
    assert_eq!(
        set_in("a: 'x' # c\n", "a", Scalar::Text("it's")).unwrap(),
        "a: 'it''s' # c\n"
    );
    assert_eq!(
        set_in("a: \"x\\\"\" # c\n", "a", Scalar::Text("y")).unwrap(),
        "a: \"y\" # c\n"
    );
    assert_eq!(
        set_in("a: 'x''y' # c\n", "a", Scalar::Text("z")).unwrap(),
        "a: 'z' # c\n"
    );
    let options = Options::new().tags(true);
    let text = "db: !secret 'x' # kept elsewhere\n";
    assert_eq!(
        set(text, &["db"], Scalar::Text("y"), &options).unwrap(),
        "db: 'y' # kept elsewhere\n"
    );
    assert_eq!(closing("'open", 0), None);
    assert_eq!(closing("x", 9), None);
}

/// A key put beside the first of a text that starts with a byte order mark
/// stands at the column of the keys, which the mark is no part of.
#[test]
fn a_key_is_put_at_the_column_of_keys_after_a_byte_order_mark() {
    let options = Options::new();
    assert_eq!(
        put("\u{feff}: :", &["new", "web"], Scalar::Text("x"), &options),
        Ok("\u{feff}: :\nnew:\n  web: x\n".to_owned())
    );
    assert_eq!(
        put("\u{feff}a: 1\n", &["b"], Scalar::Integer(2), &options),
        Ok("\u{feff}a: 1\nb: 2\n".to_owned())
    );
}

#[test]
fn a_key_is_added_to_its_own_mapping_after_a_block_a_key_less_indented_follows() {
    assert_eq!(
        put_in(
            "- a:\n    k: |\n  b:\n    k: x\n",
            "0.a.new",
            Scalar::Integer(1)
        ),
        Ok("- a:\n    k: |\n    new: 1\n  b:\n    k: x\n".to_owned())
    );
    assert_eq!(
        put_in("-\r a: \r  k: >\r b: 1\r", "0.a.new", Scalar::Integer(1)),
        Ok("-\r a: \r  k: >\r  new: 1\r b: 1\r".to_owned())
    );
    // White space that ends the text is no line a key follows on.
    assert_eq!(
        put_in("a:\n  k: |+\n    x\n   ", "a.new", Scalar::Integer(1)),
        Ok("a:\n  k: |+\n    x\n  new: 1\n".to_owned())
    );
    // Nor is a line whose indentation a tab follows: the parser ends the
    // block before it.
    assert_eq!(
        put_in(
            "a:\n  k: |\n    x\n  \t# c\nb: 1\n",
            "a.new",
            Scalar::Integer(1)
        ),
        Ok("a:\n  k: |\n    x\n  \t# c\n  new: 1\nb: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_after_a_key_written_as_nothing_in_an_indented_mapping() {
    // The text a fuzzer found: the last member of the mapping under `.` is
    // a key written as nothing, whose `:` has indentation alone before it.
    let text = ".!: \n?#?.!: \n.:\n .:\n :";
    let said = "\u{1}é😀";
    let options = Options::new()
        .limits(Limits::default().bytes(4096).depth(16))
        .values(1000)
        .quoting(Quoting::Yaml11);
    let written = put(text, &["new", said], Scalar::Text(said), &options).unwrap();
    assert_eq!(
        written,
        format!("{text}\nnew:\n \"\\x01é😀\": \"\\x01é😀\"\n"),
        "the keys go after the last line of the mapping before them"
    );
    let document = read(&written, &options).unwrap();
    let root = document.root();
    assert!(root.get(".!").is_some_and(crate::Node::is_null));
    assert!(root.get("?#?.!").is_some_and(crate::Node::is_null));
    let inner = root.get(".").unwrap();
    assert!(inner.get(".").is_some_and(crate::Node::is_null));
    assert!(
        inner.get("").is_some_and(crate::Node::is_null),
        "the key written as nothing stays in its own mapping"
    );
    let beside = root.get("new").and_then(|node| node.get(said));
    assert_eq!(beside.and_then(crate::Node::as_str), Some(said));
}

#[test]
fn a_key_is_added_after_a_value_written_as_nothing_on_a_line_of_the_mapping() {
    // A key written as nothing, in the mapping the key is added to.
    assert_eq!(
        put_in("a:\n  b: 1\n  :\nc: 2\n", "a.new", Scalar::Integer(1)),
        Ok("a:\n  b: 1\n  :\n  new: 1\nc: 2\n".to_owned())
    );
    // The `:` of a key after `?`, on a line of its own.
    assert_eq!(
        put_in("x:\n  ? a\n  :\ny: 1\n", "x.new", Scalar::Integer(1)),
        Ok("x:\n  ? a\n  :\n  new: 1\ny: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_before_what_is_less_indented_than_a_value_written_as_nothing() {
    // A key without a `:` has its value where the next thing is written,
    // which is a line of the mapping around its own.
    assert_eq!(
        put_in("x:\n  a:\n    ? k\n  b: 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n    ? k\n    new: 1\n  b: 1\n".to_owned())
    );
    assert_eq!(
        put_in("x:\n  a:\n   ? k\n  b: 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n   ? k\n   new: 1\n  b: 1\n".to_owned()),
        "one column less deep than the mapping's keys is outside it"
    );
    // So is a `:` there, which is the next mapping's key written as nothing
    // and no `:` of the key before it.
    assert_eq!(
        put_in("x:\n  a:\n   ? k\n  : 1\n", "x.a.new", Scalar::Integer(1)),
        Ok("x:\n  a:\n   ? k\n   new: 1\n  : 1\n".to_owned())
    );
    // An item written as nothing is in no mapping.
    assert_eq!(
        put_in(
            "x:\n  a:\n    k:\n      -\n  b: 1\n",
            "x.a.new",
            Scalar::Integer(1)
        ),
        Ok("x:\n  a:\n    k:\n      -\n    new: 1\n  b: 1\n".to_owned())
    );
}

#[test]
fn a_key_is_added_before_a_comment_a_block_ends_at() {
    // A block's span ends at a comment less indented than its lines, which
    // is deeper than the mapping's keys and no line of the block.
    assert_eq!(
        put_in(
            "a:\n  k: |\n    x\n   # c\nb: 1\n",
            "a.new",
            Scalar::Integer(1)
        ),
        Ok("a:\n  k: |\n    x\n  new: 1\n   # c\nb: 1\n".to_owned())
    );
}

#[test]
fn a_written_text_that_says_more_than_the_edit_is_not_kept() {
    let three = Tree::from(Scalar::Integer(3));
    let check = |text: &str, written: &str, at: Range<usize>, pieces: Vec<Piece<'_>>| {
        let made = Made {
            written: written.to_owned(),
            pieces,
            events: at,
            at: 0,
        };
        let document = text.starts_with('a');
        kept(&events(text), &made, document, Quoting::Core)
    };
    let text = "a: 1\nb: 2\n";
    // Of `a`'s value, the fifth event.
    let set = |written| check(text, written, 4..5, pieces(&[], &three));
    assert!(set("a: 3\nb: 2\n"));
    assert!(!set("a: 3\nb: 4\n"));
    assert!(!set("a: 1\nb: 3\n"));
    // Before the mapping's end, the eighth.
    let keys = |written, path: &[&str]| check(text, written, 7..7, inner(&pieces(path, &three)));
    assert!(keys("a: 1\nb: 2\nc: 3\n", &["c"]));
    assert!(!keys("a: 1\nb: 4\nc: 3\n", &["c"]));
    assert!(!keys("a: 1\nc: 3\nb: 2\n", &["c"]));
    assert!(!keys("a: 1\nb: 2\nc: 3\n", &["x"]));
    // Before the end of the stream, of a text that holds no document.
    let whole = |written| check("# none\n", written, 1..1, pieces(&["c"], &three));
    assert!(whole("# none\nc: 3\n"));
    assert!(!whole("# none\nc: 4\n"));
    assert!(!whole("# none\n- c\n"));
    assert!(!whole("# none\n"));
}

#[test]
fn a_mapping_with_a_key_twice_is_refused_once_it_is_read_back() {
    let one = || Tree::from(Scalar::Integer(1));
    let mut yaml = Yaml::read("a: 1\n", &Options::new()).unwrap();
    let twice = Tree::Mapping(vec![("k", one()), ("k", one())]);
    let refused = yaml.set(&["a"], twice).unwrap_err();
    assert_eq!(refused.reason(), Kind::DuplicateKey);
    assert_eq!(yaml.text(), "a: 1\n");
}

#[test]
fn a_key_is_put_before_the_member_at_an_index_or_after_the_last() {
    assert_eq!(Adds::Last.before(2), Ok(None));
    assert_eq!(Adds::Nothing.before(2), Ok(None));
    assert_eq!(Adds::At(0).before(2), Ok(Some(0)));
    assert_eq!(Adds::At(1).before(2), Ok(Some(1)));
    assert_eq!(Adds::At(2).before(2), Ok(None));
    assert_eq!(Adds::At(3).before(2), Err(Kind::NoPath));
    let options = Options::new();
    let mut yaml = Yaml::read("# none", &options).unwrap();
    let refused = yaml.put_at::<&str>(&[], 0, Scalar::Null).unwrap_err();
    assert_eq!((refused.reason(), refused.at()), (Kind::Empty, 6));
    yaml.put_at(&["b"], 0, Scalar::Null).unwrap();
    yaml.put_at(&["a"], 0, Scalar::Null).unwrap();
    assert_eq!(yaml.text(), "a: null\n# none\nb: null\n");
}

#[test]
fn a_key_is_added_after_a_key_written_as_nothing_whose_colon_starts_its_line() {
    for (text, written) in [
        (":", ":\nnew: 1\n"),
        ("a: 1\n:\nb: 2\n", "a: 1\n:\nb: 2\nnew: 1\n"),
        ("\r:", "\r:\rnew: 1\r"),
        (": \n\r", ": \nnew: 1\n\r"),
    ] {
        let put = put_in(text, "new", Scalar::Integer(1));
        assert_eq!(put.as_deref(), Ok(written), "{text:?}");
    }
}
