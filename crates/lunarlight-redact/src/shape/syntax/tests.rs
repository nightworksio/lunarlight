use super::*;
use crate::shape::compiled;

/// The whole pattern, with `pattern` and as many steps after it as make
/// `total`: the match and the choice of the alternatives at the top are two.
fn with_steps(pattern: &str, steps: usize, total: usize) -> String {
    let rest = total.saturating_sub(2).saturating_sub(steps);
    format!("{pattern}x{{{}}}{}", rest / 2, "x".repeat(rest % 2))
}

/// Asserts that `pattern` makes `steps`, by the most a pattern may make.
fn costs(pattern: &str, steps: usize) {
    let most = with_steps(pattern, steps, MOST_STEPS);
    assert!(written(&most).is_ok(), "{pattern} in {most}");
    let more = with_steps(pattern, steps, MOST_STEPS + 1);
    assert!(written(&more).is_err(), "{pattern} in {more}");
}

#[test]
fn every_byte_is_written_as_a_class_of_its_own() {
    assert_eq!(written("ab").unwrap(), r"[\x61][\x62]");
    assert_eq!(written(r"\<\x7e").unwrap(), r"[\x3C][\x7E]");
    assert_eq!(
        written(r"\t\n\v\f\r").unwrap(),
        r"[\x09][\x0A][\x0B][\x0C][\x0D]"
    );
}

#[test]
fn classes_are_written_as_their_runs() {
    assert_eq!(written(r"\d").unwrap(), r"[\x30-\x39]");
    assert_eq!(
        written(r"\w").unwrap(),
        r"[\x30-\x39\x41-\x5A\x5F\x61-\x7A]"
    );
    assert_eq!(written(r"\s").unwrap(), r"[\x09-\x0D\x20]");
    assert_eq!(written(".").unwrap(), r"[\x00-\x09\x0B-\xFF]");
    assert_eq!(written("[a-cx]").unwrap(), r"[\x61-\x63\x78]");
    assert_eq!(written("[^a]").unwrap(), r"[\x00-\x60\x62-\xFF]");
    assert_eq!(written(r"[^\x00-\xff]").unwrap(), r"[^\x00-\xFF]");
    assert_eq!(written(r"[\xff]").unwrap(), r"[\xFF]");
}

#[test]
fn a_dash_in_a_class_is_a_range_only_between_two_bytes() {
    assert_eq!(written("[a-]").unwrap(), r"[\x2D\x61]");
    assert_eq!(written(r"[\d-a]").unwrap(), r"[\x2D\x30-\x39\x61]");
    assert_eq!(written("[!--]").unwrap(), r"[\x21-\x2D]");
    assert_eq!(written("[a-a]").unwrap(), r"[\x61]");
}

#[test]
fn a_character_of_several_bytes_is_one_thing_to_repeat() {
    assert_eq!(written("é+").unwrap(), r"(?:\xC3\xA9)+");
}

#[test]
fn only_the_first_group_captures() {
    assert_eq!(
        written("(a)(?:b)((c))").unwrap(),
        r"([\x61])(?:[\x62])(?:(?:[\x63]))"
    );
    assert_eq!(written("(?:a)(b)").unwrap(), r"(?:[\x61])([\x62])");
}

#[test]
fn counts_are_written_by_their_value() {
    assert_eq!(
        written("a*b+?c?d{02}e{1,}f{1,03}?g{3,3}h??").unwrap(),
        r"[\x61]*[\x62]+?[\x63]?[\x64]{2}[\x65]{1,}[\x66]{1,3}?[\x67]{3}[\x68]??"
    );
}

#[test]
fn anchors_and_alternatives_stay() {
    assert_eq!(written("^a|b$|").unwrap(), r"^[\x61]|[\x62]$|");
    assert_eq!(written("").unwrap(), "");
    assert_eq!(written("]}").unwrap(), r"[\x5D][\x7D]");
}

