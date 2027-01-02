use regex::Regex;

use super::*;

/// Whether Go's `expression`, between `^` and `$` with no group around it,
/// matches `path`.
fn takes(expression: &str, path: &str) -> bool {
    let written = rust(&format!("^{expression}$")).unwrap();
    Regex::new(&written).unwrap().is_match(path)
}

fn refused(expression: &str) -> String {
    rust(expression).unwrap_err().to_string()
}

#[test]
fn perl_classes_and_word_boundaries_are_ascii_as_go_reads_them() {
    assert!(takes("\\d+", "123"));
    assert!(!takes("\\d", "٣"));
    assert!(takes("\\D", "٣"));
    assert!(takes("\\w+", "a_Z9"));
    assert!(!takes("\\w", "é"));
    assert!(takes("\\W", "é"));
    assert!(takes("\\s", "\u{c}"));
    assert!(!takes("\\s", "\u{b}"));
    assert!(!takes("\\s", "\u{a0}"));
    assert!(takes("\\S", "\u{a0}"));
    assert!(takes("[\\d\\s]+", "1 2"));
    assert!(takes("[\\D]", "x"));
    assert!(!takes("[\\D]", "1"));
    assert!(takes("[^\\W]", "a"));
    assert!(!takes("[^\\W]", "é"));
    assert!(takes(".*\\bx\\b.*", "a x b"));
    assert!(!takes(".*\\bx\\b.*", "axb"));
    assert!(takes(".*é\\bx.*", "éx"));
    assert!(takes("a\\Bb", "ab"));
}

#[test]
fn a_class_reads_brackets_and_set_operators_as_characters_as_go_does() {
    assert!(takes("[a[b]", "["));
    assert!(takes("[a&&b]", "&"));
    assert!(takes("[--a]", "0"));
    assert!(refused("[a--b]").starts_with("invalid character class range"));
    assert!(takes("[~~]", "~"));
    assert!(takes("[]a]", "]"));
    assert!(takes("[^]a]", "b"));
    assert!(!takes("[^]a]", "]"));
    assert!(takes("[a-]", "-"));
    assert!(takes("[-a]", "-"));
    assert!(takes("[\\]]", "]"));
    assert!(takes("[\\x41-\\x{43}]", "B"));
    assert!(takes("[^a]", "\n"));
    assert!(takes("[[:alpha:]]+", "abc"));
    assert!(takes("[[:^digit:]]", "a"));
    assert!(!takes("[[:^digit:]]", "1"));
    assert!(takes("[[:x]", "["));
    assert!(takes("[[:x]", ":"));
    // A class's name opens with both `[` and `:`, and either alone is a
    // member.
    assert!(takes("[[a:]]", "a]"));
    assert!(takes("[a:b:]]", "b]"));
}

#[test]
fn a_class_go_refuses_is_refused() {
    assert!(refused("[a").starts_with("missing closing ]"));
    assert!(refused("[]").starts_with("missing closing ]"));
    assert!(refused("[a-").starts_with("missing closing ]"));
    assert!(refused("[z-a]").starts_with("invalid character class range"));
    assert!(takes("[a-a]", "a"));
    assert!(refused("[[:foo:]]").starts_with("invalid character class range"));
    assert!(refused("[\\pL]").starts_with("Unicode classes are not read"));
    assert!(refused("[\\q]").starts_with("invalid escape sequence"));
}

#[test]
fn escapes_are_read_as_go_reads_them() {
    assert!(takes("a\\.b", "a.b"));
    assert!(!takes("a\\.b", "axb"));
    assert!(takes("\\Qa.b*\\E+", "a.b**"));
    // The `$` comes after the expression, so an unclosed `\Q` takes it as a
    // character too.
    assert!(takes("\\Qa.b", "a.b$"));
    assert!(!takes("\\Qa.b", "a.b"));
    assert!(takes("a\\Q\\E*", "aaa"));
    // Only `\E` ends a quote: an `E` after another character, and a
    // backslash before another, stand for themselves.
    assert!(takes("\\QxE\\E", "xE"));
    assert!(takes("\\Qa\\b\\E", "a\\b"));
    assert!(takes("\\101\\0", "A\0"));
    assert!(takes("\\12", "\n"));
    assert!(takes("\\x41\\x{1F600}", "A😀"));
    assert!(takes("\\x{10FFFF}", "\u{10FFFF}"));
    assert!(takes("\\a\\f\\t\\n\\r\\v", "\u{7}\u{c}\t\n\r\u{b}"));
    assert!(takes("\\_\\ \\<\\>", "_ <>"));
    assert!(takes("\\Aa\\z", "a"));
    for escape in [
        "\\1",
        "\\8",
        "\\q",
        "\\é",
        "\\C",
        "\\Z",
        "\\x",
        "\\xZ0",
        "\\x{}",
        "\\x{110000}",
        "\\x{41",
    ] {
        assert!(rust(escape).is_err(), "{escape}");
    }
    assert!(refused("a\\").starts_with("trailing backslash"));
    assert_eq!(refused("\\C"), "invalid escape sequence: `\\C`");
    assert!(refused("\\pL").starts_with("Unicode classes are not read"));
    assert!(refused("\\P{Greek}").starts_with("Unicode classes are not read"));
}

