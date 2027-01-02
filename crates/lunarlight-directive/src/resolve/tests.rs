//! What directives cover, and what covers nothing.

use super::*;

/// A comment holding `text`, on `first` to `last`.
fn comment(text: &str, first: usize, last: usize, trailing: bool) -> Comment<'_> {
    Comment {
        text,
        first,
        last,
        trailing,
    }
}

/// A comment of one line, alone on it.
fn alone(text: &str, line: usize) -> Comment<'_> {
    comment(text, line, line, false)
}

/// What each directive of `comments` covers, in a file of `lines` lines.
fn covers<'text>(comments: impl IntoIterator<Item = Comment<'text>>, lines: usize) -> Vec<Covers> {
    resolve("lint", comments, lines)
        .into_iter()
        .map(|reach| reach.covers)
        .collect()
}

/// The lines from `first` to `last`, of a directive that tells no rule.
fn lines(first: usize, last: usize) -> Covers {
    spans(first, last, &[])
}

/// The lines from `first` to `last`, with the last line of each rule told.
fn spans(first: usize, last: usize, rules: &[(&str, usize)]) -> Covers {
    Covers::Lines {
        first,
        last,
        rules: rules
            .iter()
            .map(|(rule, last)| ((*rule).to_owned(), *last))
            .collect(),
    }
}

/// A region from `first` that no enable ends, with where each rule told
/// ends.
fn unclosed(first: usize, rules: &[(&str, Option<usize>)]) -> Covers {
    Covers::Unclosed {
        first,
        rules: rules
            .iter()
            .map(|(rule, last)| ((*rule).to_owned(), *last))
            .collect(),
    }
}

/// What an enable ends: each rule by its region, none for a region of every
/// rule.
fn ends(ended: &[(usize, Option<&str>)]) -> Covers {
    Covers::Ends(
        ended
            .iter()
            .map(|(region, rule)| (*region, rule.map(str::to_owned)))
            .collect(),
    )
}

#[test]
fn an_ignore_covers_the_line_it_trails_or_the_one_after_it() {
    let found = covers(
        [
            comment("lint-ignore", 2, 3, true),
            comment("lint-ignore", 4, 5, false),
            comment("lint-ignore-next-line", 6, 6, true),
            alone("lint-ignore-file", 9),
        ],
        9,
    );
    assert_eq!(found, [lines(2, 2), lines(6, 6), lines(7, 7), Covers::File]);
}

#[test]
fn an_ignore_tells_each_rule_it_names_once() {
    let found = covers(
        [
            comment("lint-ignore a b a", 2, 2, true),
            alone("lint-ignore-next-line b", 3),
        ],
        5,
    );
    assert_eq!(
        found,
        [spans(2, 2, &[("a", 2), ("b", 2)]), spans(4, 4, &[("b", 4)])]
    );
}

#[test]
fn a_line_after_the_last_is_nothing() {
    let past = Covers::Nothing(Nothing::PastTheEnd);
    let found = covers(
        [alone("lint-ignore", 3), alone("lint-ignore-next-line", 3)],
        3,
    );
    assert_eq!(found, [past.clone(), past]);
    assert_eq!(covers([alone("lint-ignore", 2)], 3), [lines(3, 3)]);
}

#[test]
fn a_comment_without_a_directive_gives_nothing_and_keeps_its_index() {
    let reaches = resolve(
        "lint",
        [
            alone("a note", 1),
            alone("other-ignore", 2),
            alone("lint-ignore", 3),
        ],
        5,
    );
    assert_eq!(reaches.len(), 1);
    assert_eq!(reaches[0].comment, 2);
    assert_eq!(reaches[0].directive.form, Form::Ignore);
}

#[test]
fn each_rule_of_a_region_ends_where_it_is_enabled_again() {
    let found = covers(
        [
            alone("lint-disable a b a", 1),
            alone("lint-disable", 2),
            alone("lint-enable a", 4),
            alone("lint-enable b c", 6),
            alone("lint-enable", 8),
        ],
        10,
    );
    assert_eq!(
        found,
        [
            spans(1, 6, &[("a", 4), ("b", 6)]),
            spans(2, 8, &[("a", 4), ("b", 6), ("c", 6)]),
            ends(&[(0, Some("a"))]),
            ends(&[(0, Some("b"))]),
            ends(&[(1, None)]),
        ]
    );
}

