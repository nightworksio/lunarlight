//! The combining marks, read once from `data/marks.txt`.

use std::sync::OnceLock;

use crate::set::Set;

/// Every combining mark of Unicode, as `data/README.md` says the file
/// holds them.
const WRITTEN: &str = include_str!("../data/marks.txt");

/// Whether `character` is a combining mark: its general category is Mn,
/// Mc or Me.
///
/// Rust's standard library says whether a character is a letter or a
/// number and not whether it is a mark, and a mark changes the character
/// before it: `e` and U+0301 show as `é`. Whoever reads a text by its
/// letters asks this of what is left.
///
/// ```
/// use lunarlight_unicode::is_mark;
///
/// assert!(is_mark('\u{301}'));
/// assert!(!is_mark('\u{e9}'));
/// ```
#[must_use]
pub fn is_mark(character: char) -> bool {
    static MARKS: OnceLock<Set> = OnceLock::new();
    MARKS.get_or_init(|| read(WRITTEN)).contains(character)
}

/// The marks `written` lists on its line `mark`.
fn read(written: &str) -> Set {
    Set::read(
        written
            .lines()
            .filter_map(|line| line.strip_prefix("mark "))
            .flat_map(|line| line.split(' ')),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{edges, runs, within};

    #[test]
    fn a_mark_of_any_script_is_one_and_what_it_stands_on_is_not() {
        for mark in [
            '\u{301}', '\u{20d0}', '\u{20e0}', '\u{20f0}', '\u{93e}', '\u{1ab0}',
        ] {
            assert!(is_mark(mark), "{mark:?}");
        }
        for other in [
            '\0',
            'a',
            '9',
            '\u{e9}',
            '\u{661}',
            '\u{4e08}',
            '\u{200d}',
            char::MAX,
        ] {
            assert!(!is_mark(other), "{other:?}");
        }
    }

    #[test]
    fn the_table_s_first_run_its_last_and_one_alone_end_where_the_file_says() {
        for (before, first, last, after) in [
            ('\u{2ff}', '\u{300}', '\u{36f}', '\u{370}'),
            ('\u{9bb}', '\u{9bc}', '\u{9bc}', '\u{9bd}'),
            ('\u{e00ff}', '\u{e0100}', '\u{e01ef}', '\u{e01f0}'),
        ] {
            assert!(is_mark(first) && is_mark(last), "{first:?} {last:?}");
            assert!(!is_mark(before) && !is_mark(after), "{before:?} {after:?}");
        }
    }

    #[test]
    fn every_run_of_the_file_is_read_and_ends_where_it_is_written() {
        let written = runs(WRITTEN, "mark ");
        let words = WRITTEN.lines().nth(1).unwrap().split(' ').skip(1);
        assert_eq!(written.len(), words.count());
        assert_eq!(written.first(), Some(&(0x300, 0x36f)));
        assert_eq!(written.last(), Some(&(0xe0100, 0xe01ef)));
        // In order and apart, as the search of them needs.
        assert!(written.windows(2).all(|pair| pair[0].1 < pair[1].0));
        assert!(written.iter().all(|(first, last)| first <= last));
        for character in edges(&written) {
            assert_eq!(
                is_mark(character),
                within(&written, character),
                "{character:?}"
            );
        }
    }

    #[test]
    fn only_the_line_of_marks_is_read() {
        let set = read("marks unicode 1.0.0\nother 1 2\nmark 31-32 x 35\n");
        assert!(set.contains('1') && set.contains('2') && set.contains('5'));
        assert!(!set.contains('\u{1}') && !set.contains('3') && !set.contains('4'));
    }
}
