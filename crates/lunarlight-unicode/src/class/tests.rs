use super::*;
use crate::UNICODE;
use crate::testing::{edges, runs, within};

/// A file, the name of its line, how many runs it holds and the question
/// that reads it.
type Table = (&'static str, &'static str, usize, fn(char) -> bool);

/// A question, and the character before a run, its first, its last and the
/// one after: of the file's first run and of its last.
type Ends = (fn(char) -> bool, [u32; 4], [u32; 4]);

/// Each file as its test reads it.
const TABLES: [Table; 4] = [
    (ALPHABETIC, "Alphabetic ", 761, is_alphabetic),
    (LOWERCASE, "Lowercase ", 677, is_lowercase),
    (NUMERIC, "N ", 146, is_numeric),
    (WHITE_SPACE, "White_Space ", 10, is_white_space),
];

fn each(points: &[u32]) -> impl Iterator<Item = char> {
    points.iter().map(|point| char::from_u32(*point).unwrap())
}

#[test]
fn a_letter_of_any_script_is_alphabetic_and_a_digit_or_a_mark_alone_is_not() {
    for letter in each(&[
        0x61, 0x5a, 0xe9, 0xaa, 0x345, 0x93e, 0x2160, 0x24d0, 0x4e08, 0x1d400,
    ]) {
        assert!(is_alphabetic(letter), "{letter:?}");
    }
    for other in each(&[
        0,
        0x20,
        0x39,
        0x5f,
        0x301,
        0x661,
        0x200d,
        0x2026,
        0x20ac,
        0x0010_ffff,
    ]) {
        assert!(!is_alphabetic(other), "{other:?}");
    }
}

#[test]
fn a_small_letter_is_lowercase_and_a_capital_or_a_letter_without_case_is_not() {
    for small in each(&[0x61, 0xaa, 0xdf, 0x345, 0x2170, 0x24d0, 0x1d41a]) {
        assert!(is_lowercase(small), "{small:?}");
    }
    for other in each(&[0, 0x31, 0x41, 0x5f, 0x1c5, 0x2160, 0x4e08, 0x0010_ffff]) {
        assert!(!is_lowercase(other), "{other:?}");
    }
}

#[test]
fn a_digit_a_letter_number_and_a_fraction_are_numbers_and_a_numeral_written_as_a_letter_is_not() {
    for number in each(&[0x30, 0x39, 0xb2, 0xbd, 0x661, 0x2160, 0x3007, 0x1d7ce]) {
        assert!(is_numeric(number), "{number:?}");
    }
    for other in each(&[0, 0x2e, 0x61, 0x301, 0x2028, 0x4e00, 0x0010_ffff]) {
        assert!(!is_numeric(other), "{other:?}");
    }
}

#[test]
fn white_space_is_the_twenty_five_characters_unicode_names() {
    let spaces: Vec<char> = (char::MIN..=char::MAX)
        .filter(|character| is_white_space(*character))
        .collect();
    let named: Vec<char> = each(&[
        0x9, 0xa, 0xb, 0xc, 0xd, 0x20, 0x85, 0xa0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004,
        0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000,
    ])
    .collect();
    assert_eq!(spaces, named);
}

#[test]
fn what_is_a_letter_or_a_number_is_alphanumeric_and_nothing_else_is() {
    // A letter that is no number, a number that is no letter, and one that
    // is both.
    for (character, letter, number) in [
        ('a', true, false),
        ('9', false, true),
        ('\u{661}', false, true),
        ('\u{2160}', true, true),
        ('_', false, false),
        ('\u{301}', false, false),
        (' ', false, false),
    ] {
        assert_eq!(is_alphabetic(character), letter, "{character:?}");
        assert_eq!(is_numeric(character), number, "{character:?}");
        assert_eq!(
            is_alphanumeric(character),
            letter || number,
            "{character:?}"
        );
    }
}

#[test]
fn every_run_of_each_file_is_read_and_ends_where_it_is_written() {
    for (file, line, count, holds) in TABLES {
        let written = runs(file, line);
        let words = file.lines().nth(1).unwrap().split(' ').skip(1);
        assert_eq!(written.len(), words.count(), "{line}");
        assert_eq!(written.len(), count, "{line}");
        // In order and apart, as the search of them needs.
        assert!(
            written.windows(2).all(|pair| pair[0].1 < pair[1].0),
            "{line}"
        );
        assert!(written.iter().all(|(first, last)| first <= last), "{line}");
        for character in edges(&written) {
            assert_eq!(
                holds(character),
                within(&written, character),
                "{line}{character:?}"
            );
        }
    }
}

#[test]
fn each_file_s_first_run_and_its_last_end_where_the_file_says() {
    let ends: [Ends; 4] = [
        (
            is_alphabetic,
            [0x40, 0x41, 0x5a, 0x5b],
            [0x3134f, 0x31350, 0x33479, 0x3347a],
        ),
        (
            is_lowercase,
            [0x60, 0x61, 0x7a, 0x7b],
            [0x1e921, 0x1e922, 0x1e943, 0x1e944],
        ),
        (
            is_numeric,
            [0x2f, 0x30, 0x39, 0x3a],
            [0x1fbef, 0x1fbf0, 0x1fbf9, 0x1fbfa],
        ),
        (
            is_white_space,
            [0x8, 0x9, 0xd, 0xe],
            [0x2fff, 0x3000, 0x3000, 0x3001],
        ),
    ];
    for (holds, first, last) in ends {
        for run in [first, last] {
            let held: Vec<bool> = each(&run).map(holds).collect();
            assert_eq!(held, [false, true, true, false], "{run:x?}");
        }
    }
}

#[test]
fn every_small_letter_is_alphabetic() {
    for (first, last) in runs(LOWERCASE, "Lowercase ") {
        for character in (first..=last).filter_map(char::from_u32) {
            assert!(is_alphabetic(character), "{character:?}");
        }
    }
}

/// The standard library reads the same properties at the Unicode it was
/// built with. Where that is the tables' version, the two agree on every
/// character, which is what lets a component ask either and answer alike.
#[test]
fn where_the_standard_library_is_of_this_unicode_it_answers_every_character_alike() {
    let (major, minor, update) = char::UNICODE_VERSION;
    if format!("{major}.{minor}.{update}") != UNICODE {
        return;
    }
    for character in char::MIN..=char::MAX {
        assert_eq!(
            is_alphabetic(character),
            character.is_alphabetic(),
            "{character:?}"
        );
        assert_eq!(
            is_lowercase(character),
            character.is_lowercase(),
            "{character:?}"
        );
        assert_eq!(
            is_numeric(character),
            character.is_numeric(),
            "{character:?}"
        );
        assert_eq!(
            is_white_space(character),
            character.is_whitespace(),
            "{character:?}"
        );
        assert_eq!(
            is_alphanumeric(character),
            character.is_alphanumeric(),
            "{character:?}"
        );
    }
}
