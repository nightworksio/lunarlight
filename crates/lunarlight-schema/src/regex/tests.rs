use super::*;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern, 2_000).unwrap_or_else(|refused| panic!("{pattern}: {refused:?}"))
}

/// How many instructions `pattern` compiled to.
fn size(pattern: &str) -> usize {
    regex(pattern).program.len()
}

fn found(pattern: &str, text: &str) -> bool {
    regex(pattern).search(text)
}

#[test]
fn a_pattern_is_searched_for_anywhere_unless_it_is_anchored() {
    assert!(found("b", "abc"));
    assert!(!found("d", "abc"));
    assert!(found("", ""));
    assert!(found("", "abc"));
    assert!(found("^a", "abc"));
    assert!(!found("^b", "abc"));
    assert!(found("c$", "abc"));
    assert!(!found("b$", "abc"));
    assert!(found("^abc$", "abc"));
    assert!(!found("^abc$", "abcd"));
    assert!(found("^$", ""));
}

#[test]
fn counts_alternatives_and_groups_match_as_ecma_262_matches() {
    for (pattern, yes, no) in [
        ("^a*$", "aaa", "aab"),
        ("^a+$", "a", ""),
        ("^ab?c$", "ac", "abbc"),
        ("^a{2}$", "aa", "aaa"),
        ("^a{2,}$", "aaaa", "a"),
        ("^a{1,2}$", "aa", "aaa"),
        ("^(ab)+$", "abab", "aba"),
        ("^(?:a|bc)$", "bc", "b"),
        ("^(?<word>x)y$", "xy", "x"),
        ("^(?<_1>x)$", "x", "y"),
        ("^(?<$a>x)$", "x", "y"),
        ("^cat|dog$", "doggo dog", "hotdogs"),
        ("^a*?b+?$", "aab", "aa"),
        ("[0-9]{2,}", "x12", "x1y2"),
        ("^(a|)+$", "aaa", "b"),
        ("^(){3}a$", "a", "b"),
    ] {
        assert!(found(pattern, yes), "{pattern} {yes}");
        assert!(!found(pattern, no), "{pattern} {no}");
    }
}

#[test]
fn a_character_is_a_code_point() {
    assert!(found("^🐲*$", "🐲🐲"));
    assert!(found("^.$", "🐲"));
    assert!(!found("^..$", "🐲"));
    assert!(found("^\\u{1F432}$", "🐲"));
    assert!(found("^\\uD83D\\uDC32$", "🐲"));
    assert!(found("^[\\uD83D\\uDC32]$", "🐲"));
    // A high surrogate before an escape of no low one stands alone, and the
    // escape after it is read as its own character.
    assert!(found("^\\uD83D?\\u0041$", "A"));
    assert!(!found("\\uD83D\\u0041", "A"));
    assert!(found("^[\\uD83D\\u0041]$", "A"));
    // A low surrogate is joined only to a high one before it, and only as
    // the `\u` escape right after it.
    assert!(found("^[\\u0041\\uDC32]$", "A"));
    assert!(found("^\\u0041xuDC32$", "AxuDC32"));
    assert!(found("^\\u{10FFFF}$", "\u{10FFFF}"));
}

#[test]
fn the_classes_are_ascii_but_white_space() {
    assert!(found("^\\d+$", "0123456789"));
    assert!(!found("^\\d$", "\u{0660}"));
    assert!(found("^\\D$", "\u{0660}"));
    assert!(found("^\\w+$", "aZ_09"));
    assert!(!found("^\\w$", "é"));
    assert!(found("^\\W$", "é"));
    for space in [
        "\t", "\n", "\u{b}", "\u{c}", "\r", " ", "\u{a0}", "\u{1680}", "\u{2000}", "\u{200a}",
        "\u{2028}", "\u{2029}", "\u{202f}", "\u{205f}", "\u{3000}", "\u{feff}",
    ] {
        assert!(found("^\\s$", space), "{space:?}");
        assert!(!found("^\\S$", space), "{space:?}");
    }
    assert!(!found("^\\s$", "\u{200b}"));
    assert!(found("^.$", "a"));
    for end in ["\n", "\r", "\u{2028}", "\u{2029}"] {
        assert!(!found("^.$", end), "{end:?}");
    }
}

