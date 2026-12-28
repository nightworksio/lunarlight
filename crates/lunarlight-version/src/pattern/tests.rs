use lunarlight_said::Says as _;
use lunarlight_testkit::every_text;

use super::*;
use crate::Step;

fn pattern(text: &str) -> BumpPattern {
    BumpPattern::new(text).unwrap()
}

fn bump(package: &str, from: Option<&str>, to: Option<&str>) -> Bump {
    Bump {
        package: package.to_owned(),
        from: from.map(str::to_owned),
        to: to.map(str::to_owned),
    }
}

#[test]
fn a_pattern_reads_the_package_and_both_versions() {
    let read = pattern("deps: {package} {from} -> {to}");
    assert_eq!(read.as_str(), "deps: {package} {from} -> {to}");
    assert_eq!(
        read.read("deps: serde 1.0.1 -> v1.0.2"),
        Some(bump("serde", Some("1.0.1"), Some("1.0.2")))
    );
    assert_eq!(
        read.read("DEPS: Serde V1 -> 2"),
        Some(bump("Serde", Some("1"), Some("2")))
    );
    assert_eq!(read.read("deps: serde 1.0.1 -> "), None);
    assert_eq!(read.read("deps: serde 1.0.1 ->"), None);
    assert_eq!(read.read("deps: serde 1.0.1 -> 2 now"), None);
}

#[test]
fn a_pattern_without_to_reads_the_package_alone() {
    let read = pattern("deps: refresh {package}");
    assert_eq!(
        read.read("DEPS: Refresh lockfile"),
        Some(bump("lockfile", None, None))
    );
    assert_eq!(read.read("deps: refresh "), None);
    assert_eq!(read.read("deps: refres"), None);
    assert_eq!(
        read.read("deps: refresh lockfile "),
        Some(bump("lockfile ", None, None))
    );
}

#[test]
fn a_letter_is_read_in_either_ascii_case_and_nothing_else_is() {
    let read = pattern("Bump {package}");
    assert_eq!(read.read("bUMP x"), Some(bump("x", None, None)));
    // The Kelvin sign folds to `k` in Unicode, not in ASCII.
    assert_eq!(pattern("k{package}").read("\u{212a}x"), None);
    assert_eq!(pattern("é{package}").read("Éx"), None);
    assert_eq!(
        pattern("é{package}").read("éx"),
        Some(bump("x", None, None))
    );
}

#[test]
fn a_version_takes_the_whole_run_up_to_white_space() {
    let read = pattern("{package} -> {to}");
    assert_eq!(
        read.read("a -> 1.2.3"),
        Some(bump("a", None, Some("1.2.3")))
    );
    assert_eq!(read.read("a -> 1.2.3 now"), None);
    assert_eq!(read.read("a -> "), None);
    let trailing = pattern("{package} -> {to} *");
    assert_eq!(
        trailing.read("a -> 1.2 now"),
        Some(bump("a", None, Some("1.2")))
    );
    let glued = pattern("{package} -> {to}*");
    assert_eq!(
        glued.read("a -> 1.2 now"),
        Some(bump("a", None, Some("1.2")))
    );
    // A run ends at any white space, a tab and a no-break space among it,
    // and a space in the pattern is a space and nothing else.
    for space in ['\t', '\u{a0}', '\u{2003}'] {
        let title = format!("a -> 1.2{space}now");
        assert_eq!(
            glued.read(&title),
            Some(bump("a", None, Some("1.2"))),
            "{space:?}"
        );
        assert_eq!(trailing.read(&title), None, "{space:?}");
    }
    let tight = pattern("{package}@{from}..{to}");
    assert_eq!(tight.read("a@1..2"), None, "the run takes `1..2` whole");
}

