use super::*;
use crate::testing::{edges, runs, within};

/// Every test Unicode publishes of the rules, a line each: the code points
/// of a text in hexadecimal, and a `/` where a cluster ends between two.
const TESTS: &str = include_str!("../../data/grapheme-break-test.txt");

/// A text of the code points `written` names, in hexadecimal.
fn text(written: &str) -> String {
    written
        .split(' ')
        .map(|point| char::from_u32(u32::from_str_radix(point, 16).unwrap()).unwrap())
        .collect()
}

/// The clusters a line of the tests writes.
fn written(line: &str) -> Vec<String> {
    line.split(" / ").map(text).collect()
}

/// Where each of `clusters` ends in the text they make.
fn ends_of(clusters: &[String]) -> Vec<usize> {
    clusters
        .iter()
        .scan(0_usize, |at, cluster| {
            *at = at.saturating_add(cluster.len());
            Some(*at)
        })
        .collect()
}

/// The clusters of the text a line writes, written as the line is.
fn read(line: &str) -> String {
    let whole = written(line).concat();
    let read: Vec<String> = clusters(&whole)
        .map(|cluster| {
            let points: Vec<String> = cluster
                .chars()
                .map(|character| format!("{:x}", u32::from(character)))
                .collect();
            points.join(" ")
        })
        .collect();
    read.join(" / ")
}

#[test]
fn every_test_unicode_publishes_of_the_rules_is_answered_as_it_is_written() {
    let lines: Vec<&str> = TESTS.lines().skip(1).collect();
    assert_eq!(lines.len(), 766);
    for line in lines {
        let expected = written(line);
        let whole = expected.concat();
        assert_eq!(read(line), line);
        assert_eq!(
            ends(&whole).collect::<Vec<_>>(),
            ends_of(&expected),
            "{line}"
        );
        assert_eq!(clusters(&whole).collect::<Vec<_>>(), expected, "{line}");
        assert_eq!(count(&whole), expected.len(), "{line}");
    }
}

#[test]
fn the_tests_hold_every_kind_of_character_before_and_after_every_other() {
    let mut pairs = std::collections::BTreeSet::new();
    for line in TESTS.lines().skip(1) {
        let whole: Vec<char> = written(line).concat().chars().collect();
        for pair in whole.windows(2) {
            pairs.insert((
                format!("{:?}", Break::of(pair[0])),
                format!("{:?}", Break::of(pair[1])),
            ));
        }
    }
    // Eighteen kinds, each before each.
    assert_eq!(pairs.len(), 324);
}

#[test]
fn an_empty_text_holds_no_cluster() {
    assert_eq!(ends("").next(), None);
    assert_eq!(clusters("").next(), None);
    assert_eq!(count(""), 0);
    assert_eq!(end_of("", 0), Some(0));
    assert_eq!(end_of("", 1), None);
}

#[test]
fn the_ends_are_counted_in_bytes_and_go_on_answering_nothing_after_the_last() {
    // One, two, three and four bytes a character.
    let mut read = ends("a\u{e9}\u{20ac}\u{1f600}");
    assert_eq!(read.next(), Some(1));
    assert_eq!(read.next(), Some(3));
    assert_eq!(read.next(), Some(6));
    assert_eq!(read.next(), Some(10));
    assert_eq!(read.next(), None);
    assert_eq!(read.next(), None);
    let mut read = clusters("a\u{e9}");
    assert_eq!(read.next(), Some("a"));
    assert_eq!(read.next(), Some("\u{e9}"));
    assert_eq!(read.next(), None);
    assert_eq!(read.next(), None);
}

#[test]
fn the_end_of_a_number_of_clusters_is_where_a_text_held_to_it_is_cut() {
    let whole = "e\u{301}\u{1f1f3}\u{1f1f1}!";
    assert_eq!(end_of(whole, 0), Some(0));
    assert_eq!(end_of(whole, 1), Some(3));
    assert_eq!(end_of(whole, 2), Some(11));
    assert_eq!(end_of(whole, 3), Some(12));
    assert_eq!(end_of(whole, 4), None);
    assert_eq!(end_of(whole, usize::MAX), None);
    // A text of as many clusters as the limit ends where the answer is,
    // and a longer one goes on after it.
    assert_eq!(end_of(whole, 3), Some(whole.len()));
    assert!(end_of(whole, 2).is_some_and(|end| end < whole.len()));
    assert_eq!(whole.get(..11), Some("e\u{301}\u{1f1f3}\u{1f1f1}"));
}

