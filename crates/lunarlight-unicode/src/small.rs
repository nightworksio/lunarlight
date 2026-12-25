//! The small letter of a capital, read once from `data/small-letters.txt`.

use std::sync::OnceLock;

use crate::set::{point, run};

/// Each run of capitals with the small letter of its first, as
/// `data/README.md` says the file holds them.
const WRITTEN: &str = include_str!("../data/small-letters.txt");

/// A run of capitals, its first and its last, and the small letter of the
/// first: the others' follow it in order.
type Run = (u32, u32, u32);

static RUNS: OnceLock<Vec<Run>> = OnceLock::new();

/// The runs of the line of `written` that `small` opens. The file is this
/// crate's own, and a word that is no run is left out, which the tests of
/// the table would show.
fn read(written: &str) -> Vec<Run> {
    written
        .lines()
        .filter_map(|line| line.strip_prefix("small "))
        .flat_map(|line| line.split(' '))
        .filter_map(|word| {
            let (capitals, small) = word.split_once('=')?;
            let (first, last) = run(capitals)?;
            Some((first, last, point(small)?))
        })
        .collect()
}

/// The small letter of `character`, where it is a capital that has one of
/// a single character: `a` for `A`, and nothing for `a`, for `1` and for a
/// letter without case.
///
/// It is Unicode's simple lowercase mapping, but for a character that is
/// small as others whatever stands around it: the capital `İ` of Turkish is
/// small as an `i` and a dot above, two characters, and so has none here.
/// A title-case letter such as `ǅ` has the small letter of its capital.
///
/// A text is matched in any case by asking this of each of its characters,
/// which is no folding: `ß` and `ss` stay apart, and so do `ς` and `σ`.
///
/// ```
/// use lunarlight_unicode::small_letter;
///
/// assert_eq!(small_letter('É'), Some('é'));
/// assert_eq!(small_letter('Я'), Some('я'));
/// assert_eq!(small_letter('é'), None);
/// assert_eq!(small_letter('İ'), None);
/// ```
#[must_use]
pub fn small_letter(character: char) -> Option<char> {
    let runs = RUNS.get_or_init(|| read(WRITTEN));
    let code = u32::from(character);
    let after = runs.partition_point(|(_, last, _)| *last < code);
    let (first, _, small) = runs.get(after)?;
    // A character before the run that ends at or after it is in none.
    let within = code.checked_sub(*first)?;
    char::from_u32(small.checked_add(within)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each capital of the file with its small letter, a run walked a
    /// character at a time.
    fn pairs() -> Vec<(u32, u32)> {
        let number = |word: &str| u32::from_str_radix(word, 16).unwrap();
        WRITTEN
            .lines()
            .nth(1)
            .unwrap()
            .split(' ')
            .skip(1)
            .flat_map(|word| {
                let (capitals, small) = word.split_once('=').unwrap();
                let (first, last) = capitals.split_once('-').unwrap_or((capitals, capitals));
                let (first, last, small) = (number(first), number(last), number(small));
                (first..=last).zip(small..)
            })
            .collect()
    }

    #[test]
    fn a_capital_has_its_small_letter_and_nothing_else_has_one() {
        for (capital, small) in [
            ('A', 'a'),
            ('Z', 'z'),
            ('À', 'à'),
            ('Þ', 'þ'),
            ('Ā', 'ā'),
            ('Ё', 'ё'),
            ('Я', 'я'),
            ('Σ', 'σ'),
            ('Ț', 'ț'),
            ('\u{1c4}', '\u{1c6}'),
            ('\u{1c5}', '\u{1c6}'),
            ('\u{1e9e}', 'ß'),
            ('\u{212a}', 'k'),
            ('\u{1e921}', '\u{1e943}'),
        ] {
            assert_eq!(small_letter(capital), Some(small), "{capital:?}");
        }
        for other in [
            '\0',
            ' ',
            '1',
            '@',
            '[',
            'a',
            'z',
            '×',
            'ß',
            'é',
            'ā',
            'я',
            '名',
            '\u{130}',
            '\u{1e922}',
            '😀',
            char::MAX,
        ] {
            assert_eq!(small_letter(other), None, "{other:?}");
        }
    }

    #[test]
    fn every_capital_of_the_file_has_the_small_letter_written_for_it() {
        let pairs = pairs();
        assert_eq!(pairs.len(), 1487);
        assert_eq!(WRITTEN.lines().nth(1).unwrap().split(' ').count(), 678);
        assert_eq!(read(WRITTEN).len(), 677);
        // In order and each once, as the search of them needs.
        assert!(pairs.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (capital, small) in &pairs {
            let capital = char::from_u32(*capital).unwrap();
            let small = char::from_u32(*small).unwrap();
            assert_eq!(small_letter(capital), Some(small), "{capital:?}");
            assert_ne!(capital, small);
        }
        // The character before a capital and the one after it have what the
        // file writes for them, which for most is nothing.
        for (capital, _) in &pairs {
            for beside in [capital.checked_sub(1), capital.checked_add(1)] {
                let Some(beside) = beside.and_then(char::from_u32) else {
                    continue;
                };
                let written = pairs
                    .iter()
                    .find(|(other, _)| *other == u32::from(beside))
                    .and_then(|(_, small)| char::from_u32(*small));
                assert_eq!(small_letter(beside), written, "{beside:?}");
            }
        }
    }

    #[test]
    fn only_the_line_small_opens_is_read_and_a_word_that_is_no_run_is_left_out() {
        let written =
            "small-letters unicode 1.0.0\nother 1=2\nsmall 41-5a=61 x=1 c0 d0= =e0 100=101\n";
        assert_eq!(read(written), [(0x41, 0x5a, 0x61), (0x100, 0x100, 0x101)]);
        assert_eq!(read("small-letters unicode 1.0.0\n"), Vec::<Run>::new());
    }
}
