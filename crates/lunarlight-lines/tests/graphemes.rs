//! Every test Unicode publishes of where a grapheme cluster ends, run
//! through `Measure::Graphemes` and `graphemes_within`: a text this crate
//! measures ends its graphemes where `lunarlight-unicode` ends them, at the
//! Unicode version its tables are of, and not where an engine built with
//! another version would.

use lunarlight_lines::{Measure, graphemes_within};

/// A line each, after the line that names the version: the code points of
/// a text in hexadecimal, and a `/` where a cluster ends between two.
const TESTS: &str = include_str!("../../lunarlight-unicode/data/grapheme-break-test.txt");

/// The clusters a line of the tests writes.
fn written(line: &str) -> Vec<String> {
    line.split(" / ")
        .map(|cluster| {
            cluster
                .split(' ')
                .map(|point| char::from_u32(u32::from_str_radix(point, 16).unwrap()).unwrap())
                .collect()
        })
        .collect()
}

#[test]
fn the_tests_are_of_the_unicode_the_tables_are_of() {
    let first = TESTS.lines().next().unwrap();
    assert_eq!(
        first,
        format!(
            "grapheme-break-test unicode {}",
            lunarlight_unicode::UNICODE
        )
    );
    assert_eq!(TESTS.lines().skip(1).count(), 766);
}

#[test]
fn every_test_unicode_publishes_is_counted_and_cut_as_it_is_written() {
    for line in TESTS.lines().skip(1) {
        let clusters = written(line);
        let whole = clusters.concat();
        let length = clusters.len();
        assert_eq!(Measure::Graphemes.count(&whole), length, "{line}");
        assert!(Measure::Graphemes.fits(&whole, length), "{line}");
        assert!(!Measure::Graphemes.fits(&whole, length - 1), "{line}");
        // Each cluster counted as one: the cut after every number of them
        // is at the end of that many, and nowhere inside one.
        for kept in 0..=length {
            let start = clusters[..kept].concat();
            assert_eq!(graphemes_within(&whole, kept, |_| 1), start, "{line}");
        }
    }
}
