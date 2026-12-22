use super::*;

fn inline(style: Style) -> Layout {
    Layout::Inline(style)
}

#[test]
fn a_value_is_written_in_its_style_first_and_between_double_quotes_last() {
    let cases = [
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
fn between_double_quotes_a_text_is_written_as_toml_writes_a_string() {
    let basic = inline(Style::Basic);
    assert_eq!(
        candidates("\"\\\n\t\r\u{8}\u{c}\u{7f}\u{85}é", &basic),
        ["\"\\\"\\\\\\n\\t\\r\\b\\f\\u007F\u{85}é\""]
    );
    assert_eq!(between("a\"\tb"), "a\\\"\\tb");
    assert_eq!(between(""), "");
    // A line end between `"""` stays, and one before it is escaped.
    let multiline = Layout::Multiline {
        style: Style::MultilineBasic,
        open: "",
    };
    assert_eq!(
        candidates("a\r\nb\n", &multiline),
        ["\"\"\"a\\r\nb\n\"\"\"", "\"a\\r\\nb\\n\""]
    );
}

#[test]
fn a_tab_is_no_control_character_to_a_literal_string() {
    assert!(!control("a\tb"));
    assert!(control("a\nb"));
    assert!(control("\u{0}"));
    assert!(!control("é"));
}
