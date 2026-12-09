use super::*;

fn text(value: &str, old: Option<ScalarStyle>) -> String {
    scalar(Scalar::Text(value), old, false)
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
    assert_eq!(scalar(Scalar::Text("a,b"), None, true), "'a,b'");
    assert_eq!(scalar(Scalar::Text("a:b"), None, true), "'a:b'");
    assert_eq!(scalar(Scalar::Text("a,b"), None, false), "a,b");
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
    assert_eq!(key("name"), "name");
    assert_eq!(key("<<"), "'<<'");
    assert_eq!(key("true"), "'true'");
    assert_eq!(key(""), "''");
    assert_eq!(key("a\u{1}"), "\"a\\x01\"");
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
