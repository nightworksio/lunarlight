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
fn between_double_quotes_every_character_is_written_or_escaped() {
    assert_eq!(
        double("\"\\\n\t\r\u{7f}\u{85}é", false),
        "\"\\\"\\\\\\n\\t\\r\\u007F\\u0085é\""
    );
    assert_eq!(double("a\nb", true), "\"a\nb\"");
}

#[test]
fn a_tab_is_no_control_character_to_a_literal_string() {
    assert!(!control("a\tb"));
    assert!(control("a\nb"));
    assert!(control("\u{0}"));
    assert!(!control("é"));
}