#[test]
fn a_class_holds_its_characters_ranges_and_sets() {
    assert!(found("^[abc]$", "b"));
    assert!(!found("^[abc]$", "d"));
    assert!(found("^[^abc]$", "d"));
    assert!(!found("^[^abc]$", "a"));
    assert!(found("^[a-z]+$", "hello"));
    assert!(found("^[a-a]$", "a"));
    assert!(found("^[a-]$", "-"));
    assert!(found("^[-a]$", "-"));
    assert!(found("^[a-c-e]$", "-"));
    assert!(!found("^[a-c-e]$", "d"));
    assert!(found("^[\\d.]+$", "1.5"));
    assert!(found("^[\\D]$", "x"));
    assert!(found("^[\\b]$", "\u{8}"));
    assert!(found("^[\\-]$", "-"));
    assert!(!found("^[]$", "a"));
    assert!(found("^[^]$", "a"));
    assert!(found("^[\\]]$", "]"));
}

#[test]
fn a_word_boundary_is_between_a_word_character_and_another() {
    assert!(found("\\bfoo\\b", "a foo b"));
    assert!(!found("\\bfoo\\b", "afoob"));
    assert!(found("\\Boo\\B", "afoob"));
    assert!(!found("^\\b$", ""));
    assert!(found("\\b", "a"));
}

#[test]
fn escapes_name_the_characters_they_say() {
    assert!(found("^\\t\\n\\r\\f\\v$", "\t\n\r\u{c}\u{b}"));
    assert!(found("^\\cJ$", "\n"));
    assert!(found("^\\ca$", "\u{1}"));
    assert!(found("^\\0$", "\0"));
    assert!(found("^\\x41$", "A"));
    assert!(found("^\\u0041$", "A"));
    assert!(found(
        "^\\^\\$\\\\\\.\\*\\+\\?\\(\\)\\[\\]\\{\\}\\|\\/$",
        "^$\\.*+?()[]{}|/"
    ));
}

#[test]
fn what_is_not_taken_is_refused() {
    for pattern in [
        "(?=a)",
        "(?!a)",
        "(?<=a)",
        "(?<!a)",
        "(a)\\1",
        "\\k<name>",
        "\\p{Letter}",
        "\\P{L}",
        "[\\p{L}]",
        "a{",
        "a{1",
        "a{1,",
        "a{2,1}",
        "{",
        "}",
        "]",
        "*",
        "a**",
        "+a",
        "?",
        "(",
        ")",
        "a)",
        "[a",
        "[z-a]",
        "[\\d-z]",
        "[a-\\d]",
        "\\a",
        "\\-",
        "\\c1",
        "\\c",
        "\\x4",
        "\\u004",
        "\\u{110000}",
        "\\u{}",
        "\\u{41",
        "\\01",
        "[\\01]",
        "[\\B]",
        "^*",
        "$+",
        "\\b?",
        "\\B{1}",
        "(?i:a)",
        "(?<1a>x)",
        "(?<a x)",
        "(?<>x)",
        "\\",
        "[\\",
        "[a-",
    ] {
        assert_eq!(
            Regex::new(pattern, 2_000),
            Err(Refused::Pattern),
            "{pattern}"
        );
    }
}

#[test]
fn groups_nest_no_deeper_than_the_bound() {
    let deep = |depth: usize| format!("{}a{}", "(".repeat(depth), ")".repeat(depth));
    assert!(Regex::new(&deep(parse::MOST_GROUPS), 2_000).is_ok());
    assert_eq!(
        Regex::new(&deep(parse::MOST_GROUPS + 1), 2_000),
        Err(Refused::Pattern)
    );
}

