use std::fmt::Write as _;

use super::*;
use crate::{Limits, Node, Value};

/// The one document of `text`, within the default bounds.
fn document(text: &str) -> Document {
    read(text, &Options::new()).expect("it is read")
}

/// Why `text` is refused within the default bounds: the kind's name, the
/// byte and the line.
fn refused(text: &str) -> (&'static str, usize, usize) {
    refused_within(text, &Options::new())
}

fn refused_within(text: &str, options: &Options) -> (&'static str, usize, usize) {
    let error = read(text, options).expect_err("it is refused");
    (error.kind(), error.at(), error.line())
}

/// The value of `node`, written as flow YAML with every float marked, to
/// compare a whole tree at once.
fn shown(node: Node<'_>) -> String {
    match node.value() {
        Value::Null => "~".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Integer(value) => value.to_string(),
        Value::Float(value) => format!("{value:?}f"),
        Value::String(text) => format!("{text:?}"),
        Value::Sequence(sequence) => {
            let items: Vec<String> = sequence.items().map(shown).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Mapping(mapping) => {
            let members: Vec<String> = mapping
                .members()
                .map(|(key, value)| format!("{:?}: {}", key.name(), shown(value)))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

/// What `text` reads as, shown.
fn says(text: &str) -> String {
    shown(document(text).root())
}

/// Lists `n0` to `n{depth}`, `n0` of `width` values and each next one of
/// `width` aliases of the one before.
fn chain(width: usize, depth: usize) -> String {
    let mut text = format!("n0: &n0 [{}]\n", vec!["x"; width].join(","));
    for level in 1..=depth {
        let aliases = vec![format!("*n{}", level.saturating_sub(1)); width].join(",");
        writeln!(text, "n{level}: &n{level} [{aliases}]").unwrap();
    }
    text
}

/// The values of `node` once its aliases are expanded, keys included, as a
/// walk of the tree counts them.
fn spread(node: Node<'_>) -> usize {
    (match node.value() {
        Value::Sequence(sequence) => sequence.items().map(spread).sum(),
        Value::Mapping(mapping) => mapping
            .members()
            .map(|(_, value)| spread(value).saturating_add(1))
            .sum(),
        _ => 0,
    })
    .saturating_add(1)
}

#[test]
fn block_and_flow_collections_read_as_the_same_values() {
    let block = "name: deploy\nsteps:\n  - run: build\n    retries: 3\n  - run: test\nenv: {}\n";
    let flow = "{name: deploy, steps: [{run: build, retries: 3}, {run: test}], env: {}}";
    let expected = r#"{"name": "deploy", "steps": [{"run": "build", "retries": 3}, {"run": "test"}], "env": {}}"#;
    assert_eq!(says(block), expected);
    assert_eq!(says(flow), expected);
}

#[test]
fn a_plain_scalar_is_what_the_core_schema_says_and_a_quoted_one_is_text() {
    let text = "- null\n- ~\n-\n- true\n- FALSE\n- 12\n- -7\n- 0o17\n- 0x1f\n- 017\n- 1.5\n- 1e3\n- .inf\n\
                - -.INF\n- yes\n- no\n- on\n- off\n- 1_000\n- 1:30\n- 2001-12-14\n- 'null'\n- \"12\"\n- ''\n";
    assert_eq!(
        says(text),
        "[~, ~, ~, true, false, 12, -7, 15, 31, 17, 1.5f, 1000.0f, inff, -inff, \"yes\", \"no\", \
         \"on\", \"off\", \"1_000\", \"1:30\", \"2001-12-14\", \"null\", \"12\", \"\"]"
    );
    let nan = document(".nan");
    assert!(nan.root().as_f64().is_some_and(f64::is_nan));
}

#[test]
fn a_block_scalar_is_text_whatever_it_says() {
    assert_eq!(
        says("a: |\n  12\nb: >-\n  true\n  false\n"),
        r#"{"a": "12\n", "b": "true false"}"#
    );
    assert_eq!(says("|\n  null\n"), r#""null\n""#);
}

#[test]
fn a_key_is_the_text_its_scalar_says_however_it_is_written() {
    let text = "1: a\ntrue: b\n~: c\n\"quoted key\": d\n'null': e\n0x1f: f\n? explicit\n: g\n: h\n1.0: i\n";
    assert_eq!(
        says(text),
        r#"{"1": "a", "true": "b", "~": "c", "quoted key": "d", "null": "e", "0x1f": "f", "explicit": "g", "": "h", "1.0": "i"}"#
    );
    // `on` is the key GitHub's workflows have, and YAML 1.1 read as `true`.
    assert_eq!(says("on: push"), r#"{"on": "push"}"#);
    // A key too large to be an integer is still its text.
    assert_eq!(
        says("99999999999999999999: a"),
        r#"{"99999999999999999999": "a"}"#
    );
}

#[test]
fn an_alias_is_the_very_value_its_anchor_is_on() {
    let document =
        document("base: &base {region: eu, zones: [a, b]}\ncopy: *base\nlist: [*base, *base]\n");
    let root = document.root();
    assert_eq!(
        shown(root),
        r#"{"base": {"region": "eu", "zones": ["a", "b"]}, "copy": {"region": "eu", "zones": ["a", "b"]}, "list": [{"region": "eu", "zones": ["a", "b"]}, {"region": "eu", "zones": ["a", "b"]}]}"#
    );
    let base = root.get("base").expect("base");
    let copy = root.get("copy").expect("copy");
    assert_eq!(base.at(), 6);
    assert_eq!(copy.at(), 6, "the alias is the value at the anchor");
    // The root, the mapping, two texts in it, its list and the outer list.
    assert_eq!(document.len(), 7, "an alias writes no value");
    assert!(!document.is_empty());
}

#[test]
fn an_anchor_set_again_names_its_last_value_from_there_on() {
    assert_eq!(
        says("- &a one\n- *a\n- &a two\n- *a\n"),
        r#"["one", "one", "two", "two"]"#
    );
}

#[test]
fn an_anchor_may_be_on_a_scalar_a_null_a_collection_or_a_key() {
    assert_eq!(says("- &a\n- *a\n- &b 0x10\n- *b\n"), "[~, ~, 16, 16]");
    assert_eq!(says("&k 12: a\nb: *k\n"), r#"{"12": "a", "b": 12}"#);
    assert_eq!(
        says("&k 'null': a\nb: *k\n"),
        r#"{"null": "a", "b": "null"}"#
    );
    assert_eq!(
        says("a: &s [1, &i 2]\nb: *s\nc: *i\n"),
        r#"{"a": [1, 2], "b": [1, 2], "c": 2}"#
    );
    let document = document("&k key: a\nb: *k\n");
    assert_eq!(
        document.root().get("b").map(Node::at),
        Some(0),
        "the key's own place"
    );
}

#[test]
fn an_alias_inside_the_value_it_names_is_refused_where_it_is() {
    assert_eq!(refused("&a [*a]"), ("alias", 4, 1));
    assert_eq!(refused("a: &a\n  b: [1, *a]\n"), ("alias", 15, 2));
    assert_eq!(refused("&a {b: &b [c, {d: *a}]}"), ("alias", 18, 1));
}

#[test]
fn an_alias_to_an_anchor_no_document_sets_is_not_yaml() {
    assert_eq!(refused("a: *nowhere"), ("syntax", 3, 1));
    let stream = read_all("a: &x 1\n---\nb: *x\n", &Options::new()).expect_err("it is refused");
    assert_eq!(
        stream.reason(),
        Kind::Syntax,
        "an anchor ends with its document"
    );
    assert_eq!(stream.line(), 3);
}

#[test]
fn every_tag_is_refused_where_its_value_starts() {
    assert_eq!(refused("!!str 1"), ("tag", 0, 1));
    assert_eq!(refused("a: !!binary aGk="), ("tag", 3, 1));
    assert_eq!(refused("a:\n  - !custom [1]"), ("tag", 7, 2));
    assert_eq!(refused("! a"), ("tag", 0, 1));
    assert_eq!(refused("a: !!map {b: c}"), ("tag", 3, 1));
    assert_eq!(refused("!!str key: value"), ("tag", 0, 1));
    assert_eq!(
        refused("%TAG !e! tag:example.com,2000:\n--- !e!thing 1\n"),
        ("tag", 35, 2)
    );
    assert_eq!(
        refused("- !!python/object/apply:os.system [ls]"),
        ("tag", 2, 1)
    );
    // A tag on a key that is a sequence is a tag first.
    assert_eq!(refused("? !!seq [a]\n: b\n"), ("tag", 2, 1));
}

#[test]
fn a_merge_key_is_refused_and_a_quoted_one_is_a_key() {
    assert_eq!(
        refused("base: &base {a: 1}\nmore:\n  <<: *base\n  b: 2\n"),
        ("merge_key", 27, 3)
    );
    assert_eq!(refused("{<<: {a: 1}}"), ("merge_key", 1, 1));
    assert_eq!(
        says("\"<<\": 1\n'<<': 2\n".replace("'<<'", "x").as_str()),
        r#"{"<<": 1, "x": 2}"#
    );
    assert_eq!(says("'<<': 2"), r#"{"<<": 2}"#);
    // As a value it is text like any other.
    assert_eq!(says("a: <<"), r#"{"a": "<<"}"#);
    assert_eq!(says("[<<]"), r#"["<<"]"#);
}

#[test]
fn a_plain_merge_key_is_the_key_it_is_written_as_where_the_options_say_so() {
    let plain = Options::new().merge_keys(MergeKeys::Plain);
    let read_plainly = |text: &str| shown(read(text, &plain).expect("it is read").root());
    assert_eq!(
        read_plainly("base: &base {a: 1}\nmore:\n  <<: *base\n  b: 2\n"),
        r#"{"base": {"a": 1}, "more": {"<<": {"a": 1}, "b": 2}}"#
    );
    assert_eq!(read_plainly("{<<: [1, 2]}"), r#"{"<<": [1, 2]}"#);
    // Nothing merged, so a key beside it is no key twice.
    assert_eq!(
        read_plainly("a: &a {x: 1}\nb:\n  <<: *a\n  x: 2\n"),
        r#"{"a": {"x": 1}, "b": {"<<": {"x": 1}, "x": 2}}"#
    );
    // It is one key however it is written, and a key twice is refused.
    assert_eq!(
        refused_within("<<: 1\n<<: 2\n", &plain),
        ("duplicate_key", 6, 2)
    );
    assert_eq!(
        refused_within("'<<': 1\n<<: 2\n", &plain),
        ("duplicate_key", 8, 2)
    );
    // Setting the default again refuses it again.
    assert_eq!(
        refused_within("<<: 1\n", &plain.merge_keys(MergeKeys::Refused)),
        ("merge_key", 0, 1)
    );
    // The key is counted as any other is.
    assert_eq!(refused_within("{<<: 1}", &plain.values(1)).0, "too_many");
}

#[test]
fn a_key_that_is_no_scalar_is_refused_where_it_starts() {
    assert_eq!(refused("? [a, b]\n: c\n"), ("key", 2, 1));
    assert_eq!(refused("? {a: b}\n: c\n"), ("key", 2, 1));
    assert_eq!(refused("{[a]: b}"), ("key", 1, 1));
    assert_eq!(refused("a: &a x\n*a : y\n"), ("key", 8, 2));
    assert_eq!(refused("- &a x\n- {*a : y}\n"), ("key", 10, 2));
}

#[test]
fn a_key_twice_is_refused_at_the_second() {
    assert_eq!(refused("a: 1\nb: 2\na: 3\n"), ("duplicate_key", 10, 3));
    assert_eq!(refused("{a: 1, a: 2}"), ("duplicate_key", 7, 1));
    // The keys are compared as the text they say.
    assert_eq!(refused("1: a\n\"1\": b\n"), ("duplicate_key", 5, 2));
    assert_eq!(refused("a: 1\n'a': 2\n"), ("duplicate_key", 5, 2));
    assert_eq!(refused("~: 1\n~: 2\n"), ("duplicate_key", 5, 2));
    // In another mapping the same key is another key.
    assert_eq!(
        says("a: {a: {a: 1}}\nb: {a: 2}\n"),
        r#"{"a": {"a": {"a": 1}}, "b": {"a": 2}}"#
    );
    assert_eq!(says("- a: 1\n- a: 2\n"), r#"[{"a": 1}, {"a": 2}]"#);
    // What the core schema reads alike and writes otherwise is two keys.
    assert_eq!(
        says("1: a\n0x1: b\n1.0: c\n"),
        r#"{"1": "a", "0x1": "b", "1.0": "c"}"#
    );
}

#[test]
fn an_integer_past_64_bits_is_refused_and_a_quoted_one_is_text() {
    assert_eq!(refused("a: 9223372036854775808"), ("overflow", 3, 1));
    assert_eq!(refused("- 1\n- 0xffffffffffffffffff\n"), ("overflow", 6, 2));
    assert_eq!(
        refused("&k 99999999999999999999: a"),
        ("overflow", 0, 1),
        "an anchored key is a value too"
    );
    assert_eq!(
        says("a: 9223372036854775807"),
        r#"{"a": 9223372036854775807}"#
    );
    assert_eq!(
        says("a: -9223372036854775808"),
        r#"{"a": -9223372036854775808}"#
    );
    assert_eq!(
        says("a: '9223372036854775808'"),
        r#"{"a": "9223372036854775808"}"#
    );
    assert_eq!(
        says("a: 9223372036854775808.0"),
        r#"{"a": 9.223372036854776e18f}"#
    );
}

#[test]
fn a_text_that_is_not_yaml_is_refused_where_the_parser_stopped() {
    assert_eq!(refused("["), ("syntax", 1, 1));
    assert_eq!(refused("a: b: c"), ("syntax", 4, 1));
    assert_eq!(refused("a: 1\n b: 2\n").0, "syntax");
    assert_eq!(refused("x: \"\\ud83d\""), ("syntax", 3, 1));
    assert_eq!(refused("!undeclared!tag 1"), ("syntax", 0, 1));
    assert_eq!(refused("a:\n\t- b\n").0, "syntax");
    // A directive is for a document, and there is none.
    assert_eq!(refused("%YAML 1.2\n"), ("syntax", 10, 2));
    // The place is a byte, where the parser counts characters.
    assert_eq!(refused("é: [ü"), ("syntax", 7, 1));
    assert_eq!(refused("\u{feff}é: 1\nü: [\n"), ("syntax", 15, 3));
}

#[test]
fn a_text_with_no_document_is_empty_and_a_stream_of_none() {
    let texts = [
        ("", 1),
        ("\n", 2),
        ("# only a comment\n", 2),
        ("# no line end", 1),
        ("  \n\n", 3),
        ("\u{feff}", 1),
    ];
    for (text, line) in texts {
        assert_eq!(refused(text), ("empty", text.len(), line), "{text:?}");
        let stream = read_all(text, &Options::new()).expect("a stream");
        assert_eq!(stream.len(), 0, "{text:?}");
    }
}

#[test]
fn a_document_that_says_nothing_is_a_null() {
    for text in ["---\n", "---\n...\n", "--- # nothing\n", "%YAML 1.2\n---\n"] {
        let document = document(text);
        assert!(document.root().is_null(), "{text:?}");
        assert_eq!(document.len(), 1, "{text:?}");
    }
}

#[test]
fn a_second_document_is_refused_where_it_starts_and_a_stream_reads_each() {
    let text = "a: 1\n---\nb: 2\n--- c\n";
    assert_eq!(refused(text), ("documents", 5, 2));
    assert_eq!(refused("a\n...\nb\n"), ("documents", 6, 3));
    let stream = read_all(text, &Options::new()).expect("a stream");
    let shown: Vec<String> = stream
        .iter()
        .map(|document| shown(document.root()))
        .collect();
    assert_eq!(shown, [r#"{"a": 1}"#, r#"{"b": 2}"#, r#""c""#]);
    // One document, with its markers, is one document.
    assert_eq!(says("---\na: 1\n...\n"), r#"{"a": 1}"#);
    assert_eq!(says("%YAML 1.2\n---\na: 1\n"), r#"{"a": 1}"#);
}

#[test]
fn a_directive_for_yaml_1_1_changes_nothing() {
    assert_eq!(
        says("%YAML 1.1\n---\non: yes\noctal: 017\n"),
        r#"{"on": "yes", "octal": 17}"#
    );
}

#[test]
fn each_document_of_a_stream_has_its_own_values_and_anchors() {
    let stream = read_all("- &a x\n- *a\n---\n- &a y\n- *a\n", &Options::new()).expect("a stream");
    let shown: Vec<String> = stream
        .iter()
        .map(|document| shown(document.root()))
        .collect();
    assert_eq!(shown, [r#"["x", "x"]"#, r#"["y", "y"]"#]);
    assert_eq!(stream.iter().map(Document::len).collect::<Vec<_>>(), [2, 2]);
}

#[test]
fn a_text_longer_than_the_limit_is_refused_before_it_is_read() {
    let options = Options::new().limits(Limits::default().bytes(5).depth(4));
    assert_eq!(
        shown(read("a: 12", &options).expect("at the limit").root()),
        r#"{"a": 12}"#
    );
    assert_eq!(refused_within("a: 123", &options), ("too_large", 5, 1));
    // Not YAML, and too large comes first.
    assert_eq!(refused_within("[[[[[[", &options), ("too_large", 5, 1));
    let error = read("a: 123", &options).expect_err("too large");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 5 });
    assert_eq!(
        read_all("a: 123", &options)
            .expect_err("too large")
            .reason(),
        Kind::TooLarge { limit: 5 }
    );
}

#[test]
fn the_depth_is_the_collections_within_each_other() {
    let options = |depth| Options::new().limits(Limits::default().bytes(1024).depth(depth));
    assert_eq!(
        shown(read("12", &options(0)).expect("no depth").root()),
        "12"
    );
    assert_eq!(refused_within("[]", &options(0)), ("too_deep", 0, 1));
    assert_eq!(refused_within("{}", &options(0)), ("too_deep", 0, 1));
    assert!(read("[[], {}, [1]]", &options(2)).is_ok());
    assert_eq!(
        refused_within("[[], {}, [[1]]]", &options(2)),
        ("too_deep", 10, 1)
    );
    assert_eq!(
        refused_within("a:\n  b:\n    c: 1\n", &options(2)),
        ("too_deep", 12, 3)
    );
    assert!(read("a:\n  b:\n    c: 1\n", &options(3)).is_ok());
    let error = read("[[[]]]", &options(2)).expect_err("too deep");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 2 });
    // The default is 64.
    let deep = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(read(&deep(64), &Options::new()).is_ok());
    assert_eq!(refused(&deep(65)), ("too_deep", 64, 1));
}

#[test]
fn an_alias_is_as_deep_as_the_value_it_names() {
    let options = |depth| Options::new().limits(Limits::default().bytes(1024).depth(depth));
    // The anchored value is one level, and is named two levels down.
    let text = "a: &a [1]\nb: [*a]\n";
    assert!(read(text, &options(3)).is_ok());
    assert_eq!(refused_within(text, &options(2)), ("too_deep", 14, 2));
    assert_eq!(
        read(text, &options(2)).expect_err("too deep").reason(),
        Kind::TooDeep { limit: 2 }
    );
    // An anchor inside another spans what is below it, and no more.
    let text = "a: &a [&b [[1]], 2]\nc: [[*b]]\n";
    assert!(read(text, &options(5)).is_ok());
    assert_eq!(refused_within(text, &options(4)), ("too_deep", 25, 2));
    // What was deep inside a value that closed counts for the anchor
    // around it.
    let text = "a: &a [&b [[1]], 2]\nd: [[*a]]\n";
    assert!(read(text, &options(6)).is_ok());
    assert_eq!(refused_within(text, &options(5)), ("too_deep", 25, 2));
    // And for the one around that, though nothing deep follows in it.
    let text = "a: &a [[[1]], 2]\nd: [*a]\n";
    assert!(read(text, &options(5)).is_ok());
    assert_eq!(refused_within(text, &options(4)), ("too_deep", 21, 2));
    // A scalar an alias names is no deeper than a scalar.
    assert!(read("- &a 1\n- *a\n", &options(1)).is_ok());
    // Each line is one level deeper than the last, in a text that is
    // never more than two deep as it is written.
    let mut nest = "n0: &n0 [x]\n".to_owned();
    for level in 1..=70 {
        writeln!(nest, "n{level}: &n{level} [*n{}]", level - 1).unwrap();
    }
    assert_eq!(refused(&nest).0, "too_deep");
    assert_eq!(
        read(&nest, &Options::new()).expect_err("too deep").line(),
        64
    );
}

#[test]
fn every_scalar_collection_and_key_is_a_value_counted_once_per_alias() {
    let options = |values| Options::new().values(values);
    // The root, two keys, a sequence of two and a scalar: 1 + 2 + 3 + 1.
    let text = "a: [1, 2]\nb: 3\n";
    assert!(read(text, &options(7)).is_ok());
    assert_eq!(refused_within(text, &options(6)), ("too_many", 13, 2));
    assert_eq!(
        refused_within(text, &options(5)),
        ("too_many", 10, 2),
        "a key is a value"
    );
    assert_eq!(refused_within(text, &options(0)), ("too_many", 0, 1));
    assert!(read("1", &options(1)).is_ok());
    // An alias counts every value of what it names: 1 + 1 + 3, then 1 + 3.
    let text = "a: &a [1, 2]\nb: *a\n";
    assert!(read(text, &options(9)).is_ok());
    assert_eq!(refused_within(text, &options(8)), ("too_many", 16, 2));
    let error = read(text, &options(8)).expect_err("too many");
    assert_eq!(error.reason(), Kind::TooMany { limit: 8 });
}

#[test]
fn an_alias_bomb_is_counted_as_it_is_read_and_refused_at_the_alias_that_passes_the_bound() {
    let small = chain(10, 2);
    let document = document(&small);
    assert_eq!(
        spread(document.root()),
        1 + (1 + 11) + (1 + 111) + (1 + 1111)
    );
    assert!(
        read(&small, &Options::new().values(1237)).is_ok(),
        "exactly what a walk counts"
    );
    assert_eq!(
        refused_within(&small, &Options::new().values(1236)).0,
        "too_many"
    );
    // The mapping, a list of ten and two lists more are written, whatever
    // they expand to.
    assert_eq!(document.len(), 1 + 11 + 1 + 1);

    let bomb = chain(10, 20);
    assert!(
        10_usize.checked_pow(20).is_none(),
        "more values than a count holds"
    );
    assert!(bomb.len() < 1300, "in a text of a kilobyte");
    let error = read(&bomb, &Options::new()).expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooMany { limit: 100_000 });
    assert_eq!(error.line(), 5, "at the line that names a hundred thousand");
    // The default is a hundred thousand, to the value: the root, a list of
    // 99 and itself, 998 aliases of it, and what is left.
    let hundred = format!("&a [{}]", vec!["x"; 99].join(", "));
    let filled = |rest: usize| {
        let items = [vec![hundred.as_str()], vec!["*a"; 998], vec!["x"; rest]].concat();
        format!("[{}]\n", items.join(", "))
    };
    let exact = read(&filled(99), &Options::new()).expect("at the default");
    assert_eq!(spread(exact.root()), 100_000);
    assert_eq!(refused(&filled(100)).0, "too_many");
    // A caller that allows any number is not overflowed either.
    let boundless = Options::new()
        .values(usize::MAX)
        .limits(Limits::default().bytes(usize::MAX).depth(usize::MAX));
    let wide = chain(10, 80);
    assert_eq!(
        read(&wide, &boundless).map(|document| document.len()).ok(),
        Some(1 + 11 + 80)
    );
}

#[test]
fn the_text_the_values_say_is_bounded_with_each_alias_counted_again() {
    let options = |bytes| Options::new().limits(Limits::default().bytes(bytes).depth(8));
    // Keys `a` and `b` and the text `0123456789`, twice: 1 + 10 + 1 + 10.
    let text = "a: &a 0123456789\nb: *a\n";
    assert_eq!(text.len(), 23);
    assert!(read(text, &options(23)).is_ok());
    let text = "a: &a 0123456789\nb: [*a, *a]\n";
    assert_eq!(text.len(), 29);
    assert!(read(text, &options(32)).is_ok(), "32 bytes of text in 29");
    assert_eq!(refused_within(text, &options(31)), ("too_long", 25, 2));
    assert_eq!(refused_within(text, &options(29)), ("too_long", 25, 2));
    let error = read(text, &options(31)).expect_err("too long");
    assert_eq!(error.reason(), Kind::TooLong { limit: 31 });
    // A megabyte of text named a hundred times is a hundred megabytes.
    let long = format!(
        "a: &a {}\nb: [{}]\n",
        "x".repeat(20_000),
        vec!["*a"; 99].join(", ")
    );
    assert_eq!(refused(&long).0, "too_long");
    // A collection an alias names counts the text of all it holds.
    let text = "a: &a [0123456789, {k: 0123456789}]\nb: *a\n";
    assert!(read(text, &options(44)).is_ok());
    assert_eq!(refused_within(text, &options(43)), ("too_long", 39, 2));
}

#[test]
fn the_bounds_are_those_of_the_whole_stream() {
    let text = "[1, 2]\n---\n[3, 4]\n";
    assert!(read_all(text, &Options::new().values(6)).is_ok());
    let error = read_all(text, &Options::new().values(5)).expect_err("too many");
    assert_eq!(
        (error.kind(), error.at(), error.line()),
        ("too_many", 15, 3)
    );
    let text = "abcdef\n---\nghijkl\n";
    assert!(
        read_all(
            text,
            &Options::new().limits(Limits::default().bytes(18).depth(1))
        )
        .is_ok()
    );
    // Ten bytes in the first document, and forty in the second.
    let text = "&a abcdefghij\n--- [&b klmnopqrst, *b, *b, *b]\n";
    assert_eq!(text.len(), 46);
    assert!(
        read_all(
            text,
            &Options::new().limits(Limits::default().bytes(50).depth(1))
        )
        .is_ok()
    );
    let error = read_all(
        text,
        &Options::new().limits(Limits::default().bytes(49).depth(1)),
    )
    .expect_err("long");
    assert_eq!(
        (error.kind(), error.at(), error.line()),
        ("too_long", 42, 2)
    );
}

#[test]
fn where_a_value_is_refused_for_more_than_one_reason_the_order_is_fixed() {
    let tight = Options::new()
        .values(0)
        .limits(Limits::default().bytes(64).depth(0));
    // A tag before everything else.
    assert_eq!(
        refused_within("!!int 99999999999999999999", &tight).0,
        "tag"
    );
    assert_eq!(refused_within("? !!seq [a]\n: b", &Options::new()).0, "tag");
    // A key's own faults before the bounds.
    assert_eq!(
        refused_within("{a: 1, a: 2}", &Options::new().values(3)).0,
        "duplicate_key"
    );
    assert_eq!(
        refused_within("{<<: 1}", &Options::new().values(1)).0,
        "merge_key"
    );
    assert_eq!(
        refused_within(
            "{[a]: 1}",
            &Options::new().limits(Limits::default().bytes(64).depth(1))
        )
        .0,
        "key"
    );
    // The values, then the text, then the depth.
    assert_eq!(refused_within("[abc]", &tight).0, "too_many");
    // Six bytes of text, named seven times over in fewer bytes.
    let text = "- &a abcdef\n- *a\n- *a\n- *a\n- *a\n- *a\n- *a\n- *a\n";
    assert_eq!(text.len(), 47);
    let within = |values| {
        Options::new()
            .limits(Limits::default().bytes(47).depth(1))
            .values(values)
    };
    assert_eq!(refused_within(text, &within(8)), ("too_many", 44, 8));
    assert_eq!(refused_within(text, &within(9)), ("too_long", 44, 8));
    // Twelve bytes, named again where the alias is three deep.
    let text = "- &a [abcdefghijkl]\n- *a\n- [*a]\n";
    assert_eq!(text.len(), 32);
    let within = |bytes| Options::new().limits(Limits::default().bytes(bytes).depth(2));
    assert_eq!(refused_within(text, &within(31)).0, "too_large");
    assert_eq!(refused_within(text, &within(32)), ("too_long", 28, 3));
    assert_eq!(refused_within(text, &within(35)), ("too_long", 28, 3));
    assert_eq!(refused_within(text, &within(36)), ("too_deep", 28, 3));
    // A bound before an integer too large.
    assert_eq!(
        refused_within("[99999999999999999999]", &Options::new().values(1)).0,
        "too_many"
    );
    // The first fault in the text is the one named.
    assert_eq!(refused("a: !!str 1\na: 2\n").0, "tag");
    assert_eq!(refused("a: 1\na: !!str 2\n").0, "duplicate_key");
}

#[test]
fn a_place_is_a_byte_in_a_text_that_is_not_ascii() {
    let document = document("é: ü\nb: [ï, 2]\n");
    let root = document.root();
    let places: Vec<(String, usize, usize)> = match root.value() {
        Value::Mapping(mapping) => mapping
            .members()
            .map(|(key, value)| (key.name().to_owned(), key.at(), value.at()))
            .collect(),
        _ => Vec::new(),
    };
    assert_eq!(places, [("é".to_owned(), 0, 4), ("b".to_owned(), 7, 10)]);
    assert_eq!(
        root.get("b").and_then(|list| list.item(1)).map(Node::at),
        Some(15)
    );
    assert_eq!(refused("é: 1\né: 2\n"), ("duplicate_key", 6, 2));
    // A byte order mark is a character the parser counts and no value.
    assert_eq!(says("\u{feff}a: 1"), r#"{"a": 1}"#);
    assert_eq!(refused("\u{feff}a: 1\na: 2\n"), ("duplicate_key", 8, 2));
}

#[test]
fn outside_a_mapping_no_key_is_awaited_kept_or_repeated() {
    let mut building = Building::default();
    assert!(!building.awaits_key());
    assert!(building.fresh("a"));
    assert!(building.fresh("a"), "nothing keeps it");
    building.key("a", 3);
    assert!(building.open.is_empty());
    let node = building.node(5, Held::Bool(true));
    building.put(node);
    assert_eq!((node, building.root), (0, 0));
    let second = building.node(9, Held::Null);
    building.put(second);
    assert_eq!(building.root, 1);
    assert_eq!(
        building.anchored(7).err(),
        Some(Kind::Syntax),
        "an anchor nothing here has"
    );
    let document = building.finish();
    assert_eq!(document.len(), 2);
    assert_eq!(document.root().at(), 9);
}

#[test]
fn an_end_with_nothing_open_changes_nothing() {
    let mut reader = Reader {
        text: "",
        options: Options::new(),
        spent: Spread::default(),
        document: Building::default(),
    };
    reader.close();
    assert_eq!(reader.take(Event::SequenceEnd, 0), Ok(()));
    assert!(reader.document.nodes.is_empty());
    assert_eq!(reader.spent.values, 0);
    for event in [
        Event::StreamStart,
        Event::StreamEnd,
        Event::Nothing,
        Event::DocumentStart(true),
        Event::DocumentEnd,
    ] {
        assert_eq!(reader.take(event, 0), Ok(()));
    }
    assert_eq!(reader.spent.values, 0);
}

#[test]
fn a_tagged_scalar_is_text_kept_with_its_tag_where_tags_are_taken() {
    let options = Options::new().tags(true);
    let text =
        "db: !secret db_password\nport: !!int 5\nv: !<tag:x,2026:y> 'z'\na: &n !e\nb: !f &m q\n";
    let document = read(text, &options).expect("it is read");
    let root = document.root();
    let tagged = |key: &str| root.get(key).map(|node| (node.tag(), node.as_str()));
    assert_eq!(tagged("db"), Some((Some("!secret"), Some("db_password"))));
    assert_eq!(tagged("port"), Some((Some("!!int"), Some("5"))));
    assert_eq!(tagged("v"), Some((Some("!<tag:x,2026:y>"), Some("z"))));
    assert_eq!(tagged("a"), Some((Some("!e"), Some(""))));
    assert_eq!(tagged("b"), Some((Some("!f"), Some("q"))));
    assert_eq!(root.tag(), None);
    let flow = read("[!a b, !c d]", &options).expect("it is read");
    assert_eq!(flow.root().item(1).and_then(Node::tag), Some("!c"));
    assert_eq!(
        read("!k a: b", &options)
            .expect("a tagged key is its text")
            .root()
            .get("a")
            .and_then(Node::as_str),
        Some("b")
    );
}

#[test]
fn a_tag_is_refused_where_tags_are_not_taken_and_on_a_collection_always() {
    assert_eq!(refused("a: !secret b").0, "tag");
    let options = Options::new().tags(true);
    assert_eq!(refused_within("a: !!map {b: 1}", &options).0, "tag");
    assert_eq!(refused_within("a: !s [1]", &options).0, "tag");
}

#[test]
fn a_written_tag_is_found_among_its_properties() {
    assert_eq!(written_tag("&a !t x", 0), Some("!t"));
    assert_eq!(written_tag("&a\n  !t x", 0), Some("!t"));
    assert_eq!(written_tag("&a x", 0), None);
    assert_eq!(written_tag("!<a b>", 0), Some("!<a b>"));
    assert_eq!(written_tag("!<open", 0), Some("!<open"));
    assert_eq!(written_tag("x", 9), None);
}
