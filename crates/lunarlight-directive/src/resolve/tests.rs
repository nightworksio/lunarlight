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

/// The lines from `first` to `last`.
fn lines(first: usize, last: usize) -> Covers {
    Covers::Lines { first, last }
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
fn a_region_ends_where_its_rules_are_enabled_again() {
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
            lines(1, 6),
            lines(2, 8),
            Covers::Ends(vec![]),
            Covers::Ends(vec![0]),
            Covers::Ends(vec![1]),
        ]
    );
}

#[test]
fn the_regions_an_enable_ends_are_in_their_order() {
    let found = covers(
        [
            alone("lint-disable a", 1),
            alone("lint-disable b", 2),
            alone("lint-enable b a", 3),
        ],
        4,
    );
    assert_eq!(found, [lines(1, 3), lines(2, 3), Covers::Ends(vec![0, 1])]);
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
            lines(1, 5),
            lines(2, 5),
            lines(3, 5),
            Covers::Ends(vec![0, 1, 2]),
            Covers::Nothing(Nothing::Unmatched),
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
            alone("lint-disable a", 5),
        ],
        6,
    );
    assert_eq!(
        found,
        [
            unmatched.clone(),
            unmatched.clone(),
            Covers::Unclosed { first: 3 },
            unmatched,
            Covers::Unclosed { first: 5 },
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
    assert_eq!(found.first(), Some(&lines(1, 20_001)));
    assert_eq!(found.last(), Some(&Covers::Ends(vec![19_999])));
}
