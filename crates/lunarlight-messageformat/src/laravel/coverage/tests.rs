use super::*;
use crate::Category::{Few, Many, One, Other, Two, Zero};
use crate::laravel::coverage::Extent::{Fully, NotAtAll, Partly};

fn coverage(text: &str, locale: &str) -> (Vec<(Category, Extent)>, Vec<ChoiceFinding>) {
    let coverage = Choice::parse(text).coverage(locale);
    (coverage.categories().to_vec(), coverage.findings().to_vec())
}

const fn partly(category: Category, count: u64, segment: usize) -> ChoiceFinding {
    ChoiceFinding::PartlyCovered {
        category,
        count,
        segment,
    }
}

const fn not_covered(category: Category, count: u64, segment: usize) -> ChoiceFinding {
    ChoiceFinding::NotCovered {
        category,
        count,
        segment,
    }
}

const fn missing(form: usize, count: u64) -> ChoiceFinding {
    ChoiceFinding::MissingForm { form, count }
}

const fn unused(segment: usize) -> ChoiceFinding {
    ChoiceFinding::UnusedSegment { segment }
}

const fn empty(segment: usize) -> ChoiceFinding {
    ChoiceFinding::EmptyCondition { segment }
}

/// The counts a pattern shows for these bounds.
fn shown(pattern: &Pattern, bounds: &[u64]) -> Vec<u64> {
    let mut shown = Vec::new();
    pattern.counts(bounds, |count| shown.push(count));
    shown
}

fn pattern(locale: &str) -> Pattern {
    let told = Told::of(locale);
    Pattern::of(&told.forms, told.rules)
}

#[test]
fn a_message_without_conditions_is_where_laravel_puts_each_count() {
    assert_eq!(
        coverage("One|Many", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("a|b|c", "pl"),
        (vec![(One, Fully), (Few, Fully), (Many, Fully)], vec![])
    );
    assert_eq!(
        coverage("a|b|c", "ru"),
        (vec![(One, Fully), (Few, Fully), (Many, Fully)], vec![])
    );
    assert_eq!(
        coverage("a|b|c", "lv"),
        (vec![(Zero, Fully), (One, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("a|b|c|d", "cy"),
        (
            vec![
                (Zero, Fully),
                (One, Fully),
                (Two, Fully),
                (Few, Fully),
                (Many, Fully),
                (Other, Fully)
            ],
            vec![]
        )
    );
    assert_eq!(
        coverage("un|plusieurs", "fr"),
        (vec![(One, Fully), (Many, Fully), (Other, Fully)], vec![])
    );
}

#[test]
fn a_form_without_a_segment_takes_the_first_and_is_missing() {
    assert_eq!(
        coverage("a|b", "ru"),
        (
            vec![(One, Fully), (Few, Fully), (Many, NotAtAll)],
            vec![not_covered(Many, 0, 0), missing(2, 0)]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,*] b", "pl"),
        (
            vec![(One, Fully), (Few, Fully), (Many, NotAtAll)],
            vec![not_covered(Many, 0, 0), missing(2, 0)]
        )
    );
    assert_eq!(
        coverage("a|b", "ar"),
        (
            vec![
                (Zero, Fully),
                (One, Fully),
                (Two, NotAtAll),
                (Few, NotAtAll),
                (Many, NotAtAll),
                (Other, NotAtAll)
            ],
            vec![
                not_covered(Two, 2, 0),
                not_covered(Few, 3, 0),
                not_covered(Many, 11, 0),
                not_covered(Other, 100, 0),
                missing(2, 2),
                missing(3, 3),
                missing(4, 11),
                missing(5, 100)
            ]
        )
    );
}

#[test]
fn a_segment_no_count_takes_is_unused() {
    assert_eq!(
        coverage("a|b|c|d", "ru"),
        (
            vec![(One, Fully), (Few, Fully), (Many, Fully)],
            vec![unused(3)]
        )
    );
    assert_eq!(
        coverage("a|b", "pt-BR"),
        (
            vec![(One, Fully), (Many, Fully), (Other, Fully)],
            vec![unused(1)]
        )
    );
    assert_eq!(
        coverage("[*,*] a|b", "en"),
        (
            vec![(One, NotAtAll), (Other, Fully)],
            vec![not_covered(One, 1, 0), unused(1)]
        )
    );
    assert_eq!(
        coverage("{1} a|[1,*] b|{1} c", "ja"),
        (vec![(Other, Fully)], vec![unused(2)])
    );
}

#[test]
fn a_message_of_one_segment_is_all_there_is_to_take() {
    assert_eq!(
        coverage("a", "ru"),
        (vec![(One, Fully), (Few, Fully), (Many, Fully)], vec![])
    );
    assert_eq!(
        coverage("{1} x", "ru"),
        (vec![(One, Fully), (Few, Fully), (Many, Fully)], vec![])
    );
    assert_eq!(
        coverage("{5} a", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![])
    );
}

#[test]
fn a_count_strays_where_it_takes_a_segment_for_counts_unlike_it() {
    assert_eq!(
        coverage("{1} dzień|[2,4] dni|[5,*] dni", "pl"),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 22, 2)]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,4] b|[5,*] c", "ru"),
        (
            vec![(One, Partly), (Few, Partly), (Many, Fully)],
            vec![partly(One, 21, 2), partly(Few, 22, 2)]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,4] b|[5,*] c", "cs"),
        (vec![(One, Fully), (Few, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("{0} a|{1} b|{2} c|[3,10] d|[11,99] e|[100,*] f", "ar"),
        (
            vec![
                (Zero, Fully),
                (One, Fully),
                (Two, Fully),
                (Few, Partly),
                (Many, Partly),
                (Other, Fully)
            ],
            vec![partly(Few, 103, 5), partly(Many, 111, 5)]
        )
    );
    assert_eq!(
        coverage("{0} nav|{1} viens|[2,*] daudz", "lv"),
        (
            vec![(Zero, Fully), (One, Partly), (Other, Fully)],
            vec![partly(One, 21, 2)]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,4] b|[5,21] c|[22,24] d|[25,*] e", "pl"),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 32, 4)]
        )
    );
    assert_eq!(
        coverage("a|b|c|[150,*] d", "pl"),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 152, 3)]
        )
    );
    assert_eq!(
        coverage("a|b|c|[150,160] d", "pl"),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 152, 3)]
        )
    );
}

