//! The characters a word is made of, read once from `data/word.txt`.

use crate::set::Table;

/// Every character of a word, as `data/README.md` says the file holds
/// them.
const WRITTEN: &str = include_str!("../data/word.txt");

static PARTS: Table = Table::new(WRITTEN, "part");

/// Whether `character` is of a word, where a text is looked through for
/// whole words: its general category is a letter (L), a mark (M), a number
/// (N), a connector such as `_` (Pc), or a character that formats a text
/// and is not seen, such as a soft hyphen (Cf).
///
/// The zero width space formats a text too, and is of no word: it is
/// there to part two. An apostrophe and a hyphen are punctuation, so a
/// word ends before one.
///
/// A mark is of the word it stands in, so `e` and U+0301 are two
/// characters of one word, which a letter and [`is_alphanumeric`] alone
/// would cut in two.
///
/// [`is_alphanumeric`]: crate::is_alphanumeric
///
/// ```
/// use lunarlight_unicode::is_word_character;
///
/// assert!(is_word_character('é') && is_word_character('\u{301}'));
/// assert!(is_word_character('9') && is_word_character('_'));
/// assert!(!is_word_character('-') && !is_word_character('\u{200b}'));
/// ```
#[must_use]
pub fn is_word_character(character: char) -> bool {
    PARTS.contains(character)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{edges, runs, within};

    #[test]
    fn a_letter_a_mark_a_number_a_connector_and_a_format_character_are_of_a_word() {
        for of_word in [
            'a',
            'Z',
            '0',
            '9',
            '_',
            'é',
            'я',
            '名',
            '\u{301}',
            '\u{ad}',
            '\u{200d}',
            '\u{feff}',
            '²',
            '\u{2160}',
            '\u{1d41a}',
            '\u{e01ef}',
        ] {
            assert!(is_word_character(of_word), "{of_word:?}");
        }
    }

    #[test]
    fn a_space_punctuation_a_symbol_and_the_zero_width_space_are_of_none() {
        for of_none in [
            '\0',
            ' ',
            '\n',
            '\'',
            '’',
            '-',
            '.',
            '/',
            ':',
            '@',
            '[',
            '`',
            '{',
            '«',
            '\u{a0}',
            '\u{200b}',
            '—',
            '€',
            '\u{24b6}',
            '😀',
            '\u{e01f0}',
            char::MAX,
        ] {
            assert!(!is_word_character(of_none), "{of_none:?}");
        }
        // The format characters on either side of the zero width space.
        assert!(is_word_character('\u{200c}') && is_word_character('\u{200e}'));
    }

    #[test]
    fn every_run_of_the_file_is_read_and_ends_where_it_is_written() {
        let written = runs(WRITTEN, "part ");
        let words = WRITTEN.lines().nth(1).unwrap().split(' ').skip(1);
        assert_eq!(written.len(), words.count());
        assert_eq!(written.len(), 840);
        assert_eq!(written.first(), Some(&(0x30, 0x39)));
        assert_eq!(written.last(), Some(&(0xe0100, 0xe01ef)));
        // In order and apart, as the search of them needs.
        assert!(written.windows(2).all(|pair| pair[0].1 < pair[1].0));
        assert!(written.iter().all(|(first, last)| first <= last));
        for character in edges(&written) {
            assert_eq!(
                is_word_character(character),
                within(&written, character),
                "{character:?}"
            );
        }
    }
}