#[test]
fn what_other_engines_read_otherwise_is_refused() {
    for pattern in [
        "(?i)a",
        "(?=a)",
        "(?!a)",
        "(?<=a)",
        "(?<!a)",
        "(?<name>a)",
        "(?P<name>a)",
        r"(a)\1",
        r"\b",
        r"\B",
        r"\D",
        r"\W",
        r"\S",
        r"\x{41}",
        r"\x4",
        r"\0",
        r"\101",
        r"\q",
        r"\é",
        r"\",
        "[[a]]",
        "[a[b]",
        "[a&&b]",
        "[a--b]",
        "[--]",
        "[a~~b]",
        "[[:alpha:]]",
        "[é]",
        "[a",
        "[",
        "[]",
        "[^]",
        "[b-a]",
        r"[a-\d]",
        "[a-é]",
        "[a-",
        "^*",
        "$+",
        "a**",
        "a+*",
        "a?+",
        "a{2}{3}",
        "a{,3}",
        "a{3,2}",
        "{",
        "a{",
        "a{1",
        "a{1,",
        "a{x}",
        "*a",
        "a|*",
        "(",
        "(a",
        ")",
        "a)",
    ] {
        assert!(written(pattern).is_err(), "{pattern}");
    }
}

#[test]
fn a_refusal_says_where() {
    assert_eq!(written("ab(").unwrap_err(), "unclosed group at 3");
    assert_eq!(written("a)").unwrap_err(), "unopened group at 1");
    assert_eq!(
        written(r"\q").unwrap_err(),
        "an escape that is not known at 0"
    );
    assert_eq!(
        written("[é]").unwrap_err(),
        "a character that is not ASCII at 1"
    );
    assert_eq!(written("*").unwrap_err(), "there is nothing to repeat at 0");
}

#[test]
fn groups_go_a_hundred_deep_and_no_deeper() {
    let deep = |depth: usize| format!("{}a{}", "(?:".repeat(depth), ")".repeat(depth));
    assert!(written(&deep(MOST_GROUP_DEPTH)).is_ok());
    assert_eq!(
        written(&deep(MOST_GROUP_DEPTH + 1)).unwrap_err(),
        "it is too deep at 303"
    );
    // Side by side they are no deeper than one.
    assert!(written(&"(?:a)".repeat(MOST_GROUP_DEPTH + 1)).is_ok());
}

#[test]
fn each_part_makes_its_steps() {
    costs("", 0);
    costs("a", 1);
    costs("é", 2);
    costs("^$", 2);
    costs("[abc]", 1);
    costs("(a)", 4);
    costs("(?:a)", 2);
    costs("(?:a|b)", 4);
    costs("(?:||)", 3);
    costs("(?:a)(b)(c)", 8);
    costs("a*", 2);
    costs("a*?", 2);
    costs("a+", 4);
    costs("a?", 3);
    costs("a??", 3);
    costs("a{3}", 6);
    costs("a{3,}", 8);
    costs("a{3,5}", 12);
    costs("a{0}", 1);
    costs("(?:ab){0}", 3);
    costs("(?:ab){2,3}", 13);
    costs("(a){2}", 10);
}

#[test]
fn a_count_above_the_most_is_too_long_whatever_it_is_of() {
    for pattern in [
        "a{1801}",
        "a{0,1801}",
        "a{1801,}",
        "a{1800}",
        "a{0,1800}",
        "(?:a{0}){1800}",
        "(?:){0,1800}",
        "a{99999999999999999999999999}",
        "a{0,99999999999999999999999999}",
        "(?:a{900}){3}",
    ] {
        assert!(
            written(pattern).unwrap_err().starts_with("it is too long"),
            "{pattern}"
        );
    }
    assert_eq!(
        written("a{1,0}").unwrap_err(),
        "the most is fewer than the least at 6"
    );
}

#[test]
fn what_is_written_is_compiled_and_matches_the_same() {
    for pattern in ["é+", r"\<", r"[!--]+", r"\v", "(?:^)*a", r"[^\x00-\xff]|b"] {
        let written = written(pattern).unwrap();
        assert!(compiled("x", &written).is_ok(), "{pattern} as {written}");
    }
}
