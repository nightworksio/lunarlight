//! The readers against what each language's grammar says a literal reads
//! as: an oracle that misreads would let a wrong writer pass.

use super::*;

/// Each `(written, read)` of `cases` through `language`'s reader.
fn reads(language: Language, cases: &[(&str, Option<&str>)]) {
    for &(written, expected) in cases {
        assert_eq!(
            literal(language, written).as_deref(),
            expected,
            "{language:?} {written}"
        );
    }
}

#[test]
fn rust_reads_its_escapes_and_refuses_what_ends_a_literal_early() {
    reads(
        Language::Rust,
        &[
            (r#""plain""#, Some("plain")),
            (r#""\n\r\t\0\\\'\"""#, Some("\n\r\t\0\\'\"")),
            (r#""\x41\x7f""#, Some("A\u{7f}")),
            (r#""\u{41}\u{1F600}""#, Some("A\u{1f600}")),
            ("plain", None),
            (r#""a"b""#, None),
            ("\"a\rb\"", None),
            (r#""a\""#, None),
            (r#""\x80""#, None),
            (r#""\x4""#, None),
            (r#""\xg1""#, None),
            (r#""\u0041""#, None),
            (r#""\u""#, None),
            (r#""\u{41""#, None),
            (r#""\u{0000041}""#, None),
            (r#""\u{d800}""#, None),
            (r#""\u{}""#, None),
            (r#""\q""#, None),
        ],
    );
}

#[test]
fn typescript_reads_its_escapes_in_strict_mode() {
    reads(
        Language::TypeScript,
        &[
            ("'it\\'s'", Some("it's")),
            (r#""say \"hi\"""#, Some("say \"hi\"")),
            (r"'\b\f\n\r\t\v\0'", Some("\u{8}\u{c}\n\r\t\u{b}\0")),
            (r"'\x41\u0042\u{43}\u{1f600}'", Some("ABC\u{1f600}")),
            (r"'\q\$'", Some("q$")),
            ("'a\\\nb'", Some("ab")),
            ("'a\\\u{2028}b\\\u{2029}c'", Some("abc")),
            ("'a\\\r\nb'", Some("ab")),
            ("'a\\\rb'", Some("ab")),
            ("'a\nb'", None),
            ("'a\rb'", None),
            ("'a'b'", None),
            (r"'a\'", None),
            (r"'\01'", None),
            (r"'\1'", None),
            (r"'\x4'", None),
            (r"'\xg1'", None),
            (r"'\u41'", None),
            (r"'\u{41'", None),
            (r"'\u{110000}'", None),
            (r"'\u{d800}'", None),
            (r"'\ud800'", None),
            ("`a`", None),
        ],
    );
}

#[test]
fn python_reads_its_escapes_and_keeps_a_backslash_it_does_not_know() {
    reads(
        Language::Python,
        &[
            ("'it\\'s'", Some("it's")),
            (
                r#""\a\b\f\n\r\t\v\\\"""#,
                Some("\u{7}\u{8}\u{c}\n\r\t\u{b}\\\""),
            ),
            (r"'\101\0\1011'", Some("A\0A1")),
            (r"'\x41\u0042\U0001F600'", Some("AB\u{1f600}")),
            ("'a\\\nb'", Some("ab")),
            (r"'\q\{'", Some("\\q\\{")),
            ("'a\nb'", None),
            ("'a\rb'", None),
            ("'a'b'", None),
            (r"'a\'", None),
            (r"'\x4'", None),
            (r"'\u004'", None),
            (r"'\xg1'", None),
            (r"'\ud800'", None),
            (r"'\N{EM DASH}'", None),
        ],
    );
}

#[test]
fn a_python_docstring_may_break_its_lines_but_not_end_on_a_quote() {
    assert_eq!(
        python("\"\"\"a\nb \"\" c\n\"\"\"", true).as_deref(),
        Some("a\nb \"\" c\n")
    );
    assert_eq!(python("\"\"\"a\"\"\"b\"\"\"", true), None);
    assert_eq!(python("\"\"\"a\"\"\"\"", true), None);
    assert_eq!(python("'a'", true), None);
}

#[test]
fn php_reads_single_quotes_as_plain_text_but_two_escapes() {
    reads(
        Language::Php,
        &[
            (r"'it\'s \\ \n $x {$y}'", Some("it's \\ \\n $x {$y}")),
            ("'a'b'", None),
            (r"'a\'", None),
            ("`a`", None),
        ],
    );
}

#[test]
fn php_reads_double_quotes_and_refuses_what_it_works_out() {
    reads(
        Language::Php,
        &[
            (
                r#""\n\t\r\v\e\f\\\$\"""#,
                Some("\n\t\r\u{b}\u{1b}\u{c}\\$\""),
            ),
            (r#""\101\x41\u{42}""#, Some("AAB")),
            // The last byte of an octal escape too large for one.
            (r#""\501""#, Some("A")),
            (r#""\q\xg\u0041""#, Some("\\q\\xg\\u0041")),
            (r#""$ $1 {x} { $""#, Some("$ $1 {x} { $")),
            (r#""\777""#, None),
            (r#""\xff""#, None),
            (r#""\u{d800}""#, None),
            (r#""\u{41""#, None),
            (r#""$name""#, None),
            (r#""$_x""#, None),
            (r#""${x}""#, None),
            (r#""{$x}""#, None),
            ("\"$\u{e9}\"", None),
            (r#""a"b""#, None),
            (r#""a\""#, None),
        ],
    );
}

#[test]
fn go_reads_its_escapes_and_refuses_what_ends_a_literal_early() {
    reads(
        Language::Go,
        &[
            (r#""it's $x {y}""#, Some("it's $x {y}")),
            (r#""\n\r\t\\\"""#, Some("\n\r\t\\\"")),
            (r#""\u0041\U0001F600b""#, Some("A\u{1f600}b")),
            ("plain", None),
            ("'a'", None),
            (r#""a"b""#, None),
            ("\"a\nb\"", None),
            ("\"a\rb\"", None),
            (r#""a\""#, None),
            (r#""\u004""#, None),
            (r#""\u00g1""#, None),
            (r#""\U0001F60""#, None),
            (r#""\U00110000""#, None),
            (r#""\ud800""#, None),
            (r#""\q""#, None),
        ],
    );
}

#[test]
fn java_reads_its_unicode_escapes_before_all_else() {
    reads(
        Language::Java,
        &[
            (r#""\n\r\t\\\"""#, Some("\n\r\t\\\"")),
            (r#""\u0041u\ud83d\ude00""#, Some("Au\u{1f600}")),
            ("\"\u{1f600}\"", Some("\u{1f600}")),
            // A backslash that is itself escaped opens no Unicode escape.
            (r#""\\u0041""#, Some(r"\u0041")),
            (r#""\\\u0041""#, Some(r"\A")),
            // A quote or a line break written so ends the literal all the same.
            (r#""a\u0022b""#, None),
            (r#""a\u000ab""#, None),
            (r#""a"b""#, None),
            (r#""a\""#, None),
            (r#""\u004""#, None),
            (r#""\u00g1""#, None),
            (r#""\ud83d""#, None),
            (r#""\q""#, None),
        ],
    );
}

#[test]
fn swift_reads_its_escapes_and_refuses_what_it_works_out() {
    reads(
        Language::Swift,
        &[
            (r#""it's (x)""#, Some("it's (x)")),
            (r#""\n\r\t\\\"""#, Some("\n\r\t\\\"")),
            (r#""\u{41}\u{0001F600}""#, Some("A\u{1f600}")),
            (r#""\(x)""#, None),
            (r#""a"b""#, None),
            ("\"a\nb\"", None),
            (r#""a\""#, None),
            (r#""\u""#, None),
            (r#""\u0041""#, None),
            (r#""\u{41""#, None),
            (r#""\u{}""#, None),
            (r#""\u{000000041}""#, None),
            (r#""\u{d800}""#, None),
            (r#""\q""#, None),
        ],
    );
}
