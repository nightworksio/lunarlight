use super::*;
use crate::random::Random;
use crate::read;

fn written(language: Language, text: &str) -> String {
    language.literal(text, Style::default())
}

#[test]
fn rust_writes_double_quotes_and_unicode_escapes() {
    let cases = [
        ("", r#""""#),
        ("plain", r#""plain""#),
        ("it's", r#""it's""#),
        ("say \"hi\"", r#""say \"hi\"""#),
        ("a\\b", r#""a\\b""#),
        ("line\nnext\r\tend", r#""line\nnext\r\tend""#),
        ("\0\u{1b}\u{7f}\u{85}", r#""\u{0}\u{1b}\u{7f}\u{85}""#),
        (
            "\u{2028}\u{202e}\u{200b}\u{a0}\u{e0041}",
            r#""\u{2028}\u{202e}\u{200b}\u{a0}\u{e0041}""#,
        ),
        ("caf\u{e9} \u{1f600}", "\"caf\u{e9} \u{1f600}\""),
        ("${x} #{y} {z} $w", r#""${x} #{y} {z} $w""#),
    ];
    for (text, expected) in cases {
        assert_eq!(written(Language::Rust, text), expected, "{text:?}");
    }
    let single = Style::default().prefer(Quote::Single);
    assert_eq!(
        Language::Rust.literal("it's \"so\"", single),
        r#""it's \"so\"""#
    );
    let ascii = Style::default().ascii(true);
    assert_eq!(
        Language::Rust.literal("caf\u{e9} \u{1f600}", ascii),
        r#""caf\u{e9} \u{1f600}""#
    );
}

#[test]
fn typescript_writes_the_quote_with_fewer_escapes_and_hex_escapes() {
    let cases = [
        ("", r#""""#),
        ("it's", r#""it's""#),
        ("say \"hi\"", r#"'say "hi"'"#),
        ("it's \"so\"", r#"'it\'s "so"'"#),
        ("'\"'", r#""'\"'""#),
        ("a\\b", r#""a\\b""#),
        ("line\nnext\r\tend", r#""line\nnext\r\tend""#),
        ("\0\u{1b}\u{7f}\u{85}", r#""\x00\x1b\x7f\x85""#),
        (
            "\u{2028}\u{202e}\u{200b}\u{a0}\u{e0041}",
            r#""\u2028\u202e\u200b\xa0\u{e0041}""#,
        ),
        ("caf\u{e9} \u{1f600}", "\"caf\u{e9} \u{1f600}\""),
        ("${x} `y` </script>", r#""${x} `y` </script>""#),
        ("\u{0}1", r#""\x001""#),
    ];
    for (text, expected) in cases {
        assert_eq!(written(Language::TypeScript, text), expected, "{text:?}");
    }
    let single = Style::default().prefer(Quote::Single);
    assert_eq!(Language::TypeScript.literal("plain", single), "'plain'");
    assert_eq!(Language::TypeScript.literal("it's", single), r#""it's""#);
    assert_eq!(Language::TypeScript.literal("'\"'", single), r#""'\"'""#);
    assert_eq!(Language::TypeScript.literal("'\"", single), r#"'\'"'"#);
    assert_eq!(written(Language::TypeScript, "'\""), r#""'\"""#);
    let ascii = Style::default().ascii(true);
    assert_eq!(
        Language::TypeScript.literal("caf\u{e9} \u{3b1} \u{1f600}", ascii),
        r#""caf\xe9 \u03b1 \u{1f600}""#
    );
}

#[test]
fn python_writes_the_quote_with_fewer_escapes_and_its_long_escapes() {
    let cases = [
        ("say \"hi\"", r#"'say "hi"'"#),
        ("it's", r#""it's""#),
        ("\0\u{1b}\u{85}", r#""\x00\x1b\x85""#),
        ("\u{2028}\u{e0041}", r#""\u2028\U000e0041""#),
        ("{name} %s", r#""{name} %s""#),
        ("\\N{DASH}", r#""\\N{DASH}""#),
    ];
    for (text, expected) in cases {
        assert_eq!(written(Language::Python, text), expected, "{text:?}");
    }
    let ascii = Style::default().ascii(true).prefer(Quote::Single);
    assert_eq!(
        Language::Python.literal("caf\u{e9} \u{1f600}", ascii),
        r"'caf\xe9 \U0001f600'"
    );
}

#[test]
fn go_java_and_swift_write_double_quotes_and_an_escape_of_their_own() {
    let text = "it's \"so\" \\(x) $y\n\r\t\0\u{202e}\u{e0041} caf\u{e9}";
    let head = r#""it's \"so\" \\(x) $y\n\r\t"#;
    for (language, hidden, letter) in [
        (
            Language::Go,
            r"\U00000000\U0000202e\U000e0041",
            r"\U000000e9",
        ),
        (Language::Java, r"\u0000\u202e\udb40\udc41", r"\u00e9"),
        (Language::Swift, r"\u{0}\u{202e}\u{e0041}", r"\u{e9}"),
    ] {
        for quote in [Quote::Single, Quote::Double] {
            let style = Style::default().prefer(quote);
            assert_eq!(
                language.literal(text, style),
                format!("{head}{hidden} caf\u{e9}\""),
                "{language:?}"
            );
            assert_eq!(
                language.literal(text, style.ascii(true)),
                format!("{head}{hidden} caf{letter}\""),
                "{language:?}"
            );
        }
    }
}

#[test]
fn php_writes_single_quotes_where_they_hold_the_text() {
    let single = Style::default().prefer(Quote::Single);
    let cases = [
        ("plain", "'plain'"),
        ("$name {$x} ${y}", "'$name {$x} ${y}'"),
        ("a\\b", r"'a\\b'"),
        ("it's", r#""it's""#),
        ("it's $1", r"'it\'s $1'"),
        ("caf\u{e9}", "'caf\u{e9}'"),
        ("line\n", r#""line\n""#),
        ("\u{202e}$x", r#""\u{202e}\$x""#),
        ("\u{1b}'", r#""\u{1b}'""#),
    ];
    for (text, expected) in cases {
        assert_eq!(Language::Php.literal(text, single), expected, "{text:?}");
    }
    let cases = [
        ("plain", r#""plain""#),
        ("$name {$x} ${y}", r"'$name {$x} ${y}'"),
        ("say \"$x\"", r#"'say "$x"'"#),
        ("it's", r#""it's""#),
        ("\u{0}\u{85}\u{a0}", r#""\u{0}\u{85}\u{a0}""#),
    ];
    for (text, expected) in cases {
        assert_eq!(written(Language::Php, text), expected, "{text:?}");
    }
    let ascii = Style::default().ascii(true).prefer(Quote::Single);
    assert_eq!(Language::Php.literal("caf\u{e9}", ascii), r#""caf\u{e9}""#);
}

#[test]
fn a_literal_reads_back_as_its_text_in_its_language() {
    let pieces = [
        "a",
        "Z",
        " ",
        "\"",
        "'",
        "\\",
        "$",
        "{",
        "}",
        "#",
        "`",
        "?>",
        "*/",
        "\n",
        "\r",
        "\t",
        "\0",
        "0",
        "1",
        "7",
        "x",
        "u",
        "N",
        "\u{1b}",
        "\u{7f}",
        "\u{85}",
        "\u{a0}",
        "\u{ad}",
        "\u{2028}",
        "\u{2029}",
        "\u{202e}",
        "\u{200b}",
        "\u{feff}",
        "\u{e9}",
        "\u{3b1}",
        "\u{1f600}",
        "\u{e0041}",
        "\u{fffd}",
    ];
    let mut random = Random::new(0x11fe_7e11_11fe_7e11);
    for _ in 0..4_000 {
        let text = random.text(&pieces);
        for language in Language::ALL {
            for quote in [Quote::Single, Quote::Double] {
                for ascii in [false, true] {
                    let style = Style::default().prefer(quote).ascii(ascii);
                    let literal = language.literal(&text, style);
                    assert_eq!(
                        read::literal(language, &literal).as_deref(),
                        Some(text.as_str()),
                        "{language:?} {style:?} {text:?} as {literal}"
                    );
                    for character in literal.chars() {
                        assert!(
                            !hidden(character, ascii),
                            "{language:?} {text:?} as {literal}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_quote_and_a_style_are_what_they_say() {
    assert_eq!(Quote::default(), Quote::Double);
    assert_eq!(
        Style::default(),
        Style {
            quote: Quote::Double,
            ascii: false
        }
    );
    let style = Style::default().prefer(Quote::Single).ascii(true);
    assert_eq!(
        style,
        Style {
            quote: Quote::Single,
            ascii: true
        }
    );
    assert_eq!(style.prefer(Quote::Double).ascii(false), Style::default());
}
