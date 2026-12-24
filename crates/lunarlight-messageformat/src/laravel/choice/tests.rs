use super::*;
use crate::laravel::plural_forms;

const fn counts(first: u64, last: u64) -> Condition {
    Condition::Counts { first, last }
}

fn segment(span: Span, text: Span, condition: Condition) -> Segment {
    Segment {
        span,
        text,
        condition,
    }
}

/// The condition each part is read with, and where its text begins.
fn read_as(parts: &[(&str, Condition, usize)]) {
    for (part, condition, text) in parts {
        let choice = Choice::parse(part);
        let expected = segment(0..part.len(), *text..part.len(), *condition);
        assert_eq!(choice.segments(), [expected], "{part:?}");
    }
}

#[test]
fn a_message_is_its_segments_between_bars_each_with_its_condition_and_its_text() {
    let choice = Choice::parse("{0} Brak|[1,19] Kilka dni| [20,*]Dużo|Zwykły||{1.5} x");
    assert_eq!(
        choice.segments(),
        [
            segment(0..8, 3..8, counts(0, 0)),
            segment(9..25, 15..25, counts(1, 19)),
            segment(26..38, 33..38, counts(20, u64::MAX)),
            segment(39..46, 39..46, Condition::Bare),
            segment(47..47, 47..47, Condition::Bare),
            segment(48..55, 53..55, Condition::NoCount),
        ]
    );
    assert_eq!(
        Choice::parse("").segments(),
        [segment(0..0, 0..0, Condition::Bare)]
    );
    assert_eq!(
        Choice::parse("|").segments(),
        [
            segment(0..0, 0..0, Condition::Bare),
            segment(1..1, 1..1, Condition::Bare),
        ]
    );
}

#[test]
fn a_condition_is_a_count_or_a_range_of_them_in_either_bracket() {
    read_as(&[
        ("{1} a", counts(1, 1), 3),
        ("{0}a", counts(0, 0), 3),
        ("[2,4] b", counts(2, 4), 5),
        ("[5,*] c", counts(5, u64::MAX), 5),
        ("[*,5] d", counts(0, 5), 5),
        ("[*,*] e", counts(0, u64::MAX), 5),
        ("{ 1 } f", counts(1, 1), 5),
        ("\t[\n2,4\r]g", counts(2, 4), 8),
        (" \u{b}\u{c}{1}h", counts(1, 1), 6),
        ("{1]i", counts(1, 1), 3),
        ("[1}j", counts(1, 1), 3),
        ("{01} k", counts(1, 1), 4),
        ("{1.0} l", counts(1, 1), 5),
        ("{1.} m", counts(1, 1), 4),
        ("{.0} n", counts(0, 0), 4),
        ("{-0} o", counts(0, 0), 4),
        ("{-0.0} p", counts(0, 0), 6),
        ("[0.5,2.5] q", counts(1, 2), 9),
        ("[1.0,2.0] r", counts(1, 2), 9),
        ("[-0.5,3] s", counts(0, 3), 8),
        ("[-3,1] t", counts(0, 1), 6),
        ("[3,3] u", counts(3, 3), 5),
        ("[1,18446744073709551615] v", counts(1, u64::MAX), 24),
        ("[5,18446744073709551616] w", counts(5, u64::MAX), 24),
        ("[-99999999999999999999,5] x", counts(0, 5), 25),
        ("[0,0] y", counts(0, 0), 5),
        ("{18446744073709551615} z", counts(u64::MAX, u64::MAX), 22),
    ]);
}

#[test]
fn a_condition_whose_numbers_no_count_is_between_holds_none() {
    read_as(&[
        ("{1.5} a", Condition::NoCount, 5),
        ("{.5} a", Condition::NoCount, 4),
        ("{0.5} a", Condition::NoCount, 5),
        ("{-1} a", Condition::NoCount, 4),
        ("{-0.5} a", Condition::NoCount, 6),
        ("[5,2] a", Condition::NoCount, 5),
        ("[*,-1] a", Condition::NoCount, 6),
        ("[-5,-2] a", Condition::NoCount, 7),
        ("[0,-1] a", Condition::NoCount, 6),
        ("{18446744073709551616} a", Condition::NoCount, 22),
        ("[18446744073709551616,*] a", Condition::NoCount, 24),
        ("[18446744073709551615.5,*] a", Condition::NoCount, 26),
        ("[2.5,2.9] a", Condition::NoCount, 9),
    ]);
}

