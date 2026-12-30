use core::time::Duration;

use super::{Part, parts, write};

/// Each part of `text` as its number, its letter and whether it is timed.
fn read(text: &str) -> Option<Vec<(String, char, bool)>> {
    parts(text).map(|parts| {
        parts
            .iter()
            .map(|part: &Part<'_>| {
                let number = match part.fraction() {
                    Some(fraction) => format!("{}.{fraction}", part.whole()),
                    None => part.whole().to_owned(),
                };
                (number, part.letter(), part.timed())
            })
            .collect()
    })
}

fn part(number: &str, letter: char, timed: bool) -> (String, char, bool) {
    (number.to_owned(), letter, timed)
}

#[test]
fn each_part_is_its_number_its_letter_and_its_side_of_the_t() {
    assert_eq!(
        read("P1Y2M3W4DT5H6M7S"),
        Some(vec![
            part("1", 'Y', false),
            part("2", 'M', false),
            part("3", 'W', false),
            part("4", 'D', false),
            part("5", 'H', true),
            part("6", 'M', true),
            part("7", 'S', true),
        ])
    );
    assert_eq!(read("pt1h"), Some(vec![part("1", 'H', true)]));
    assert_eq!(read("P007D"), Some(vec![part("007", 'D', false)]));
    assert_eq!(read("PT1.5H"), Some(vec![part("1.5", 'H', true)]));
    assert_eq!(read("P2,25D"), Some(vec![part("2.25", 'D', false)]));
    // Which letters, how often and in which order is the reader's.
    assert_eq!(
        read("P1D1D1XT1Q"),
        Some(vec![
            part("1", 'D', false),
            part("1", 'D', false),
            part("1", 'X', false),
            part("1", 'Q', true),
        ])
    );
}

#[test]
fn what_is_not_written_as_a_duration_has_no_parts() {
    for text in [
        "", "P", "PT", "p", "pt", "T1H", "1D", "P1", "PT1", "P1DT", "PD", "PT.5S", "PT1.S",
        "PT1.5.5S", "P1..5D", "P-1D", "+P1D", "-P1D", " P1D", "P1D ", "P 1D", "P1 D", "P1éD",
        "P1DTT1H", "P１D",
    ] {
        assert_eq!(read(text), None, "{text:?}");
    }
}

#[test]
fn a_length_is_written_in_hours_minutes_and_seconds() {
    for (duration, written) in [
        (Duration::ZERO, "PT0S"),
        (Duration::from_secs(45), "PT45S"),
        (Duration::from_secs(60), "PT1M"),
        (Duration::from_secs(3_600), "PT1H"),
        (Duration::from_secs(3_723), "PT1H2M3S"),
        (Duration::from_secs(5_400), "PT1H30M"),
        (Duration::from_secs(129_600), "PT36H"),
        (Duration::from_secs(3_601), "PT1H1S"),
        (Duration::from_millis(250), "PT0.25S"),
        (Duration::from_nanos(1), "PT0.000000001S"),
        (Duration::new(61, 500_000_000), "PT1M1.5S"),
        (Duration::new(3_600, 1), "PT1H0.000000001S"),
    ] {
        assert_eq!(write(duration), written, "{duration:?}");
        let parts = parts(&write(duration)).unwrap();
        assert!(parts.iter().all(Part::timed));
    }
}