#[test]
fn a_condition_names_its_last_count_where_it_has_one() {
    assert_eq!(
        coverage("[0,1] a|[2,*] b", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("[0,1] a|[2,*] b", "mk"),
        (
            vec![(One, Partly), (Other, Fully)],
            vec![partly(One, 21, 1)]
        )
    );
    assert_eq!(
        coverage("[1,21] a|[2,*] b", "ru"),
        (
            vec![(One, Partly), (Few, Partly), (Many, NotAtAll)],
            vec![
                partly(One, 31, 1),
                partly(Few, 2, 0),
                not_covered(Many, 0, 0),
                missing(2, 0)
            ]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,18446744073709551615] b", "ru"),
        (
            vec![(One, Partly), (Few, Fully), (Many, NotAtAll)],
            vec![partly(One, 21, 1), not_covered(Many, 0, 0), missing(2, 0)]
        )
    );
}

#[test]
fn laravels_rule_tells_counts_apart_only_where_it_has_one() {
    assert_eq!(
        coverage("{0} a|{1} b|[2,*] c", "fr"),
        (vec![(One, Fully), (Many, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("{0} a|{1} b|[2,*] c", "pt-BR"),
        (
            vec![(One, Fully), (Many, NotAtAll), (Other, Fully)],
            vec![not_covered(Many, 1_000_000, 2)]
        )
    );
    assert_eq!(
        coverage("[0,1] um|[2,*] muitos", "pt_BR"),
        (vec![(One, Fully), (Many, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("{1} a|{2} b|[3,4] c|[5,*] d", "dsb"),
        (
            vec![(One, Partly), (Two, Partly), (Few, Partly), (Other, Partly)],
            vec![
                partly(One, 101, 3),
                partly(Two, 102, 3),
                partly(Few, 103, 3),
                partly(Other, 0, 0)
            ]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,*] b", "kw"),
        (
            vec![
                (Zero, NotAtAll),
                (One, Fully),
                (Two, Fully),
                (Few, NotAtAll),
                (Many, NotAtAll),
                (Other, NotAtAll)
            ],
            vec![
                not_covered(Zero, 0, 0),
                not_covered(Few, 3, 1),
                not_covered(Many, 21, 1),
                not_covered(Other, 4, 1)
            ]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,*] b", "tr"),
        (
            vec![(One, Fully), (Other, Partly)],
            vec![partly(Other, 0, 0)]
        )
    );
    assert_eq!(
        coverage("{1} a|[2,*] b", "not a locale"),
        (vec![(Other, Fully)], vec![])
    );
}

#[test]
fn a_segment_after_one_with_a_condition_is_a_segment_too_far() {
    assert_eq!(
        coverage("{0} None|{1} One|[2,*] Many", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("{0} None|One|Many", "en"),
        (
            vec![(One, NotAtAll), (Other, Partly)],
            vec![not_covered(One, 1, 0), partly(Other, 2, 1), unused(2)]
        )
    );
    assert_eq!(
        coverage("{0} None|Many", "en"),
        (
            vec![(One, NotAtAll), (Other, Partly)],
            vec![not_covered(One, 1, 0), partly(Other, 2, 1)]
        )
    );
    assert_eq!(
        coverage("One|Many|{0} None", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![])
    );
    assert_eq!(
        coverage("[1,18446744073709551615] a|b", "en"),
        (
            vec![(One, Fully), (Other, NotAtAll)],
            vec![not_covered(Other, 0, 1)]
        )
    );
}

#[test]
fn a_condition_that_holds_no_count_is_empty() {
    assert_eq!(
        coverage("{1.5} a|{} b|c", "en"),
        (
            vec![(One, Fully), (Other, Fully)],
            vec![empty(0), empty(1), unused(2)]
        )
    );
    assert_eq!(
        coverage("{-1} a|b", "en"),
        (vec![(One, Fully), (Other, Fully)], vec![empty(0)])
    );
}

#[test]
fn a_range_that_ends_at_a_turn_of_a_long_modulus_has_its_last_count_seen() {
    assert_eq!(
        coverage("{0} a|{1} b|[2,1000000] x|[1000001,*] y", "pt-BR"),
        (
            vec![(One, Fully), (Many, Partly), (Other, Fully)],
            vec![partly(Many, 2_000_000, 3)]
        )
    );
    assert_eq!(
        coverage("{0} a|{1} b|[2,999999] x|[1000000,*] y", "pt-BR"),
        (
            vec![(One, Fully), (Many, Fully), (Other, Partly)],
            vec![partly(Other, 1_000_001, 3)]
        )
    );
    assert_eq!(
        coverage("{0} a|{1} b|[2,1000000000] x|[1000000001,*] y", "pt-BR"),
        (
            vec![(One, Fully), (Many, Partly), (Other, Fully)],
            vec![partly(Many, 1_001_000_000, 3)]
        )
    );
}

#[test]
fn a_wide_range_is_judged_as_a_narrow_one_is() {
    assert_eq!(
        coverage("{1} a|[2,4] b|[5,1000000000] c|[1000000001,*] d", "pl"),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 22, 2)]
        )
    );
    assert_eq!(
        coverage(
            "{1} a|[2,4] b|[5,18446744073709551614] c|{18446744073709551615} d",
            "pl"
        ),
        (
            vec![(One, Fully), (Few, Partly), (Many, Fully)],
            vec![partly(Few, 22, 2)]
        )
    );
}

#[test]
fn more_segments_than_are_covered_are_not_checked() {
    let most = vec!["a"; Choice::MOST_COVERED].join("|");
    let unused = (3..Choice::MOST_COVERED).map(unused).collect();
    assert_eq!(
        coverage(&most, "ru"),
        (vec![(One, Fully), (Few, Fully), (Many, Fully)], unused)
    );
    let more = format!("{most}|a");
    let refused = ChoiceFinding::TooManySegments { segments: 17 };
    assert_eq!(coverage(&more, "ru"), (vec![], vec![refused]));
    assert_eq!(Choice::MOST_COVERED, 16);
}

#[test]
fn every_finding_and_extent_has_its_name() {
    let findings = [
        ChoiceFinding::TooManySegments { segments: 17 },
        ChoiceFinding::TooManyCounts { counts: 1_000_001 },
        empty(0),
        partly(Few, 22, 2),
        not_covered(Many, 0, 0),
        missing(2, 0),
        unused(1),
    ];
    assert_eq!(
        findings.map(ChoiceFinding::name),
        [
            "too_many_segments",
            "too_many_counts",
            "empty_condition",
            "partly_covered",
            "not_covered",
            "missing_form",
            "unused_segment",
        ]
    );
    assert_eq!(
        [Fully, Partly, NotAtAll].map(Extent::name),
        ["fully", "partly", "not_at_all"]
    );
}

#[test]
fn a_pattern_is_read_from_what_both_rules_ask_of_a_count() {
    assert_eq!(
        pattern("ja"),
        Pattern {
            from: 0,
            period: 1,
            short: 1,
            turns: vec![],
        }
    );
    assert_eq!(
        pattern("en"),
        Pattern {
            from: 2,
            period: 1,
            short: 1,
            turns: vec![],
        }
    );
    assert_eq!(
        pattern("cy"),
        Pattern {
            from: 12,
            period: 1,
            short: 1,
            turns: vec![],
        }
    );
    assert_eq!(
        pattern("ga"),
        Pattern {
            from: 11,
            period: 1,
            short: 1,
            turns: vec![],
        }
    );
    assert_eq!(
        pattern("pl"),
        Pattern {
            from: 2,
            period: 100,
            short: 100,
            turns: vec![],
        }
    );
    assert_eq!(
        pattern("fr"),
        Pattern {
            from: 2,
            period: 1_000_000,
            short: 1,
            turns: vec![(1_000_000, 0), (1_000_000, 1)],
        }
    );
    assert_eq!(
        pattern("kw"),
        Pattern {
            from: 2,
            period: 1_000_000,
            short: 1000,
            turns: vec![
                (100_000, 1000),
                (100_000, 20_001),
                (100_000, 40_000),
                (100_000, 40_001),
                (100_000, 60_000),
                (100_000, 60_001),
                (100_000, 80_000),
                (100_000, 80_001),
                (1_000_000, 100_000),
                (1_000_000, 100_001)
            ],
        }
    );
}

#[test]
fn the_counts_shown_are_those_below_the_pattern_and_the_first_after_each_turn() {
    let pattern = Pattern {
        from: 2,
        period: 20,
        short: 3,
        turns: vec![(10, 0), (10, 5)],
    };
    assert_eq!(
        shown(&pattern, &[]),
        [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 15, 16, 17, 20, 21, 22]
    );
    assert_eq!(
        shown(&pattern, &[11]),
        [
            0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 15, 16, 17, 20, 21, 22, 25, 26, 27, 30, 31
        ]
    );
    assert_eq!(
        shown(&pattern, &[7, 30, 30, 1]),
        [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 16, 17, 20, 21, 22, 25, 26, 27, 30, 31,
            32, 35, 36, 37, 40, 41, 42, 45, 46, 47, 50
        ]
    );
    assert_eq!(
        shown(&pattern, &[25]),
        [
            0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 15, 16, 17, 20, 21, 22, 25, 26, 27, 30, 31, 32, 35,
            36, 37, 40, 41, 42, 45
        ]
    );
    assert_eq!(
        shown(&pattern, &[2]),
        [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 15, 16, 17, 20, 21, 22]
    );
    assert_eq!(pattern.past(&[], 16), Some(17));
    assert_eq!(pattern.past(&[], 17), None);
    assert_eq!(pattern.past(&[], 18), None);
    assert_eq!(pattern.past(&[11], 0), Some(23));
    let top = u64::MAX;
    assert_eq!(
        shown(&pattern, &[top - 3])[17..],
        [top - 3, top - 2, top - 1, top]
    );
}

#[test]
fn a_pattern_that_holds_from_the_first_count_shows_none_before_it() {
    let japanese = pattern("ja");
    assert_eq!(shown(&japanese, &[]), [0]);
    assert_eq!(shown(&japanese, &[0, 5]), [0, 5]);
    assert_eq!(japanese.past(&[0, 5], 1), Some(2));
    assert_eq!(japanese.past(&[0, 5], 2), None);
}

#[test]
fn a_message_that_asks_for_more_counts_than_are_tried_is_not_checked() {
    // Ranges of two million counts, two million apart.
    let ranges = |ranges: usize| {
        let firsts = (1..u64::MAX).step_by(4_000_000).take(ranges);
        let range = |first: u64| format!("[{first},{}] a", first.saturating_add(1_999_999));
        firsts.map(range).collect::<Vec<_>>().join("|")
    };
    let refused = ChoiceFinding::TooManyCounts { counts: 1_040_581 };
    assert_eq!(coverage(&ranges(10), "kw"), (vec![], vec![refused]));
    let refused = ChoiceFinding::TooManyCounts { counts: 1_664_929 };
    assert_eq!(coverage(&ranges(16), "kw"), (vec![], vec![refused]));
    // Breton asks for the most after Cornish, 3265 of this message.
    let (categories, findings) = coverage(&ranges(16), "br");
    assert_eq!(
        categories,
        [
            (One, Fully),
            (Two, NotAtAll),
            (Few, NotAtAll),
            (Many, Fully),
            (Other, NotAtAll),
        ]
    );
    assert_eq!(
        findings,
        [
            not_covered(Two, 2, 0),
            not_covered(Few, 3, 0),
            not_covered(Other, 0, 0),
        ]
    );
    assert_eq!(Choice::MOST_COUNTS, 1_000_000);
}

#[test]
fn a_wide_range_shows_no_more_counts_than_a_narrow_one() {
    let polish = pattern("pl");
    let narrow = shown(&polish, &[1, 2, 2, 5, 5, 7, 7]);
    let wide = shown(&polish, &[1, 2, 2, 5, 5, 1_000_000_001, 1_000_000_001]);
    assert_eq!((narrow.len(), wide.len()), (107, 205));
    assert!(wide.is_sorted() && narrow.is_sorted());
    assert_eq!(shown(&pattern("pt-BR"), &[2, 1_000_000_001]).len(), 8);
}

#[test]
fn the_pattern_of_every_locale_is_short() {
    let tags = crate::locales::every("cardinal").flat_map(|(tags, _)| tags.split(' '));
    for locale in locales().chain(tags) {
        let pattern = pattern(locale);
        assert!(pattern.from <= 100, "{locale}");
        assert!(pattern.short <= Pattern::MOST_WALKED, "{locale}");
        assert_eq!(1_000_000 % pattern.period, 0, "{locale}");
        assert!(pattern.turns.len() <= 10, "{locale}");
        assert!(shown(&pattern, &[]).len() <= 52_030, "{locale}");
    }
    assert_eq!(shown(&pattern("kw"), &[]).len(), 52_030);
}

#[test]
fn each_count_shown_is_the_first_of_the_counts_like_it() {
    let bounds = [3, 150, 1000];
    let locales = [
        "en", "pl", "ru", "ar", "lv", "cy", "mt", "sl", "lt", "ga", "he", "mk", "ro", "cs",
    ];
    for locale in locales {
        let told = Told::of(locale);
        let shown = shown(&Pattern::of(&told.forms, told.rules), &bounds);
        let mut firsts = BTreeMap::new();
        for count in 0..=1500_u64 {
            let stretch = bounds.iter().filter(|bound| **bound <= count).count();
            let kind = told.kind(count);
            let like = (stretch, kind.form, kind.category);
            firsts.entry(like).or_insert(count);
        }
        for (like, count) in firsts {
            assert!(shown.contains(&count), "{locale} {like:?} {count}");
        }
    }
}
