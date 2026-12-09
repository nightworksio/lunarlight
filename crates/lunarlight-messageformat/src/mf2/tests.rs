use std::fmt::Write;

use crate::testing::read;
use crate::{Message, Syntax};

#[track_caller]
fn all(cases: &[(&str, &str)]) {
    let mut wrong = String::new();
    for (text, expected) in cases {
        let found = read(text, Syntax::Two);
        if found != *expected {
            write!(wrong, "\n{text}\n  expected {expected}\n  found    {found}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn a_simple_message_is_text_and_placeholders() {
    all(&[
        ("", ""),
        (" a|\\{\\\\ ", r#"" a|{\\ ""#),
        (" {$a}{ b }", r#"" "[$a]["b"]"#),
        ("{|a b\\||}{||}", r#"["a b|"][""]"#),
        ("{:f}{ :n:f}", "[:f][:n:f]"),
        (
            "{$a :f b=c d = $e @f @g=|h i| @j = k}",
            r#"[$a:f b="c" d=$e @f=None @g=Some("h i") @j=Some("k")]"#,
        ),
        (
            "{#a}{/a b=c @d}{#e f=g @h /}",
            r#"[#a][/a b="c" @d=None][#/e f="g" @h=None]"#,
        ),
        ("{$\u{200E}a\u{200F}}", "[$a]"),
        ("{$A\u{30A}}", "[$\u{C5}]"),
    ]);
}

#[test]
fn a_complex_message_is_declarations_and_a_pattern() {
    all(&[
        (
            "\u{200E} .input{$a :f}.local $b={c} {{ d}}\n",
            r#"input a=[$a:f] local b=["c"] " d""#,
        ),
        ("{{}}", ""),
        (
            ".input {$a :f} .local $b = {$a} .match $a $b\n1 * {{x}} |c d| 2{{y}}* *{{{$b}}}",
            r#"input a=[$a:f] local b=[$a] <[$a][$b] 1 *:"x" c d 2:"y" * *:[$b]>"#,
        ),
    ]);
}

#[test]
fn an_error_says_where_and_reading_goes_on_after_it() {
    all(&[
        (
            "a } \0 \\a b",
            "syntax_error 2..3, syntax_error 4..5, syntax_error 6..7",
        ),
        (
            "{} {$} {a b} {|a",
            "syntax_error 1..2, syntax_error 5..6, syntax_error 10..11, syntax_error 16..16",
        ),
        ("{a {b} {", "syntax_error 3..4, syntax_error 8..8"),
        ("{|\\a|}", "syntax_error 2..3"),
        ("{{a", "syntax_error 3..3"),
        ("{{a}} é", "syntax_error 6..8"),
        (".foo {{a}}", "syntax_error 0..1"),
        (
            ".input {a} .local$b .local $c {d} {{ {} }}",
            "syntax_error 7..10, syntax_error 17..18, syntax_error 30..31, syntax_error 38..39",
        ),
        (".local $a = b", "syntax_error 12..13"),
        (".local $a={b}", "syntax_error 13..13"),
        (".match", "syntax_error 6..6"),
        (".input {$a :f} .match $a* {{}}", "syntax_error 24..25"),
        (".input {$a :f} .match $a", "syntax_error 24..24"),
        (
            ".input {$a :f} .match $a 1! {{ {} }} ** {{}} * x",
            "syntax_error 26..27, syntax_error 32..33, syntax_error 38..39, syntax_error 48..48",
        ),
        (".input {$a :f} .match $a * {{", "syntax_error 29..29"),
    ]);
}

#[test]
fn what_a_whole_message_means_is_checked_when_all_of_it_was_read() {
    all(&[
        ("{:f a=1 a=2 b=1}", "duplicate_option_name 8..11"),
        ("{#f a=1 a=2} {", "syntax_error 14..14"),
        ("{#f a=1 a=2}", "duplicate_option_name 8..11"),
        (
            ".input {$a :f b=1 b=1} {{}}",
            "duplicate_option_name 18..21",
        ),
        (
            ".input {$a} .input {$a} {{}}",
            "duplicate_declaration 12..23",
        ),
        (".input {$a :f b=$a} {{}}", "duplicate_declaration 0..19"),
        (".local $a = {$a} {{}}", "duplicate_declaration 0..16"),
        (
            ".local $a = {$b} .input {$b} {{}}",
            "duplicate_declaration 17..28",
        ),
        (
            ".local $a = {$b} .local $c = {$b} {{}}",
            "local a=[$b] local c=[$b] ",
        ),
        (".match $a * {{}}", "missing_selector_annotation 7..9"),
        (
            ".input {$a :f} .match $a 1 2 {{}} 1 {{}} |1| {{}}",
            "variant_key_mismatch 25..33, duplicate_variant 41..49, missing_fallback_variant 15..49",
        ),
        (
            ".input {$a :f} .match $a A\u{30A} {{}} \u{C5} {{}} * {{}}",
            "duplicate_variant 34..41",
        ),
    ]);
}

#[test]
fn a_message_is_read_to_a_length() {
    let mut text = "a".repeat(Message::MOST_BYTES);
    assert!(Message::parse(&text, Syntax::Two).is_ok());
    text.push('a');
    assert_eq!(read(&text, Syntax::Two), "too_long 0..65537");
}

#[test]
fn it_says_how_it_was_written() {
    for syntax in [Syntax::One, Syntax::Two] {
        assert_eq!(Message::parse("a", syntax).unwrap().syntax(), syntax);
    }
}