#[test]
fn a_pattern_compiles_to_no_more_instructions_than_the_limit() {
    assert_eq!(size("a"), 2);
    assert_eq!(size("ab"), 3);
    assert_eq!(size("a|b"), 5);
    assert_eq!(size("a*"), 4);
    assert_eq!(size("a{3}"), 4);
    assert_eq!(size("a{1,3}"), 6);
    assert_eq!(size("^"), 2);
    // A class costs a search one for each of its ranges.
    assert_eq!(regex("a").cost(), 2);
    assert_eq!(regex("[ace]").cost(), 4);
    assert_eq!(regex("[a-c]").cost(), 2);
    assert_eq!(regex("\\w").cost(), 5);
    assert_eq!(regex("[ace]{2}").cost(), 7);
    assert!(Regex::new("a{9}", 10).is_ok());
    // An empty part costs a repetition each time it is written, up to the
    // limit and no further.
    assert!(Regex::new("(){10}", 10).is_ok());
    assert_eq!(Regex::new("(){11}", 10), Err(Refused::TooLarge));
    assert_eq!(Regex::new("a{10}", 10), Err(Refused::TooLarge));
    assert_eq!(Regex::new("a{1000000000}", 2_000), Err(Refused::TooLarge));
    assert_eq!(Regex::new("(){1000000000}", 2_000), Err(Refused::TooLarge));
    assert_eq!(
        Regex::new("(){0,1000000000}", 2_000),
        Err(Refused::TooLarge)
    );
    assert_eq!(Regex::new("a", 1), Err(Refused::TooLarge));
}

/// A class of `count` ranges, each one character, none touching the next,
/// written `{repeated}` times.
fn wide(count: u32, repeated: u32) -> String {
    let class: String = (0x4e00..)
        .step_by(2)
        .zip(0..count)
        .filter_map(|(point, _)| char::from_u32(point))
        .collect();
    format!("[{class}]{{{repeated}}}")
}

#[test]
fn a_repeated_class_is_shared_by_each_repetition_and_not_copied() {
    let compiled = regex(&wide(10_000, 1_999));
    assert_eq!(compiled.program.len(), 2_000);
    assert_eq!(compiled.classes.len(), 1_999);
    let first = compiled.classes.first().unwrap();
    assert_eq!(first.ranges().count(), 10_000);
    assert!(
        compiled
            .classes
            .iter()
            .all(|class| Arc::ptr_eq(class, first))
    );
    // A search still costs each repetition's ranges.
    assert_eq!(compiled.cost(), 1_999 * 10_000 + 1);
    assert!(compiled.search(&"\u{4e00}".repeat(1_999)));
    assert!(!compiled.search(&"\u{4e01}".repeat(1_999)));
    // Each class written is its own, even where two say the same.
    let twice = regex("[ab][ab]");
    assert_eq!(twice.classes.len(), 2);
    assert!(!Arc::ptr_eq(&twice.classes[0], &twice.classes[1]));
    assert_eq!(twice.classes[0], twice.classes[1]);
}

#[test]
fn a_long_text_against_a_pattern_that_backtracks_is_searched_in_linear_time() {
    let text = "a".repeat(10_000);
    assert!(!found("^(a+)+$", &format!("{text}b")));
    assert!(found("^(a|a)*$", &text));
}

#[test]
fn a_class_is_merged_and_complemented_over_every_code_point() {
    let class = Class::of(vec![(5, 9), (1, 3), (4, 4), (20, 30), (25, 26)]);
    assert_eq!(class.ranges().collect::<Vec<_>>(), [(1, 9), (20, 30)]);
    assert_eq!(
        class.complement().ranges().collect::<Vec<_>>(),
        [(0, 0), (10, 19), (31, LAST)]
    );
    let all = Class::of(vec![(0, LAST)]);
    assert_eq!(all.complement().ranges().count(), 0);
    assert_eq!(
        Class::of(Vec::new())
            .complement()
            .ranges()
            .collect::<Vec<_>>(),
        [(0, LAST)]
    );
    assert_eq!(
        Class::of(vec![(0, 5)])
            .complement()
            .ranges()
            .collect::<Vec<_>>(),
        [(6, LAST)]
    );
    assert_eq!(Class::escaped('x'), None);
}