#[test]
fn the_package_is_the_shortest_run_that_lets_the_rest_match() {
    let read = pattern("{package} to {to}");
    assert_eq!(
        read.read("a to b to 3"),
        Some(bump("a to b", None, Some("3")))
    );
    let spaced = pattern("{package} to {to}*");
    assert_eq!(spaced.read("a to b to 3"), Some(bump("a", None, Some("b"))));
    assert_eq!(spaced.read(" to 3"), None);
    let any = pattern("*{package}");
    assert_eq!(any.read("abc"), Some(bump("abc", None, None)));
    let first = pattern("{package}*");
    assert_eq!(first.read("abc"), Some(bump("a", None, None)));
}

#[test]
fn a_v_before_a_digit_is_left_off_a_version_and_nothing_else() {
    let read = pattern("{package} {from} {to}");
    assert_eq!(read.read("a v1 V2"), Some(bump("a", Some("1"), Some("2"))));
    assert_eq!(
        read.read("a vnext v"),
        Some(bump("a", Some("vnext"), Some("v")))
    );
    assert_eq!(
        read.read("v1 v1 v1"),
        Some(bump("v1", Some("1"), Some("1")))
    );
}

#[test]
fn a_title_is_read_only_up_to_its_most_bytes() {
    let read = pattern("{package}");
    let long = "x".repeat(MOST_TITLE_BYTES);
    assert_eq!(read.read(&long), Some(bump(&long, None, None)));
    assert_eq!(read.read(&format!("{long}x")), None);
    assert_eq!(read.read(""), None);
}

#[test]
fn many_wildcards_against_a_long_title_still_answer() {
    let read = pattern("*a*a*a*a*a*a*a*a*{package}*b");
    let title = "a".repeat(MOST_TITLE_BYTES);
    assert_eq!(read.read(&title), None);
    let stars = pattern(&format!(
        "{}{{package}}",
        "*".repeat(MOST_PATTERN_BYTES - 9)
    ));
    assert_eq!(stars.read(&title), Some(bump(&title, None, None)));
    // A version may start and end anywhere, and is held at each end to
    // what follows it.
    let versions = pattern("*{from}*{package}*{to}");
    assert_eq!(versions.read(&title), None);
}

#[test]
fn runs_of_stars_are_one() {
    assert_eq!(parts("**{package}***"), parts("*{package}*"));
    assert_eq!(
        parts("a**{package}"),
        Ok(vec![Part::Character('a'), Part::Any, Part::Package])
    );
    assert_eq!(
        pattern("**{package}***").read("ab"),
        Some(bump("a", None, None))
    );
}

#[test]
fn what_a_glob_reads_otherwise_stands_for_itself() {
    for (written, title) in [
        ("{package}?", "a?"),
        ("{package}\\", "a\\"),
        ("\\*{package}", "\\*a"),
        ("[ab]{package}", "[AB]x"),
        ("}{package}}", "}a}"),
        ("{package}/{to}", "a/b/2"),
        ("{package}**/*{to}", "a/b/2"),
    ] {
        assert!(
            pattern(written).read(title).is_some(),
            "{written:?} {title:?}"
        );
    }
    assert_eq!(pattern("{package}?").read("ab"), None);
    assert_eq!(pattern("[ab]{package}").read("ax"), None);
    assert_eq!(pattern("\\*{package}").read("xa"), None);
    assert_eq!(
        pattern("{package}/{to}").read("A/B/2"),
        Some(bump("A", None, Some("B/2"))),
        "a `/` is a character like any other"
    );
}