#[test]
fn the_rules_an_enable_ends_are_in_the_order_of_their_regions() {
    let found = covers(
        [
            alone("lint-disable a", 1),
            alone("lint-disable b", 2),
            alone("lint-enable b a", 3),
        ],
        4,
    );
    assert_eq!(
        found,
        [
            spans(1, 3, &[("a", 3)]),
            spans(2, 3, &[("b", 3)]),
            ends(&[(0, Some("a")), (1, Some("b"))]),
        ]
    );
    // Those of one region, in the order the enable names them.
    let found = covers(
        [alone("lint-disable a b", 1), alone("lint-enable b a a", 2)],
        3,
    );
    assert_eq!(
        found,
        [
            spans(1, 2, &[("a", 2), ("b", 2)]),
            ends(&[(0, Some("b")), (0, Some("a"))]),
        ]
    );
}

#[test]
fn an_enable_of_no_rule_ends_every_region() {
    let found = covers(
        [
            alone("lint-disable a", 1),
            alone("lint-disable", 2),
            alone("lint-disable b", 3),
            comment("lint-enable", 5, 6, false),
            alone("lint-enable a", 7),
        ],
        9,
    );
    assert_eq!(
        found,
        [
            spans(1, 5, &[("a", 5)]),
            lines(2, 5),
            spans(3, 5, &[("b", 5)]),
            ends(&[(0, Some("a")), (1, None), (2, Some("b"))]),
            Covers::Nothing(Nothing::Unmatched),
        ]
    );
}

#[test]
fn an_enable_of_no_rule_ends_only_the_rules_still_disabled() {
    let found = covers(
        [
            alone("lint-disable a b", 1),
            alone("lint-enable a", 2),
            alone("lint-enable", 3),
        ],
        4,
    );
    assert_eq!(
        found,
        [
            spans(1, 3, &[("a", 2), ("b", 3)]),
            ends(&[(0, Some("a"))]),
            ends(&[(0, Some("b"))]),
        ]
    );
}

#[test]
fn an_enable_of_named_rules_narrows_the_regions_of_every_rule() {
    let found = covers(
        [
            alone("lint-disable", 1),
            alone("lint-disable", 2),
            alone("lint-enable a", 3),
            alone("lint-enable a", 4),
            alone("lint-enable b", 5),
            alone("lint-disable c", 6),
            alone("lint-enable c d", 7),
            alone("lint-enable e f", 8),
            alone("lint-enable", 9),
        ],
        10,
    );
    let told = [("a", 3), ("b", 5), ("c", 7), ("d", 7), ("e", 8), ("f", 8)];
    assert_eq!(
        found,
        [
            spans(1, 9, &told),
            spans(2, 9, &told),
            Covers::Narrows(vec![0, 1]),
            Covers::Nothing(Nothing::Unmatched),
            Covers::Narrows(vec![0, 1]),
            spans(6, 7, &[("c", 7)]),
            ends(&[(5, Some("c"))]),
            Covers::Narrows(vec![0, 1]),
            ends(&[(0, None), (1, None)]),
        ]
    );
}

#[test]
fn what_nothing_waits_for_is_unmatched_and_an_open_region_unclosed() {
    let unmatched = Covers::Nothing(Nothing::Unmatched);
    let found = covers(
        [
            alone("lint-enable", 1),
            alone("lint-enable a", 2),
            alone("lint-disable", 3),
            alone("lint-enable a", 4),
            alone("lint-disable a b", 5),
            alone("lint-enable b", 6),
        ],
        7,
    );
    assert_eq!(
        found,
        [
            unmatched.clone(),
            unmatched,
            unclosed(3, &[("a", Some(4)), ("b", Some(6))]),
            Covers::Narrows(vec![2]),
            unclosed(5, &[("a", None), ("b", Some(6))]),
            ends(&[(4, Some("b"))]),
        ]
    );
}

#[test]
fn many_regions_are_resolved_in_one_pass() {
    let disables: Vec<String> = (0..20_000)
        .map(|rule| format!("lint-disable r{rule}"))
        .collect();
    let enables: Vec<String> = (0..20_000)
        .map(|rule| format!("lint-enable r{rule} x"))
        .collect();
    let comments = disables
        .iter()
        .chain(&enables)
        .enumerate()
        .map(|(line, text)| alone(text, line + 1));
    let found = covers(comments, 40_000);
    assert_eq!(found.first(), Some(&spans(1, 20_001, &[("r0", 20_001)])));
    assert_eq!(found.last(), Some(&ends(&[(19_999, Some("r19999"))])));
}
