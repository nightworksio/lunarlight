use super::*;
use crate::testing::runs;

#[test]
fn the_mapping_says_what_becomes_of_each_character() {
    let mapping = Mapping::get();
    assert_eq!(mapping.status('a'), Status::Valid);
    assert_eq!(mapping.status('-'), Status::Valid);
    assert_eq!(mapping.status(' '), Status::Valid);
    assert_eq!(mapping.status('A'), Status::Mapped(&['a']));
    assert_eq!(mapping.status('\u{3002}'), Status::Mapped(&['.']));
    assert_eq!(mapping.status('\u{fb00}'), Status::Mapped(&['f', 'f']));
    assert_eq!(mapping.status('\u{ad}'), Status::Ignored);
    assert_eq!(mapping.status('\u{df}'), Status::Deviation(&['s', 's']));
    assert_eq!(mapping.status('\u{200d}'), Status::Deviation(&[]));
    assert_eq!(mapping.status('\u{fffd}'), Status::Disallowed);
    assert_eq!(mapping.status('\u{10ffff}'), Status::Disallowed);
}

#[test]
fn a_mapping_word_that_is_no_run_is_left_out() {
    let mapping = Mapping::read("valid 61\nmapped x=61 41 42=61 43-44=61+62 45=zz\nother 1");
    assert_eq!(mapping.mapped.len(), 3);
    assert_eq!(mapping.status('B'), Status::Mapped(&['a']));
    assert_eq!(mapping.status('C'), Status::Mapped(&['a', 'b']));
    assert_eq!(mapping.status('D'), Status::Mapped(&['a', 'b']));
    assert_eq!(mapping.status('E'), Status::Mapped(&[]));
    assert_eq!(mapping.status('F'), Status::Disallowed);
    assert_eq!(mapping.status('A'), Status::Disallowed);
    assert_eq!(mapping.status('@'), Status::Disallowed);
    assert_eq!(mapping.status('a'), Status::Valid);
}

#[test]
fn each_line_is_read_as_its_own_status() {
    let mapping = Mapping::read("valid 31\nignored 32\ndeviation 33=61 34=\nmapped 35=62");
    assert_eq!(mapping.status('1'), Status::Valid);
    assert_eq!(mapping.status('2'), Status::Ignored);
    assert_eq!(mapping.status('3'), Status::Deviation(&['a']));
    assert_eq!(mapping.status('4'), Status::Deviation(&[]));
    assert_eq!(mapping.status('5'), Status::Mapped(&['b']));
    assert_eq!(mapping.status('0'), Status::Disallowed);
    assert_eq!(mapping.status('6'), Status::Disallowed);
}

#[test]
fn the_first_and_the_last_run_of_each_status_end_where_the_file_says() {
    let mapping = Mapping::get();
    for (character, status) in [
        ('\0', Status::Valid),
        ('@', Status::Valid),
        ('A', Status::Mapped(&['a'])),
        ('Z', Status::Mapped(&['z'])),
        ('[', Status::Valid),
        ('\u{3134a}', Status::Valid),
        ('\u{3134b}', Status::Disallowed),
        ('\u{3134f}', Status::Disallowed),
        ('\u{31350}', Status::Valid),
        ('\u{33479}', Status::Valid),
        ('\u{3347a}', Status::Disallowed),
        ('\u{ac}', Status::Valid),
        ('\u{ad}', Status::Ignored),
        ('\u{ae}', Status::Valid),
        ('\u{e00ff}', Status::Disallowed),
        ('\u{e0100}', Status::Ignored),
        ('\u{e01ef}', Status::Ignored),
        ('\u{e01f0}', Status::Disallowed),
        ('\u{2fa1c}', Status::Mapped(&['\u{9f3b}'])),
        ('\u{2fa1d}', Status::Mapped(&['\u{2a600}'])),
        ('\u{2fa1e}', Status::Disallowed),
        ('\u{de}', Status::Mapped(&['\u{fe}'])),
        ('\u{df}', Status::Deviation(&['s', 's'])),
        ('\u{e0}', Status::Valid),
        ('\u{3c1}', Status::Valid),
        ('\u{3c2}', Status::Deviation(&['\u{3c3}'])),
        ('\u{3c3}', Status::Valid),
        ('\u{200b}', Status::Ignored),
        ('\u{200c}', Status::Deviation(&[])),
        ('\u{200d}', Status::Deviation(&[])),
        ('\u{200e}', Status::Disallowed),
        ('\u{d7ff}', Status::Disallowed),
        ('\u{e000}', Status::Disallowed),
    ] {
        assert_eq!(mapping.status(character), status, "{character:?}");
    }
}

/// What the file says of every code point, found by writing each word's
/// answer at each code point of its run: where in `said` the answer of a
/// code point is, and each answer as the line's name and what the word
/// maps to. The first answer is of a code point no word names.
struct Written {
    at: Vec<usize>,
    said: Vec<(&'static str, Vec<char>)>,
}

impl Written {
    fn read() -> Self {
        let mut written = Self {
            at: vec![0; 0x0011_0000],
            said: vec![("disallowed", Vec::new())],
        };
        for line in WRITTEN.lines().skip(1) {
            let (name, words) = line.split_once(' ').unwrap();
            for word in words.split(' ') {
                let target = word.split_once('=').map_or("", |(_, target)| target);
                let target = target
                    .split('+')
                    .filter(|part| !part.is_empty())
                    .map(|part| char::from_u32(u32::from_str_radix(part, 16).unwrap()).unwrap())
                    .collect();
                let index = written.said.len();
                written.said.push((name, target));
                for (first, last) in runs(word, "") {
                    for point in first..=last {
                        let place = usize::try_from(point).unwrap();
                        // No two words name one code point.
                        assert_eq!(written.at[place], 0, "{word}");
                        written.at[place] = index;
                    }
                }
            }
        }
        written
    }

    fn status(&self, character: char) -> Status<'_> {
        let place = usize::try_from(u32::from(character)).unwrap();
        let (name, target) = &self.said[self.at[place]];
        match *name {
            "valid" => Status::Valid,
            "ignored" => Status::Ignored,
            "mapped" => Status::Mapped(target),
            "deviation" => Status::Deviation(target),
            _ => Status::Disallowed,
        }
    }
}

#[test]
fn every_character_has_the_status_the_file_writes() {
    let mapping = Mapping::get();
    let written = Written::read();
    // One answer for what no word names, and one for each word of the file:
    // 1314 valid, 15 ignored, 3 deviations and 6124 mapped.
    assert_eq!(written.said.len(), 7457);
    assert_eq!(mapping.mapped.len(), 6124);
    assert_eq!(mapping.deviation.len(), 3);
    let named = written.at.iter().filter(|index| **index != 0).count();
    assert_eq!(named, 159_640);
    for character in char::MIN..=char::MAX {
        assert_eq!(
            mapping.status(character),
            written.status(character),
            "{character:?}"
        );
    }
}