#[test]
fn a_pattern_names_its_package_once_and_no_other_placeholder() {
    let refused = |text: &str| BumpPattern::new(text).unwrap_err();
    assert_eq!(refused("Bump {to}"), PatternError::NoPackage);
    assert_eq!(refused(""), PatternError::NoPackage);
    assert_eq!(
        refused("{package} {package}"),
        PatternError::Repeated {
            placeholder: "package"
        }
    );
    assert_eq!(
        refused("{to} {package} {to}"),
        PatternError::Repeated { placeholder: "to" }
    );
    assert_eq!(
        refused("{package} {from} {from}"),
        PatternError::Repeated {
            placeholder: "from"
        }
    );
    assert_eq!(
        refused("{to}{to}{from}{from}"),
        PatternError::Repeated {
            placeholder: "from"
        },
        "`from` is named before `to`"
    );
    assert_eq!(
        refused("{package} {by}"),
        PatternError::Unknown {
            placeholder: "by".to_owned()
        }
    );
    assert_eq!(
        refused("{Package}"),
        PatternError::Unknown {
            placeholder: "Package".to_owned()
        }
    );
    assert_eq!(
        refused("{} {package}"),
        PatternError::Unknown {
            placeholder: String::new()
        }
    );
    assert_eq!(
        refused("{package}{package}{x"),
        PatternError::Unclosed,
        "a placeholder is read as it is written, before any is counted"
    );
    assert_eq!(
        refused("{x} {y"),
        PatternError::Unknown {
            placeholder: "x".to_owned()
        }
    );
    assert_eq!(
        refused(&"x".repeat(MOST_PATTERN_BYTES + 1)),
        PatternError::TooLong {
            limit: MOST_PATTERN_BYTES
        }
    );
    let longest = format!("{{package}}{}", "x".repeat(MOST_PATTERN_BYTES - 9));
    assert!(BumpPattern::new(&longest).is_ok());
    assert!(BumpPattern::new("}{package}").is_ok());
}