#[test]
fn a_line_ends_in_one_cluster_and_a_control_is_one_alone() {
    for (line, expected) in [
        ("d a", "d a"),
        ("a d", "a / d"),
        ("d d a a", "d / d a / a"),
        ("61 d a 62", "61 / d a / 62"),
        ("61 0 301", "61 / 0 / 301"),
        ("61 d 301", "61 / d / 301"),
        ("61 a 301", "61 / a / 301"),
        ("600 0", "600 / 0"),
        ("600 d a", "600 / d a"),
        ("ad 200d", "ad / 200d"),
        ("2028 2029", "2028 / 2029"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn the_jamo_of_a_syllable_of_hangul_are_one_cluster_in_their_order_alone() {
    for (line, expected) in [
        ("1100 1100 1161 11a8 11a8", "1100 1100 1161 11a8 11a8"),
        ("1100 ac00 11a8", "1100 ac00 11a8"),
        ("1100 ac01 11a8", "1100 ac01 11a8"),
        ("ac00 1161 11a8", "ac00 1161 11a8"),
        ("1161 1161 11a8", "1161 1161 11a8"),
        ("ac01 1161", "ac01 / 1161"),
        ("11a8 1161", "11a8 / 1161"),
        ("11a8 1100", "11a8 / 1100"),
        ("1161 1100", "1161 / 1100"),
        ("ac00 1100", "ac00 / 1100"),
        ("ac00 ac00", "ac00 / ac00"),
        ("ac01 ac00", "ac01 / ac00"),
        ("1161 ac00", "1161 / ac00"),
        ("1161 ac01", "1161 / ac01"),
        ("11a8 ac01", "11a8 / ac01"),
        ("1100 11a8", "1100 / 11a8"),
        ("61 1161", "61 / 1161"),
        ("61 11a8", "61 / 11a8"),
        ("1100 61", "1100 / 61"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn a_mark_extends_what_is_before_it_and_a_prepended_character_what_is_after() {
    for (line, expected) in [
        ("61 301 302 62", "61 301 302 / 62"),
        ("61 200d 62", "61 200d / 62"),
        ("61 200c 62", "61 200c / 62"),
        ("61 94d 62", "61 94d / 62"),
        ("61 903 62", "61 903 / 62"),
        ("301 61", "301 / 61"),
        ("600 61 62", "600 61 / 62"),
        ("600 600 915", "600 600 915"),
        ("600 1f1e6 1f1e7", "600 1f1e6 1f1e7"),
        ("600 a9", "600 a9"),
        ("600 1100", "600 1100"),
        ("61 600", "61 / 600"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn consonants_are_one_cluster_where_a_linker_stands_between_them() {
    for (line, expected) in [
        ("915 94d 937", "915 94d 937"),
        ("915 94d 937 94d 924", "915 94d 937 94d 924"),
        ("915 94d 94d 937", "915 94d 94d 937"),
        ("915 93c 94d 937", "915 93c 94d 937"),
        ("915 94d 93c 937", "915 94d 93c 937"),
        ("915 94d 200d 937", "915 94d 200d 937"),
        ("915 200d 94d 937", "915 200d 94d 937"),
        // Without a linker, and with what ends a conjunct after one.
        ("915 937", "915 / 937"),
        ("915 93c 937", "915 93c / 937"),
        ("915 200d 937", "915 200d / 937"),
        ("915 94d 200c 937", "915 94d 200c / 937"),
        ("915 200c 94d 937", "915 200c 94d / 937"),
        ("915 94d 903 937", "915 94d 903 / 937"),
        ("915 94d 61", "915 94d / 61"),
        // A linker that follows no consonant links nothing.
        ("61 94d 937", "61 94d / 937"),
        ("94d 937", "94d / 937"),
        ("301 94d 937", "301 94d / 937"),
        // Each consonant begins the count again.
        ("915 94d 937 924", "915 94d 937 / 924"),
        ("915 94d 937 93c 924", "915 94d 937 93c / 924"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn emoji_are_one_cluster_where_a_joiner_stands_right_before_the_next() {
    for (line, expected) in [
        ("1f469 200d 1f4bb", "1f469 200d 1f4bb"),
        ("1f469 1f3fd 200d 1f4bb", "1f469 1f3fd 200d 1f4bb"),
        ("1f469 fe0f 301 200d 1f4bb", "1f469 fe0f 301 200d 1f4bb"),
        ("1f469 94d 200d 1f4bb", "1f469 94d 200d 1f4bb"),
        ("1f469 200c 200d 1f4bb", "1f469 200c 200d 1f4bb"),
        ("1f469 200d 1f469 200d 1f467", "1f469 200d 1f469 200d 1f467"),
        ("a9 200d ae", "a9 200d ae"),
        // Without a joiner, with one that follows no emoji, and with
        // anything between the joiner and the emoji after it.
        ("1f469 1f4bb", "1f469 / 1f4bb"),
        ("1f469 fe0f 1f4bb", "1f469 fe0f / 1f4bb"),
        ("61 200d 1f4bb", "61 200d / 1f4bb"),
        ("200d 1f4bb", "200d / 1f4bb"),
        ("301 200d 1f4bb", "301 200d / 1f4bb"),
        ("1f469 200d 200d 1f4bb", "1f469 200d 200d / 1f4bb"),
        ("1f469 200d fe0f 1f4bb", "1f469 200d fe0f / 1f4bb"),
        ("1f469 903 200d 1f4bb", "1f469 903 200d / 1f4bb"),
        ("1f469 200d 61", "1f469 200d / 61"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn regional_indicators_pair_into_flags_from_the_first_of_a_run() {
    for (line, expected) in [
        ("1f1e6", "1f1e6"),
        ("1f1e6 1f1e7", "1f1e6 1f1e7"),
        ("1f1e6 1f1e7 1f1e8", "1f1e6 1f1e7 / 1f1e8"),
        ("1f1e6 1f1e7 1f1e8 1f1e9", "1f1e6 1f1e7 / 1f1e8 1f1e9"),
        (
            "1f1e6 1f1e7 1f1e8 1f1e9 1f1ea",
            "1f1e6 1f1e7 / 1f1e8 1f1e9 / 1f1ea",
        ),
        ("61 1f1e6 1f1e7 1f1e8", "61 / 1f1e6 1f1e7 / 1f1e8"),
        // What extends an indicator ends its run.
        ("1f1e6 301 1f1e7 1f1e8", "1f1e6 301 / 1f1e7 1f1e8"),
        ("1f1e6 200d 1f1e7", "1f1e6 200d / 1f1e7"),
        ("1f1e6 1f1e7 200d 1f1e8", "1f1e6 1f1e7 200d / 1f1e8"),
        ("1f1e6 61", "1f1e6 / 61"),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn a_character_is_of_the_line_that_holds_it_and_of_none_where_no_line_does() {
    for (point, expected) in [
        (0x0d, Break::Cr),
        (0x0a, Break::Lf),
        (0x00, Break::Control),
        (0xad, Break::Control),
        (0x2028, Break::Control),
        (0x301, Break::Extend),
        (0x1f3fd, Break::Extend),
        (0x94d, Break::Linker),
        (0x200c, Break::ExtendAlone),
        (0x200d, Break::Zwj),
        (0x1f1e6, Break::Flag),
        (0x1f1ff, Break::Flag),
        (0x600, Break::Prepend),
        (0x903, Break::SpacingMark),
        (0x1100, Break::L),
        (0x1160, Break::V),
        (0x11a8, Break::T),
        (0x915, Break::Consonant),
        (0xa9, Break::Pictograph),
        (0x1f600, Break::Pictograph),
        (0x20, Break::Other),
        (0x61, Break::Other),
        (0x4e08, Break::Other),
        (0x1f1e5, Break::Pictograph),
        (0x0010_ffff, Break::Other),
    ] {
        let character = char::from_u32(point).unwrap();
        assert_eq!(Break::of(character), expected, "{character:?}");
    }
}

#[test]
fn a_syllable_of_hangul_is_without_a_trailing_consonant_at_each_twenty_eighth() {
    for (point, expected) in [
        (0xabff, Break::Other),
        (0xac00, Break::Lv),
        (0xac01, Break::Lvt),
        (0xac1b, Break::Lvt),
        (0xac1c, Break::Lv),
        (0xac1d, Break::Lvt),
        (0xd788, Break::Lv),
        (0xd789, Break::Lvt),
        (0xd7a3, Break::Lvt),
        (0xd7a4, Break::Other),
    ] {
        let character = char::from_u32(point).unwrap();
        assert_eq!(Break::of(character), expected, "{character:?}");
    }
}

#[test]
fn every_line_of_the_file_is_read_and_every_run_ends_where_it_is_written() {
    let named: Vec<&str> = WRITTEN
        .lines()
        .skip(1)
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(named, LINES.map(|(name, _)| name));
    let mut all = Vec::new();
    for (name, expected) in LINES {
        let written = runs(WRITTEN, &format!("{name} "));
        assert!(written.iter().all(|(first, last)| first <= last), "{name}");
        for character in edges(&written) {
            let found = Break::of(character);
            let held = found == expected || (expected == Break::Lvt && found == Break::Lv);
            assert_eq!(held, within(&written, character), "{name} {character:?}");
        }
        all.extend(written);
    }
    assert_eq!(all.len(), 834);
    // No character is on two lines, and one on none is of no kind.
    all.sort_unstable();
    assert!(all.windows(2).all(|pair| pair[0].1 < pair[1].0));
    for character in edges(&all) {
        assert_eq!(
            Break::of(character) == Break::Other,
            !within(&all, character),
            "{character:?}"
        );
    }
}