#[test]
fn repetitions_are_read_as_go_reads_them() {
    assert!(takes("a{2}", "aa"));
    assert!(takes("a{2,}", "aaaa"));
    assert!(takes("a{1,2}?b", "ab"));
    assert!(takes("a*?b", "aab"));
    assert!(takes("a{,2}", "a{,2}"));
    assert!(takes("a{x}", "a{x}"));
    assert!(takes("a{02}", "a{02}"));
    assert!(takes("a{0}b", "b"));
    assert!(takes("{", "{"));
    assert!(takes("a{2", "a{2"));
    assert!(takes("a{2,", "a{2,"));
    assert!(takes("a{1000}", &"a".repeat(1000)));
    assert!(takes("^*a", "a"));
    // Flags set alone, or an empty quote, stand between an item and the
    // repetition after them, which repeats the item, and between two
    // repetitions, where the second repeats the first and is not nested in
    // it.
    assert!(takes("a(?i)*b", "aaB"));
    assert!(!takes("a(?i)*b", "AaB"));
    assert!(takes("a(?i){2}", "aa"));
    assert!(takes("a*(?i)*", "aaa"));
    assert!(takes("a*\\Q\\E*", "aaa"));
    assert_eq!(rust("(a(?i))(?m)"), Ok("(a(?i))(?m)".to_owned()));
    for (expression, both) in [
        ("a**", "**"),
        ("a*+b", "*+"),
        ("ba{2}{3}", "{2}{3}"),
        ("a*?*?", "*?*?"),
        ("a{2}*", "{2}*"),
    ] {
        assert_eq!(
            refused(expression),
            format!("invalid nested repetition operator: `{both}`"),
            "{expression}"
        );
    }
    for expression in ["*", "(*)", "a|*", "(?i)*"] {
        assert!(
            refused(expression).starts_with("missing argument"),
            "{expression}"
        );
    }
    for expression in ["a{1001}", "a{2,1}", "a{1,1001}", "a{99999999999}"] {
        assert!(
            refused(expression).starts_with("invalid repeat count"),
            "{expression}"
        );
    }
}

#[test]
fn repetitions_within_one_another_are_a_thousand_together_as_go_has_it() {
    for expression in [
        "(a{40}){25}",
        "((a{10}){10}){10}",
        "(a{1000}){1}",
        "(a{1000})*",
        "(a{1000}){0,}",
        "(a{500,}){2}",
        "a{1000}b{1000}",
        "(a{1000}|b){1}(c){1000}",
        "((a{1000}){0}){1000}",
        "(a{40}){25}(a{40}){25}",
        "a{1000}(b){1000}",
        "a{1000}|(b){1000}",
    ] {
        assert!(rust(expression).is_ok(), "{expression}");
    }
    for (expression, at) in [
        ("(a{40}){26}", "{26}"),
        ("(a{40}b){26}", "{26}"),
        ("(a{40}(b)){26}", "{26}"),
        ("(a{40}|b){26}?", "{26}?"),
        ("(?:b|a{40}){26}", "{26}"),
        ("(?P<x>(a{11}){10}){10}", "{10}"),
        ("(a{501,}){2}", "{2}"),
        ("(a{600}){2,}", "{2,}"),
        ("((a{600})*){0,2}", "{0,2}"),
        ("a{40}(?i){26}", "{26}"),
        ("((){1000}){2}", "{2}"),
        ("(\\d{40}[b].){26}", "{26}"),
    ] {
        assert_eq!(
            refused(expression),
            format!("invalid repeat count: `{at}`"),
            "{expression}"
        );
    }
}

#[test]
fn a_class_with_many_names_that_none_closes_is_read_in_one_go() {
    let many = "[:".repeat(500_000);
    let written = rust(&format!("[{many}a]")).unwrap();
    assert!(written.starts_with("[\\x{5B}\\x{3A}\\x{5B}"));
    // One that is closed is still found after another class.
    assert!(takes("[[:alpha:]][[:digit:]][[:x]", "a1:"));
}