#[test]
fn each_refusal_has_a_kind_and_says_what_is_wrong() {
    let cases = [
        (
            PatternError::TooLong { limit: 9 },
            "too_long",
            "a bump pattern is longer than 9 bytes",
        ),
        (
            PatternError::Unclosed,
            "unclosed",
            "a bump pattern closes each {placeholder}",
        ),
        (
            PatternError::Unknown {
                placeholder: "by".to_owned(),
            },
            "unknown",
            "a bump pattern names {package}, {from} and {to}, not {by}",
        ),
        (
            PatternError::Repeated { placeholder: "to" },
            "repeated",
            "a bump pattern names {to} once",
        ),
        (
            PatternError::NoPackage,
            "no_package",
            "a bump pattern names the package as {package}",
        ),
    ];
    for (error, kind, message) in cases {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn a_placeholder_nobody_knows_stays_with_the_one_who_wrote_it() {
    let unknown = PatternError::Unknown {
        placeholder: "name".to_owned(),
    };
    assert_eq!(
        unknown.said().json(),
        r#"{"id":"version.pattern.unknown","arguments":{"placeholder":null}}"#
    );
    let repeated = PatternError::Repeated {
        placeholder: "from",
    };
    assert_eq!(
        repeated.said().json(),
        r#"{"id":"version.pattern.repeated","arguments":{"placeholder":"from"}}"#
    );
}

#[test]
fn a_configuration_s_patterns_read_before_the_bots_forms() {
    let own = [pattern("Bump {package} *")];
    let title = "Bump serde from 1 to 2";
    assert_eq!(
        Bump::read_with(title, &own),
        Some(bump("serde", None, None))
    );
    assert_eq!(
        Bump::read_with(title, &[]),
        Some(bump("serde", Some("1"), Some("2")))
    );
    let several = [pattern("deps: {package} {to}"), pattern("deps: {package}")];
    assert_eq!(
        Bump::read_with("deps: a 2", &several),
        Some(bump("a", None, Some("2")))
    );
    assert_eq!(
        Bump::read_with("deps: a", &several),
        Some(bump("a", None, None))
    );
    assert_eq!(Bump::read_with("Fix a typo", &several), None);
}

#[test]
fn a_bump_s_size_is_the_first_of_three_numbers_that_moves() {
    let size = |from: &str, to: &str| {
        pattern("{package} {from} {to}")
            .read(&format!("x {from} {to}"))
            .unwrap()
            .size()
    };
    assert_eq!(size("1.0.1", "1.0.2"), Some(Step::Patch));
    assert_eq!(size("1.0.1", "1.1.0"), Some(Step::Minor));
    assert_eq!(size("1.9", "2"), Some(Step::Major));
    assert_eq!(size("v1.9", "V2"), Some(Step::Major));
    assert_eq!(size("0.3", "0.3.1"), Some(Step::Patch));
    assert_eq!(size("2.0.0", "1.0.0"), Some(Step::Major));
    assert_eq!(size("1.2.3", "1.2.3"), Some(Step::Same));
    assert_eq!(size("1.2", "1.2.0"), Some(Step::Same));
    assert_eq!(size("01.2", "1.3"), Some(Step::Minor));
    assert_eq!(size("1.2.3-beta", "1.2.3"), None);
    assert_eq!(size("1..2", "1.2"), None);
    assert_eq!(size("1.2.", "1.2"), None);
    assert_eq!(size("1.2.3.4", "1.2.3.5"), None);
    assert_eq!(size("1.2.3", "1.2.3.4"), None);
    assert_eq!(size("^1.2", "1.3"), None);
    assert_eq!(size("18446744073709551615", "1"), Some(Step::Major));
    assert_eq!(size("18446744073709551616", "1"), None);
    let alone = |title: &str, read: &str| pattern(read).read(title).unwrap().size();
    assert_eq!(alone("a 1", "{package} {to}"), None);
    assert_eq!(alone("a 1", "{package} {from}"), None);
    let read = |title: &str| Bump::read(title).unwrap().size();
    assert_eq!(read("Bump a from 1.0 to 1.1"), Some(Step::Minor));
    assert_eq!(read("Update dependency a to v2"), None);
}

/// The search the glob stands for, written as a search: each part, from
/// the first, takes the shortest run that lets the rest match.
fn searched(
    parts: &[Part],
    text: &[char],
    at: usize,
    taken: &mut Vec<(Part, usize, usize)>,
) -> bool {
    let Some((part, rest)) = parts.split_first() else {
        return at == text.len();
    };
    let ends: Vec<usize> = match part {
        Part::Character(wanted) => text
            .get(at)
            .filter(|held| held.eq_ignore_ascii_case(wanted))
            .map(|_| vec![at.saturating_add(1)])
            .unwrap_or_default(),
        Part::Any => (at..=text.len()).collect(),
        Part::Package => (at.saturating_add(1)..=text.len()).collect(),
        Part::From | Part::To => {
            let end = text[at..]
                .iter()
                .position(|character| character.is_whitespace())
                .map_or(text.len(), |run| at.saturating_add(run));
            if end > at { vec![end] } else { vec![] }
        }
    };
    for end in ends {
        let kept = taken.len();
        if searched(rest, text, end, taken) {
            taken.push((*part, at, end));
            return true;
        }
        taken.truncate(kept);
    }
    false
}

#[test]
fn the_glob_answers_what_a_search_does_for_every_small_pattern_and_title() {
    let pieces = ["a", " ", "*", "?", "{package}", "{from}", "{to}"];
    let patterns = every_text(&pieces, 4);
    let titles = every_text(&["A", "b", " ", "?"], 4);
    let mut read = 0_usize;
    for written in &patterns {
        let (Ok(pattern), Ok(parts)) = (BumpPattern::new(written), parts(written)) else {
            continue;
        };
        for title in &titles {
            let text: Vec<char> = title.chars().collect();
            let mut taken = Vec::new();
            let expected = searched(&parts, &text, 0, &mut taken).then(|| {
                let run = |wanted: Part| {
                    taken
                        .iter()
                        .find(|(part, _, _)| *part == wanted)
                        .map(|(_, start, end)| String::from_iter(&text[*start..*end]))
                };
                Bump {
                    package: run(Part::Package).unwrap(),
                    from: run(Part::From).as_deref().map(bare).map(str::to_owned),
                    to: run(Part::To).as_deref().map(bare).map(str::to_owned),
                }
            });
            read += usize::from(expected.is_some());
            assert_eq!(pattern.read(title), expected, "{written:?} {title:?}");
        }
    }
    assert!(read > 10_000, "{read}");
}