#[test]
fn a_condition_php_reads_no_number_in_is_unread() {
    read_as(&[
        ("{} a", Condition::Unread, 2),
        ("{*} a", Condition::Unread, 3),
        ("{?} a", Condition::Unread, 3),
        ("{-} a", Condition::Unread, 3),
        ("{.} a", Condition::Unread, 3),
        ("{-.} a", Condition::Unread, 4),
        ("{--1} a", Condition::Unread, 5),
        ("{1-2} a", Condition::Unread, 5),
        ("{1?} a", Condition::Unread, 4),
        ("{1.2.3} a", Condition::Unread, 7),
        ("{1,2,3} a", Condition::Unread, 7),
        ("[?,*] a", Condition::Unread, 5),
        ("[*,?] a", Condition::Unread, 5),
        ("[?,5] a", Condition::Unread, 5),
        ("[5,?] a", Condition::Unread, 5),
        ("{,5} a", Condition::Unread, 4),
        ("{1,} a", Condition::Unread, 4),
        ("{,} a", Condition::Unread, 3),
        ("[1-3] a", Condition::Unread, 5),
    ]);
}

#[test]
fn what_laravels_pattern_does_not_take_for_a_condition_is_text() {
    read_as(&[
        ("a", Condition::Bare, 0),
        ("", Condition::Bare, 0),
        ("{1 a", Condition::Bare, 0),
        ("{a} b", Condition::Bare, 0),
        ("[2, 4] c", Condition::Bare, 0),
        ("{1", Condition::Bare, 0),
        ("(1) d", Condition::Bare, 0),
        ("\u{a0}{1} e", Condition::Bare, 0),
        ("\u{8}{1} f", Condition::Bare, 0),
        ("\u{e}{1} g", Condition::Bare, 0),
        ("{1 2} h", Condition::Bare, 0),
        ("x{1} i", Condition::Bare, 0),
        ("{1\u{a0}} j", Condition::Bare, 0),
        ("{١} k", Condition::Bare, 0),
    ]);
}

#[test]
fn a_condition_holds_the_counts_from_its_first_to_its_last() {
    let few = counts(2, 4);
    assert_eq!(
        [1, 2, 3, 4, 5].map(|count| few.holds(count)),
        [false, true, true, true, false]
    );
    let all = counts(0, u64::MAX);
    assert!(all.holds(0) && all.holds(u64::MAX));
    for none in [Condition::Bare, Condition::NoCount, Condition::Unread] {
        assert!(!none.holds(0) && !none.holds(1));
    }
    let names = [Condition::Bare, few, Condition::NoCount, Condition::Unread].map(Condition::name);
    assert_eq!(names, ["bare", "counts", "no_count", "unread"]);
}

#[test]
fn a_count_takes_the_first_segment_that_holds_it_or_the_one_at_the_index_of_its_form() {
    let cases: [(&str, &str, &[u64], &[usize]); 12] = [
        ("One|Many", "en", &[0, 1, 2, 21], &[1, 0, 1, 1]),
        (
            "{0} None|[1,19] Some|[20,*] Many",
            "en",
            &[0, 1, 19, 20, 1_000_000_000],
            &[0, 1, 1, 2, 2],
        ),
        ("{0} None|One|Many", "en", &[0, 1, 2], &[0, 0, 1]),
        ("[2,*] a|{2} b|c", "en", &[1, 2, 3], &[0, 0, 0]),
        ("a|b", "ru", &[1, 2, 5, 21], &[0, 1, 0, 0]),
        (
            "a|b|c",
            "ru",
            &[1, 2, 5, 21, 22, 25, 111],
            &[0, 1, 2, 0, 1, 2, 2],
        ),
        ("a|b|c|d", "ru", &[5], &[2]),
        ("a", "ru", &[1, 5], &[0, 0]),
        ("{1.5} a|{} b|c", "ru", &[1, 2, 5], &[0, 1, 2]),
        ("a|b|c", "ja", &[0, 1, 5], &[0, 0, 0]),
        ("a|b", "pt_BR", &[0, 1, 2], &[1, 0, 1]),
        ("a|b", "pt-BR", &[0, 1, 2], &[0, 0, 0]),
    ];
    for (text, locale, counts, segments) in cases {
        let choice = Choice::parse(text);
        let forms = plural_forms(locale);
        let taken: Vec<_> = counts
            .iter()
            .map(|count| choice.segment(*count, &forms))
            .collect();
        assert_eq!(taken, segments, "{text} in {locale}");
    }
}

#[test]
fn a_count_whose_form_has_no_segment_has_no_place_and_takes_the_first() {
    let russian = plural_forms("ru");
    let two = Choice::parse("a|b");
    assert_eq!(
        [1, 2, 5].map(|count| two.place(count, &russian)),
        [Some(0), Some(1), None]
    );
    assert_eq!(two.segment(5, &russian), 0);
    let held = Choice::parse("a|[5,*] b");
    assert_eq!(held.place(5, &russian), Some(1));
}
