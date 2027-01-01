use super::*;

fn text(value: &str, old: Option<ScalarStyle>) -> String {
    scalar(Scalar::Text(value), old, false, Quoting::Core)
}

#[test]
fn plain_text_stays_plain() {
    for value in [
        "web",
        "http://x:8989/a",
        "a b",
        "a#b",
        "a:b",
        "yes",
        "1:30",
        "<<",
        "-x",
    ] {
        let written = text(value, Some(ScalarStyle::Plain));
        let expected = if value == "-x" { "'-x'" } else { value };
        assert_eq!(written, expected, "{value}");
    }
}

#[test]
fn text_a_reader_would_take_for_something_else_is_quoted() {
    for (value, spelled) in [
        ("null", "'null'"),
        ("1e3", "'1e3'"),
        ("0x1f", "'0x1f'"),
        (" a", "' a'"),
        ("a ", "'a '"),
        ("a:", "'a:'"),
        ("a #b", "'a #b'"),
        ("...", "'...'"),
        ("it's", "it's"),
        ("'q'", "'''q'''"),
        ("@x", "'@x'"),
    ] {
        assert_eq!(text(value, None), spelled, "{value}");
    }
}

#[test]
fn in_a_flow_collection_its_punctuation_is_quoted() {
    let written = |value, flow| scalar(Scalar::Text(value), None, flow, Quoting::Core);
    assert_eq!(written("a,b", true), "'a,b'");
    assert_eq!(written("a:b", true), "'a:b'");
    assert_eq!(written("a,b", false), "a,b");
}

#[test]
fn what_does_not_stand_as_itself_is_escaped_in_double_quotes() {
    let all = "\"\\\0\u{7}\u{8}\t\n\u{B}\u{C}\r\u{1B}\u{1}\u{7F}\u{85}\u{2028}\u{FEFF}\u{FFFE}é";
    assert_eq!(
        text(all, None),
        "\"\\\"\\\\\\0\\a\\b\\t\\n\\v\\f\\r\\e\\x01\\x7f\\x85\\u2028\\ufeff\\ufffeé\""
    );
    assert_eq!(text("plain", Some(ScalarStyle::DoubleQuoted)), "\"plain\"");
    assert_eq!(text("x\ny", Some(ScalarStyle::SingleQuoted)), "\"x\\ny\"");
    assert_eq!(text("x", Some(ScalarStyle::SingleQuoted)), "'x'");
    assert_eq!(text("x", Some(ScalarStyle::Literal)), "x");
}

#[test]
fn a_key_is_plain_unless_it_would_read_otherwise() {
    let key = |name| key(name, false, Quoting::Core);
    assert_eq!(key("name"), "name");
    assert_eq!(key("<<"), "'<<'");
    assert_eq!(key("true"), "'true'");
    assert_eq!(key("on"), "on");
    assert_eq!(key(""), "''");
    assert_eq!(key("a\u{1}"), "\"a\\x01\"");
    assert_eq!(key("a,b"), "a,b");
    assert_eq!(super::key("a,b", true, Quoting::Core), "'a,b'");
}

#[test]
fn a_tag_is_what_yaml_writes_as_one() {
    for tag in [
        "!",
        "!secret",
        "!a-b.c",
        "!!str",
        "!h-1!name",
        "!a%2Cb",
        "!<tag:example.com,2026:x>",
        "!<!a[0]>",
    ] {
        assert!(is_tag(tag), "{tag}");
    }
    for none in [
        "", "secret", "&a", "!a b", "!a,b", "!a]", "!a{", "!a\n", "!é", "!a%2", "!a%zz", "!a%2g",
        "!!", "!h!", "!h.1!x", "!a!b!c", "!<>", "!<a", "!<a b>", "!<a> b>", "!<a%2>",
    ] {
        assert!(!is_tag(none), "{none}");
    }
}

#[test]
fn a_tagged_text_is_written_after_its_tag_in_its_own_style() {
    let tagged = |text, old| {
        let value = Scalar::Tagged { tag: "!t", text };
        scalar(value, old, false, Quoting::Core)
    };
    assert_eq!(tagged("a", None), "!t a");
    assert_eq!(tagged("", None), "!t ''");
    assert_eq!(tagged("5", None), "!t '5'");
    assert_eq!(tagged("a", Some(ScalarStyle::DoubleQuoted)), "!t \"a\"");
}

#[test]
fn what_yaml_1_1_reads_as_a_type_is_quoted_where_it_is_asked() {
    let quoted = |value| scalar(Scalar::Text(value), None, false, Quoting::Yaml11);
    for value in ["no", "1:30", "2001-12-14", "=", "true", "12"] {
        assert_eq!(quoted(value), format!("'{value}'"));
        assert_eq!(key(value, false, Quoting::Yaml11), format!("'{value}'"));
    }
    assert_eq!(quoted("nope"), "nope");
    assert_eq!(key("nope", false, Quoting::Yaml11), "nope");
    let typed = |value, quoting| scalar(value, None, false, quoting);
    for value in [Scalar::Null, Scalar::Bool(false), Scalar::Integer(-7)] {
        assert_eq!(
            typed(value, Quoting::Yaml11),
            typed(value, Quoting::Core),
            "a value of a type is written as both readers read it"
        );
    }
    let double = Some(ScalarStyle::DoubleQuoted);
    assert_eq!(
        scalar(Scalar::Text("no"), double, false, Quoting::Yaml11),
        "\"no\""
    );
}

#[test]
fn every_character_that_stands_as_itself_is_one_every_reader_prints() {
    for character in [
        '\t',
        ' ',
        '~',
        '\u{A0}',
        '\u{2027}',
        '\u{202A}',
        '\u{D7FF}',
        '\u{E000}',
        '\u{FEFE}',
        '\u{FF00}',
        '\u{FFFD}',
        '\u{10000}',
        '\u{10FFFF}',
    ] {
        assert!(stands(character), "{character:?}");
    }
    for character in [
        '\0', '\n', '\r', '\u{7F}', '\u{85}', '\u{9F}', '\u{2028}', '\u{2029}', '\u{FEFF}',
        '\u{FFFE}', '\u{FFFF}',
    ] {
        assert!(!stands(character), "{character:?}");
    }
}
