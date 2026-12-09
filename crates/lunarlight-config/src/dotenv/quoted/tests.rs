use super::*;

/// What a value written after `KEY=` reads as: quoted where it opens with a
/// quote that closes, unquoted otherwise.
fn read(raw: &str) -> String {
    closed(raw, 0).map_or_else(|| unquoted(raw).text, |(value, _)| value.text)
}

/// A plain value is written as it is, so the settings an operator reads
/// stay as they always looked.
#[test]
fn a_plain_value_is_written_as_it_is() {
    for value in [
        "1000",
        "/srv/media",
        "Europe/Amsterdam",
        "a1b2c3",
        "http://x:8989",
        "",
    ] {
        assert_eq!(written(value), value);
        assert_eq!(read(&written(value)), value);
    }
}

/// Nothing Compose would expand survives into what it reads: a reference
/// to another setting, a bare `$`, a quote and a backslash all come back
/// as exactly themselves.
#[test]
fn nothing_compose_would_expand_survives_the_writing() {
    let values = [
        "${WIREGUARD_PRIVATE_KEY}",
        "$OTHER",
        "pa$$word",
        "it's",
        "say \"hi\"",
        "back\\slash",
        "\\$",
        "ends with \\",
        "a # not a comment",
        "  padded  ",
        "'quoted'",
        "two\nlines\r\n",
    ];
    for value in values {
        let spelled = written(value);
        assert!(spelled.starts_with('"'), "{value} is quoted: {spelled}");
        assert!(!spelled.contains('\n'), "{value} stays on its line");
        let (read, _) = closed(&spelled, 0).unwrap();
        assert_eq!(read.text, value, "{value} reads back as itself");
        assert!(!read.refers, "{value} refers to nothing");
    }
}

/// What is spelled for a reference is exactly the escaped form Compose
/// reads literally.
#[test]
fn a_reference_is_spelled_escaped() {
    assert_eq!(written("${OTHER}"), "\"\\${OTHER}\"");
    assert_eq!(written("a\"b"), "\"a\\\"b\"");
    assert_eq!(written("a\nb"), "\"a\\nb\"");
}

/// A value is read the way Compose reads it, whoever wrote it.
#[test]
fn a_value_is_read_the_way_compose_reads_it() {
    // Unquoted: up to ` #`, trailing space gone, `$$` for one `$`.
    assert_eq!(read("value # a note"), "value");
    assert_eq!(read(" spaced  "), "spaced");
    assert_eq!(read("a#b"), "a#b");
    assert_eq!(read("pa$$word"), "pa$word");
    // Single quotes: as written, apart from an escaped quote.
    assert_eq!(read("'$LITERAL'"), "$LITERAL");
    assert_eq!(read(r"'it\'s'"), "it's");
    assert_eq!(read(r"'a\nb'"), r"a\nb");
    // Double quotes: the escapes, an escaped quote, and `$$` for one `$`.
    assert_eq!(read(r#""a\tb\nc""#), "a\tb\nc");
    assert_eq!(read(r#""\a\b\f\r\v""#), "\u{7}\u{8}\u{c}\r\u{b}");
    assert_eq!(read(r#""say \"hi\"""#), "say \"hi\"");
    assert_eq!(read(r#""\q stays""#), r"\q stays");
    assert_eq!(read(r#""back\\slash""#), r"back\slash");
    assert_eq!(read(r#""cost $$5""#), "cost $5");
    assert_eq!(read(r#""cost \$5""#), "cost $5");
    assert_eq!(read(r#""quoted" # a note"#), "quoted");
    // Over several lines, up to the closing quote.
    assert_eq!(read("\"one\ntwo\" rest"), "one\ntwo");
}

/// An opening quote nothing closes is kept as written rather than guessed
/// at.
#[test]
fn an_unclosed_quote_is_kept_as_written() {
    assert_eq!(read("\"open"), "\"open");
    assert_eq!(read(r#""ends \""#), r#""ends \""#);
    assert_eq!(read("'open\\"), "'open\\");
    assert!(closed("x", 9).is_none());
}

/// A reference is one Compose expands: outside single quotes, and not
/// written `$$` or `\$`.
#[test]
fn a_reference_is_told_from_a_dollar_that_is_text() {
    let refers =
        |raw: &str| closed(raw, 0).map_or_else(|| unquoted(raw).refers, |(value, _)| value.refers);
    for raw in ["$HOME", "${HOME}", "a$_x", "\"$HOME\"", "\"x${A:-b}\""] {
        assert!(refers(raw), "{raw}");
    }
    for raw in [
        "$$HOME",
        "'$HOME'",
        "\"\\$HOME\"",
        "cost $5",
        "a$",
        "$-",
        "\"open $HOME",
    ] {
        assert!(!refers(raw), "{raw}");
    }
}