#[test]
fn groups_and_flags_are_read_as_go_reads_them() {
    assert!(takes("(?i)readme\\.md", "README.md"));
    assert!(takes("(?i)k", "\u{212a}"));
    assert!(takes("(?i:a)b", "Ab"));
    assert!(!takes("(?i:a)b", "AB"));
    assert!(takes("(?i)a(?-i)b", "Ab"));
    assert!(!takes("(?i)a(?-i)b", "AB"));
    assert!(takes("(?ii-i)a", "a"));
    assert!(!takes("(?ii-i)a", "A"));
    assert!(takes("(?s).", "\n"));
    assert!(!takes(".", "\n"));
    assert!(takes("(?U)a+", "a"));
    assert!(takes("(?m)a$\n^b", "a\nb"));
    assert!(takes("(?)a", "a"));
    assert!(takes("(?P<x>a)(?<y>b)", "ab"));
    assert!(takes("(a)|b", "a"));
    assert!(takes("(?:a|b)c", "bc"));
    for expression in [
        "(?x)a",
        "(?u)a",
        "(?R)a",
        "(?-)a",
        "(?i-)a",
        "(?i-m-s)a",
        "(?",
        "(?i",
    ] {
        assert!(
            refused(expression).starts_with("invalid or unsupported Perl syntax"),
            "{expression}"
        );
    }
    for expression in ["(?P<>a)", "(?P<a-b>a)", "(?<a", "(?P=a)"] {
        assert!(rust(expression).is_err(), "{expression}");
    }
    assert_eq!(refused("(?P<a"), "invalid named capture: `(?P<a`");
    assert_eq!(refused("(?P<a-b>c)"), "invalid named capture: `(?P<a-b>`");
}

#[test]
fn a_refusal_quotes_what_go_quotes() {
    for (expression, said) in [
        // The whole expression, where a `)` closes nothing or is missing.
        ("a)b", "unexpected ): `a)b`"),
        ("(a))", "unexpected ): `(a))`"),
        ("x(a", "missing closing ): `x(a`"),
        // A range from where it starts to where it ends, its escapes among it.
        ("[z-a]", "invalid character class range: `z-a`"),
        ("[0z-ab]", "invalid character class range: `z-a`"),
        (
            "[\\x{7A}-\\x41]",
            "invalid character class range: `\\x{7A}-\\x41`",
        ),
        // As much of an escape as is read before it is none.
        ("\\x", "invalid escape sequence: `\\x`"),
        ("\\x4", "invalid escape sequence: `\\x4`"),
        ("\\xZab", "invalid escape sequence: `\\xZa`"),
        ("\\x4Zb", "invalid escape sequence: `\\x4Z`"),
        ("\\x{12", "invalid escape sequence: `\\x{12`"),
        ("\\x{}a", "invalid escape sequence: `\\x{}`"),
        ("\\x{4G}a", "invalid escape sequence: `\\x{4G`"),
        ("\\x{1100000}", "invalid escape sequence: `\\x{110000`"),
        ("\\18", "invalid escape sequence: `\\1`"),
        // A name is read only where something is after its `<`.
        ("(?P<", "invalid or unsupported Perl syntax: `(?P`"),
        ("(?<", "invalid or unsupported Perl syntax: `(?<`"),
        ("(?P<>a)", "invalid named capture: `(?P<>`"),
        ("(?<>a)", "invalid named capture: `(?<>`"),
        ("(?<a", "invalid named capture: `(?<a`"),
        ("(?iq)a", "invalid or unsupported Perl syntax: `(?iq`"),
    ] {
        assert_eq!(refused(expression), said, "{expression}");
    }
}

#[test]
fn every_character_stands_for_itself_however_rust_would_read_it() {
    assert!(takes("a#b c", "a#b c"));
    assert!(takes("]}", "]}"));
    assert!(takes("é", "é"));
    assert!(!takes("é", "e"));
    assert!(takes("(?i)é", "É"));
}

#[test]
fn a_refusal_says_go_s_words_and_its_debug_quotes_nothing() {
    let refused = rust("a[").unwrap_err();
    assert_eq!(refused.to_string(), "missing closing ]: `[`");
    assert_eq!(refused.kind(), "not_re2");
    assert_eq!(format!("{refused:?}"), "Error { kind: \"not_re2\" }");
    let boxed: Box<dyn std::error::Error> = Box::new(refused);
    assert_eq!(boxed.to_string(), "missing closing ]: `[`");
}

#[test]
fn a_named_group_is_written_plain_and_its_name_is_answered_beside_it() {
    // Go takes a name that starts with a digit and one name given twice,
    // and Rust refuses both where they are written.
    for (expression, text) in [
        ("(?P<1>a)", "(a)"),
        ("(?P<n>a)|(?P<n>b)", "(a)|(b)"),
        ("(?<x>a)(b)", "(a)(b)"),
    ] {
        assert_eq!(rust(expression).unwrap(), text, "{expression}");
        assert!(Regex::new(text).is_ok(), "{expression}");
    }
    let groups = written("(a)(?P<1>b)(?:c)(?i:d)(?<n>e)(?P<n>f)").unwrap();
    assert_eq!(groups.text(), "(a)(b)(?:c)(?i:d)(e)(f)");
    let names: Vec<Option<&str>> = groups.names().iter().map(Option::as_deref).collect();
    assert_eq!(
        names,
        [None, None, Some("1"), Some("n"), Some("n")],
        "the whole match first, then each group that captures"
    );
    assert_eq!(groups.into_text(), "(a)(b)(?:c)(?i:d)(e)(f)");
    assert_eq!(written("").unwrap().names(), [None]);
    assert!(written("(?P<a-b>c)").is_err());
}
