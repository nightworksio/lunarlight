use super::*;

fn inline(style: Style) -> Layout {
    Layout::Inline(style)
}

#[test]
fn a_value_is_written_in_its_style_first_and_between_double_quotes_last() {
    let block = Layout::Block {
        head: "|-".to_owned(),
        indent: "    ".to_owned(),
        end: "\r\n".to_owned(),
        newline: "\r\n",
    };
    let cases = [
        (inline(Style::Plain), "a b", vec!["a b", "\"a b\""]),
        (inline(Style::Plain), "yes", vec!["\"yes\""]),
        (inline(Style::Single), "it's", vec!["'it''s'", "\"it's\""]),
        (inline(Style::Single), "a\nb", vec!["\"a\\nb\""]),
        (inline(Style::Double), "a", vec!["\"a\""]),
        (
            block.clone(),
            "a\nb\n",
            vec!["|-\r\n    a\r\n    b\r\n", "\"a\\nb\\n\"\r\n"],
        ),
        (block, "", vec!["|-\r\n    \r\n", "\"\"\r\n"]),
        (inline(Style::Basic), "a", vec!["\"a\""]),
        (inline(Style::LiteralString), "a", vec!["'a'", "\"a\""]),
        (inline(Style::LiteralString), "it's", vec!["\"it's\""]),
        (inline(Style::LiteralString), "a\nb", vec!["\"a\\nb\""]),
        (inline(Style::LiteralString), "a\u{1}", vec!["\"a\\u0001\""]),
        (
            inline(Style::LiteralString),
            "a\tb",
            vec!["'a\tb'", "\"a\\tb\""],
        ),
        (
            Layout::Multiline {
                style: Style::MultilineLiteral,
                open: "\n",
            },
            "a\nb",
            vec!["'''\na\nb'''", "\"a\\nb\""],
        ),
        (
            Layout::Multiline {
                style: Style::MultilineLiteral,
                open: "",
            },
            "a'''",
            vec!["\"a'''\""],
        ),
        (
            Layout::Multiline {
                style: Style::MultilineLiteral,
                open: "",
            },
            "a\u{1}",
            vec!["\"a\\u0001\""],
        ),
        (
            Layout::Multiline {
                style: Style::MultilineBasic,
                open: "\r\n",
            },
            "a\n\"b\"",
            vec!["\"\"\"\r\na\n\\\"b\\\"\"\"\"", "\"a\\n\\\"b\\\"\""],
        ),
    ];
    for (layout, value, expected) in cases {
        assert_eq!(candidates(value, &layout), expected, "{layout:?} {value:?}");
    }
}

#[test]
fn between_double_quotes_every_character_is_written_or_escaped() {
    assert_eq!(
        double("\"\\\n\t\r\u{7f}\u{85}é", false),
        "\"\\\"\\\\\\n\\t\\r\\u007F\\u0085é\""
    );
    assert_eq!(double("a\nb", true), "\"a\nb\"");
}

#[test]
fn a_tab_is_no_control_character_to_either_language() {
    assert!(!control("a\tb"));
    assert!(control("a\nb"));
    assert!(control("\u{0}"));
    assert!(!control("é"));
}

#[test]
fn a_value_yaml_reads_as_something_else_is_not_plain() {
    for value in ["a", "a b", "a-b", "a:b", "a#b", "Yes please", "é"] {
        assert!(plain(value), "{value:?}");
    }
    for value in [
        "", " a", "a ", "a\u{1}", "a: b", "a #b", "a:", "-a", "?a", ":a", ",a", "[a", "]a", "{a",
        "}a", "#a", "&a", "*a", "!a", "|a", ">a", "'a", "\"a", "%a", "@a", "`a", "1a", "null", "~",
        "TRUE", "false", "yes", "No", "on", "off", "y", "N", ".inf", ".NaN",
    ] {
        assert!(!plain(value), "{value:?}");
    }
}
